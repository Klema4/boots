//! A vault belongs to one owner and one private bot. Metadata can be listed,
//! only an authorized API read or a paired computer can use a saved credential.
pub(crate) mod computer;
mod crypto;
#[cfg(test)]
mod tests;
mod tools;

use crate::{auth::AuthPrincipal, ids::parse_entity_id, state::AppState};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use boots_stream::vault::{Auth, Item, List, Save, valid_name};
pub(crate) use crypto::Key;
use serde::{Deserialize, Serialize};
pub(crate) use tools::{attach, read, request};
use uuid::Uuid;
use zeroize::Zeroizing;

const MAX_ITEMS: usize = 100;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/bots/{bot}/vault", get(list).post(save))
        .route("/v1/bots/{bot}/vault/{name}", delete(remove))
        .layer(DefaultBodyLimit::max(64 * 1024))
}

#[derive(Serialize, Deserialize)]
struct Record {
    item: Item,
    id: Uuid,
    ciphertext: String,
}

struct Vault {
    owner: Uuid,
    bot: Uuid,
    revision: i64,
    records: Vec<Record>,
}

struct Error(StatusCode, &'static str);
const UNAVAILABLE: Error = Error(
    StatusCode::SERVICE_UNAVAILABLE,
    "Vault unavailable. Check the server key and storage.",
);
const CONFLICT: Error = Error(
    StatusCode::CONFLICT,
    "The vault changed. Reopen it and try again.",
);
const MISSING: Error = Error(
    StatusCode::NOT_FOUND,
    "Vault requires a private bot you own.",
);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({"error": self.1}))).into_response()
    }
}

fn invalid(message: &'static str) -> Error {
    Error(StatusCode::BAD_REQUEST, message)
}

impl Vault {
    async fn for_owner(state: &AppState, auth: AuthPrincipal, bot: String) -> Result<Self, Error> {
        let owner = parse_entity_id(&auth.principal_id).map_err(|_| MISSING)?;
        let bot = parse_entity_id(&bot).map_err(|_| MISSING)?;
        Self::load(state, owner, bot).await
    }

    async fn load(state: &AppState, owner: Uuid, bot: Uuid) -> Result<Self, Error> {
        let (revision, sealed) = sqlx::query_as::<_, (i64, Option<Vec<u8>>)>(
            "SELECT coalesce(revision,0), sealed FROM bot_scope b
             LEFT JOIN vaults v ON v.bot_id=b.bot AND v.owner=b.owner
             WHERE b.bot=? AND b.owner=? AND NOT b.shared",
        )
        .bind(bot)
        .bind(owner)
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| UNAVAILABLE)?
        .ok_or(MISSING)?;
        let Some(sealed) = sealed else {
            return Ok(Self {
                owner,
                bot,
                revision,
                records: Vec::new(),
            });
        };
        let key = Key::load(state).await.map_err(|_| UNAVAILABLE)?;
        Self::decode(key, owner, bot, revision, &sealed)
    }

    fn decode(
        key: &Key,
        owner: Uuid,
        bot: Uuid,
        revision: i64,
        sealed: &[u8],
    ) -> Result<Self, Error> {
        let aad = format!("boots-vault-v1/catalog/{owner}/{bot}/{revision}");
        let json = key.open(aad.as_bytes(), sealed).map_err(|_| UNAVAILABLE)?;
        let records = serde_json::from_slice(&json).map_err(|_| UNAVAILABLE)?;
        Ok(Self {
            owner,
            bot,
            revision,
            records,
        })
    }

    fn aad(&self, id: Uuid) -> String {
        format!("boots-vault-v1/value/{}/{}/{id}", self.owner, self.bot)
    }

    fn public(self) -> Response {
        let mut items: Vec<_> = self.records.into_iter().map(|r| r.item).collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        (
            [(header::CACHE_CONTROL, "no-store")],
            Json(List {
                revision: self.revision,
                items,
            }),
        )
            .into_response()
    }

    async fn commit(mut self, state: &AppState) -> Result<Response, Error> {
        let next = self.revision + 1;
        let aad = format!("boots-vault-v1/catalog/{}/{}/{next}", self.owner, self.bot);
        let key = Key::load(state).await.map_err(|_| UNAVAILABLE)?;
        let json = Zeroizing::new(serde_json::to_vec(&self.records).map_err(|_| UNAVAILABLE)?);
        let sealed = key.seal(aad.as_bytes(), &json).map_err(|_| UNAVAILABLE)?;
        // Check both ownership and the revision at the point of mutation.
        let result = sqlx::query(
            "INSERT INTO vaults(bot_id,owner,revision,sealed)
             SELECT bot,owner,?,? FROM bot_scope WHERE bot=? AND owner=? AND NOT shared
             ON CONFLICT(bot_id) DO UPDATE SET revision=excluded.revision,sealed=excluded.sealed
             WHERE vaults.owner=excluded.owner AND vaults.revision=?",
        )
        .bind(next)
        .bind(sealed)
        .bind(self.bot)
        .bind(self.owner)
        .bind(self.revision)
        .execute(&state.pool)
        .await
        .map_err(|_| UNAVAILABLE)?;
        if result.rows_affected() != 1 {
            return Err(CONFLICT);
        }
        self.revision = next;
        Ok(self.public())
    }
}

