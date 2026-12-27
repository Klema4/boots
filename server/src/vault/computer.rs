//! Only a reference waits in the job queue. The paired helper receives one
//! credential after the runner has checked the private session and generation.
use super::{Error, Item, Vault, invalid};
use crate::state::AppState;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sqlx::SqliteConnection;
use uuid::Uuid;
use zeroize::Zeroizing;

pub(super) fn validate(item: &Item, value: &str) -> Result<(), Error> {
    let name = item.name.as_str();
    if matches!(
        name,
        "PATH"
            | "HOME"
            | "SHELL"
            | "ENV"
            | "BASH_ENV"
            | "IFS"
            | "DISPLAY"
            | "LANG"
            | "PWD"
            | "TMPDIR"
            | "USER"
            | "HTTPS_PROXY"
            | "HTTP_PROXY"
            | "ALL_PROXY"
            | "NO_PROXY"
    ) || ["LD_", "DYLD_", "PYTHON", "LC_", "BOOTS_"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
    {
        return Err(invalid(
            "This variable name is reserved. Choose another name.",
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(invalid("Invalid computer credential."));
    }
    if !value.is_empty() && item.endpoint.is_empty() && !postgres(value) {
        return Err(invalid(
            "Use a PostgreSQL URL with a username, password, public hostname and database on port 5432 or 6543. Only sslmode=require or verify-full is supported.",
        ));
    }
    Ok(())
}

fn postgres(value: &str) -> bool {
    let Some(rest) = value
        .strip_prefix("postgresql://")
        .or_else(|| value.strip_prefix("postgres://"))
    else {
        return false;
    };
    if value.bytes().any(|b| !b.is_ascii_graphic() || b == b'\\') || rest.matches('@').count() != 1
    {
        return false;
    }
    let Ok(url) = url::Url::parse(value) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    !url.username().is_empty()
        && url.password().is_some_and(|p| !p.is_empty())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
        && super::tools::endpoint(&format!("https://{host}/")).is_some()
        && matches!(url.port(), None | Some(5432 | 6543))
        && url
            .path()
            .strip_prefix('/')
            .is_some_and(|name| !name.is_empty() && !name.contains('/'))
        && url.fragment().is_none()
        && matches!(
            url.query(),
            None | Some("sslmode=require" | "sslmode=verify-full")
        )
}

#[derive(serde::Serialize)]
pub(crate) struct Grant {
    name: String,
    endpoint: String,
    username: String,
    auth: super::Auth,
    value: String,
}

impl Drop for Grant {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.value.zeroize();
    }
}

impl Grant {
    // Defense in depth if an outdated or misconfigured helper echoes a value.
    pub(crate) fn safe_output(&self, output: &str) -> bool {
        if output.contains(&self.value) {
            return false;
        }
        if self.endpoint.is_empty() {
            let Ok(url) = url::Url::parse(&self.value) else {
                return false;
            };
            let Some(password) = url.password() else {
                return false;
            };
            let Ok(decoded) = percent_encoding::percent_decode_str(password).decode_utf8() else {
                return false;
            };
            return !output.contains(password) && !output.contains(decoded.as_ref());
        }
        if self.auth == super::Auth::Basic {
            let pair = Zeroizing::new(format!("{}:{}", self.username, self.value));
            let header = Zeroizing::new(STANDARD.encode(pair.as_bytes()));
            return !output.contains(header.as_str());
        }
        true
    }
}

pub(crate) async fn delivery(
    state: &AppState,
    conn: &mut SqliteConnection,
    owner: Uuid,
    bot: Uuid,
    revision: i64,
    name: &str,
) -> Option<Grant> {
    // Use the dispatch transaction and already initialized key. Never open
    // a second connection while holding the runner's SQLite write lock.
    let key = state.vault_key.get()?;
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT sealed FROM vaults WHERE owner=? AND bot_id=? AND revision=?")
            .bind(owner)
            .bind(bot)
            .bind(revision)
            .fetch_optional(conn)
            .await
            .ok()??;
    let vault = Vault::decode(key, owner, bot, revision, &sealed).ok()?;
    let record = vault
        .records
        .iter()
        .find(|r| r.item.computer && r.item.name == name)?;
    let blob = STANDARD.decode(&record.ciphertext).ok()?;
    let secret = key.open(vault.aad(record.id).as_bytes(), &blob).ok()?;
    let item = &record.item;
    Some(Grant {
        name: name.into(),
        auth: item.auth,
        username: item.username.clone(),
        endpoint: item.endpoint.clone(),
        value: std::str::from_utf8(&secret).ok()?.into(),
    })
}
