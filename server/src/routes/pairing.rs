//! Connecting devices: codes, invitations and registration.

use super::members::{admin, db};
use crate::{
    auth::{AuthPrincipal, issue_device_token},
    ids::*,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode as Status,
    response::ErrorResponse,
    routing::{post, put},
};
use rand::Rng;
use ring::digest::{SHA256, digest};
use serde::Deserialize;
use serde_json::{Value, json};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/pairing/request", post(register))
        .route("/v1/pairing/complete", post(complete))
        .route("/v1/invitations", post(invite))
        .route("/v1/settings/registration", put(set_registration))
}

async fn registration_public(
    s: &AppState,
    conn: &mut sqlx::SqliteConnection,
) -> Result<bool, Status> {
    let enabled =
        sqlx::query_scalar::<_, bool>("SELECT public FROM server_registration WHERE id=1")
            .fetch_optional(conn)
            .await
            .map_err(db)?
            .unwrap_or(s.config.allow_registration);
    Ok(enabled
        && s.config
            .join_password
            .as_ref()
            .is_none_or(|p| p.len() >= 16))
}

pub(super) async fn registration_settings(s: &AppState) -> Result<Value, Status> {
    let mut conn = s.pool.acquire().await.map_err(db)?;
    Ok(json!({
        "public": registration_public(s, &mut conn).await?,
        "password_required": s.config.join_password.is_some(),
    }))
}

#[derive(Deserialize)]
struct RegistrationSettings {
    public: bool,
}

fn registration_error(status: Status, message: &str) -> ErrorResponse {
    (status, Json(json!({"error": message}))).into()
}