async fn list(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(bot): Path<String>,
) -> Result<Response, Error> {
    Ok(Vault::for_owner(&state, auth, bot).await?.public())
}

fn validate(item: &mut Item, value: &str) -> Result<(), Error> {
    if !valid_name(&item.name) {
        return Err(invalid(
            "Use up to 64 uppercase letters, digits or underscores. Start with a letter or underscore.",
        ));
    }
    for (field, limit) in [
        (&mut item.label, 100),
        (&mut item.hint, 300),
        (&mut item.username, 254),
        (&mut item.endpoint, 2048),
    ] {
        *field = field.trim().to_owned();
        if field.chars().count() > limit || field.chars().any(char::is_control) {
            return Err(invalid(
                "Check the length and formatting of the vault fields.",
            ));
        }
    }
    if value.len() > 16384 {
        return Err(invalid("Use a secret up to 16 KiB."));
    }
    if item.computer {
        computer::validate(item, value)?;
    }
    if !item.endpoint.is_empty() {
        item.endpoint = tools::endpoint(&item.endpoint)
            .ok_or_else(|| invalid("Use a public HTTPS URL without user info or fragments."))?
            .to_string();
        match item.auth {
            Auth::Basic if item.username.is_empty() || item.username.contains(':') => {
                return Err(invalid(
                    "Basic authentication requires a username without a colon.",
                ));
            }
            Auth::ApiKey | Auth::Bearer if !value.bytes().all(|b| b.is_ascii_graphic()) => {
                return Err(invalid("HTTP keys must use visible ASCII without spaces."));
            }
            _ => {}
        }
    }
    if item.auth != Auth::Basic || (item.computer && item.endpoint.is_empty()) {
        item.username.clear();
    }
    Ok(())
}

async fn save(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(bot): Path<String>,
    body: Result<Json<Save>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, Error> {
    // Don't echo serde diagnostics containing submitted data.
    let Json(Save {
        revision,
        original,
        mut item,
        value,
    }) = body.map_err(|_| invalid("Invalid vault item."))?;
    let value = Zeroizing::new(value);
    let mut vault = Vault::for_owner(&state, auth, bot).await?;
    if revision != vault.revision {
        return Err(CONFLICT);
    }
    validate(&mut item, &value)?;
    let previous = if let Some(original) = original {
        let index = vault
            .records
            .iter()
            .position(|r| r.item.name == original)
            .ok_or(CONFLICT)?;
        Some(vault.records.swap_remove(index))
    } else {
        None
    };
    if vault.records.len() >= MAX_ITEMS {
        return Err(invalid("This vault is full."));
    }
    if vault.records.iter().any(|r| r.item.name == item.name) {
        return Err(invalid(
            "This variable already exists. Choose another name.",
        ));
    }
    let record = if value.is_empty() {
        let old = previous.ok_or_else(|| invalid("Enter a password or key."))?;
        // Never allow an editor to redirect an existing stored value to a new recipient.
        if (item.computer && (!old.item.computer || old.item.name != item.name))
            || ((item.computer || !item.endpoint.is_empty())
                && (old.item.endpoint != item.endpoint
                    || old.item.auth != item.auth
                    || old.item.username != item.username))
        {
            return Err(invalid(
                "Re-enter the secret to change where or how it is sent.",
            ));
        }
        Record { item, ..old }
    } else {
        let id = Uuid::new_v4();
        let key = Key::load(&state).await.map_err(|_| UNAVAILABLE)?;
        let sealed = key
            .seal(vault.aad(id).as_bytes(), value.as_bytes())
            .map_err(|_| UNAVAILABLE)?;
        Record {
            item,
            id,
            ciphertext: STANDARD.encode(sealed),
        }
    };
    vault.records.push(record);
    vault.commit(&state).await
}

#[derive(Deserialize)]
struct Revision {
    revision: i64,
}

async fn remove(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path((bot, name)): Path<(String, String)>,
    Query(query): Query<Revision>,
) -> Result<Response, Error> {
    let mut vault = Vault::for_owner(&state, auth, bot).await?;
    if query.revision != vault.revision {
        return Err(CONFLICT);
    }
    let index = vault
        .records
        .iter()
        .position(|r| r.item.name == name)
        .ok_or(CONFLICT)?;
    vault.records.swap_remove(index);
    vault.commit(&state).await
}
