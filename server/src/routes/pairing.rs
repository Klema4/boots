use super::members::{admin, db};
use crate::{
    auth::{AuthPrincipal, issue_device_token},
    ids::*,
    state::AppState,
};
use axum::{Json, Router, extract::State, http::StatusCode as Status, routing::post};
use rand::Rng;
use ring::digest::{SHA256, digest};
use serde::Deserialize;
use serde_json::{Value, json};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/pairing/request", post(register))
        .route("/v1/pairing/complete", post(complete))
        .route("/v1/invitations", post(invite))
}
pub(crate) async fn issue(
    pool: &sqlx::SqlitePool,
    account: Option<&[u8]>,
) -> sqlx::Result<(String, String)> {
    let code = format!("{:032X}", rand::thread_rng().r#gen::<u128>());
    let expires = now_unix() + if account.is_some() { 900 } else { 86400 };
    sqlx::query("DELETE FROM invitations WHERE expires_at<=?")
        .bind(now_unix())
        .execute(pool)
        .await?;
    sqlx::query("INSERT INTO invitations VALUES(?,?,?)")
        .bind(digest(&SHA256, code.as_bytes()).as_ref())
        .bind(account)
        .bind(expires)
        .execute(pool)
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
) -> Result<Json<Value>, Status> {
    if !s.config.allow_registration {
        return Err(Status::FORBIDDEN);
    }
    if let Some(expected) = &s.config.join_password {
        let given = body.map(|b| b.0.password).unwrap_or_default();
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, s.config.jwt_secret.as_bytes());
        if expected.len() < 16
            || ring::hmac::verify(
                &key,
                given.as_bytes(),
                ring::hmac::sign(&key, expected.as_bytes()).as_ref(),
            )
            .is_err()
        {
            return Err(Status::FORBIDDEN);
        }
    }
    let (code, expires_at) = issue(&s.pool, None).await.map_err(db)?;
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
    let existing = sqlx::query_scalar::<_, Option<Vec<u8>>>(
        "DELETE FROM invitations WHERE digest=? AND expires_at>? RETURNING principal_id",
    )
    .bind(digest(&SHA256, body.code.trim().to_ascii_uppercase().as_bytes()).as_ref())
    .bind(now_unix())
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    .ok_or(Status::UNAUTHORIZED)?;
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
    Ok(Json(
        json!({"device_token":token,"principal_id":principal_id}),
    ))
}