async fn set_registration(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Json(body): Json<RegistrationSettings>,
) -> Result<Status, ErrorResponse> {
    admin(&s.pool, &a).await?;
    if body.public
        && s.config
            .join_password
            .as_ref()
            .is_some_and(|p| p.len() < 16)
    {
        return Err(registration_error(
            Status::BAD_REQUEST,
            "Set BOOTS_JOIN_PASSWORD to at least 16 bytes before enabling registration.",
        ));
    }
    let mut tx = s.pool.begin().await.map_err(db)?;
    sqlx::query(
        "INSERT INTO server_registration(id,public) VALUES(1,?)
                 ON CONFLICT(id) DO UPDATE SET public=excluded.public",
    )
    .bind(body.public)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    if !body.public {
        sqlx::query("DELETE FROM invitations WHERE self_registration=1")
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    s.notify_all(boots_stream::LiveEvent::Members);
    Ok(Status::NO_CONTENT)
}

pub(crate) async fn issue(
    pool: &sqlx::SqlitePool,
    account: Option<&[u8]>,
) -> sqlx::Result<(String, String)> {
    let mut conn = pool.acquire().await?;
    issue_on(&mut conn, account, false).await
}

async fn issue_on(
    conn: &mut sqlx::SqliteConnection,
    account: Option<&[u8]>,
    self_registration: bool,
) -> sqlx::Result<(String, String)> {
    let code = format!("{:032X}", rand::thread_rng().r#gen::<u128>());
    let expires = now_unix() + if account.is_some() { 900 } else { 86400 };
    sqlx::query("DELETE FROM invitations WHERE expires_at<=?")
        .bind(now_unix())
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO invitations(digest,principal_id,expires_at,self_registration) VALUES(?,?,?,?)",
    )
    .bind(digest(&SHA256, code.as_bytes()).as_ref())
    .bind(account)
    .bind(expires)
    .bind(self_registration)
    .execute(conn)
    .await?;
    Ok((code, unix_to_rfc3339(expires)))
}
#[derive(Deserialize)]
struct Invitation {
    device: bool,
}
async fn invite(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Json(body): Json<Invitation>,
) -> Result<Json<Value>, Status> {
    let id = parse_entity_id(&a.principal_id).map_err(|_| Status::UNAUTHORIZED)?;
    if !body.device {
        admin(&s.pool, &a).await?;
    }
    let (code, expires_at) = issue(&s.pool, body.device.then_some(id.as_bytes().as_slice()))
        .await
        .map_err(db)?;
    tracing::info!(
        issued_by = %a.principal_id,
        device_code = body.device,
        %expires_at,
        "pairing code issued"
    );
    Ok(Json(json!({ "code":code,"expires_at":expires_at })))
}
#[derive(Deserialize, Default)]
struct Registration {
    #[serde(default)]
    password: String,
}
async fn register(
    State(s): State<AppState>,
    body: Option<Json<Registration>>,
) -> Result<Json<Value>, ErrorResponse> {
    // Serialize the policy check and issuance with an admin closing registration.
    let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    if !registration_public(&s, &mut tx).await? {
        tracing::warn!(
            reason = "registration_disabled",
            hint = "enable public registration or use a code from boots-server pair",
            "registration rejected"
        );
        return Err(registration_error(
            Status::FORBIDDEN,
            "This server is private. Ask an admin for an invitation.",
        ));
    }
    if let Some(expected) = &s.config.join_password {
        let given = body.map(|b| b.0.password).unwrap_or_default();
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, s.config.jwt_secret.as_bytes());
        if ring::hmac::verify(
            &key,
            given.as_bytes(),
            ring::hmac::sign(&key, expected.as_bytes()).as_ref(),
        )
        .is_err()
        {
            tracing::warn!(
                reason = "wrong_join_password",
                given_len = given.len(),
                "registration rejected"
            );
            return Err(registration_error(
                Status::FORBIDDEN,
                "Enter the correct server password to join.",
            ));
        }
    }
    let (code, expires_at) = issue_on(&mut tx, None, true).await.map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(Json(
        json!({"request_id":new_entity_id().to_string(),"code":code,"expires_at":expires_at}),
    ))
}
#[derive(Deserialize)]
struct Complete {
    code: String,
}
async fn complete(
    State(s): State<AppState>,
    Json(body): Json<Complete>,
) -> Result<Json<Value>, Status> {
    let mut tx = s.pool.begin().await.map_err(db)?;
    let trimmed = body.code.trim();
    let existing = sqlx::query_scalar::<_, Option<Vec<u8>>>(
        "DELETE FROM invitations WHERE digest=? AND expires_at>? RETURNING principal_id",
    )
    .bind(digest(&SHA256, trimmed.to_ascii_uppercase().as_bytes()).as_ref())
    .bind(now_unix())
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let Some(existing) = existing else {
        tracing::warn!(
            reason = "invalid_or_expired_code",
            code_len = trimmed.len(),
            hint = "code may be wrong, already used, or expired (15 min for device codes)",
            "pairing rejected"
        );
        return Err(Status::UNAUTHORIZED);
    };
    let new_account = existing.is_none();
    let principal_id =
        if let Some(id) = existing {
            entity_id_to_string(&id).map_err(|_| Status::INTERNAL_SERVER_ERROR)?
        } else {
            let id = new_entity_id();
            sqlx::query("INSERT INTO principals(id,display_name,created_at) VALUES(?,'Member',?)")
                .bind(id.as_bytes().as_slice())
                .bind(now_unix())
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sqlx::query(
            "INSERT INTO bots(id,owner_principal_id,name,slug,instructions,accent_color,created_at)
             VALUES(?,?,'Boots','default','You are Boots, a helpful assistant.','#3b82f6',?)"
        ).bind(new_entity_id().as_bytes().as_slice())
            .bind(id.as_bytes().as_slice()).bind(now_unix())
            .execute(&mut *tx).await.map_err(db)?;
            id.to_string()
        };
    let token = issue_device_token(&s, &principal_id).map_err(|_| Status::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(db)?;
    if new_account {
        s.notify_all(boots_stream::LiveEvent::Members);
    }
    tracing::info!(%principal_id, new_account, "device paired");
    Ok(Json(
        json!({"device_token":token,"principal_id":principal_id}),
    ))
}
