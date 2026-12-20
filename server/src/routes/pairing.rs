use axum::{
    Json, Router,
    extract::State,
    routing::post,
};
use chrono::{Duration, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::auth::issue_device_token;
use crate::ids::{self, entity_id_bytes, entity_id_to_string, new_entity_id, now_unix, unix_to_rfc3339};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/pairing/request", post(pairing_request))
        .route("/v1/pairing/complete", post(pairing_complete))
}

#[derive(Serialize)]
struct PairingRequestResponse {
    request_id: String,
    code: String,
    expires_at: String,
}

#[derive(Deserialize)]
struct PairingCompleteBody {
    code: String,
}

#[derive(Serialize)]
struct PairingCompleteResponse {
    device_token: String,
    principal_id: String,
}

async fn pairing_request(
    State(state): State<AppState>,
) -> Result<Json<PairingRequestResponse>, axum::http::StatusCode> {
    let principal_id = new_entity_id();
    let request_id = new_entity_id();
    let code: String = rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(6)
        .map(char::from)
        .collect::<String>()
        .to_uppercase();

    let now_ts = now_unix();
    let expires_at = now_ts + Duration::minutes(15).num_seconds();

    let approved = i64::from(state.config.pairing_auto_approve);

    sqlx::query(
        r#"
        INSERT INTO principals (id, display_name, created_at)
        VALUES (?, 'Paired device', ?)
        "#,
    )
    .bind(entity_id_bytes(&principal_id).as_slice())
    .bind(now_ts)
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query(
        r#"
        INSERT INTO pairing_requests (id, code, principal_id, expires_at, approved, created_at)
        VALUES (?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(entity_id_bytes(&request_id).as_slice())
    .bind(&code)
    .bind(entity_id_bytes(&principal_id).as_slice())
    .bind(expires_at)
    .bind(approved)
    .bind(now_ts)
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    seed_bot_for_principal(&state.pool, &principal_id)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(PairingRequestResponse {
        request_id: request_id.to_string(),
        code,
        expires_at: unix_to_rfc3339(expires_at),
    }))
}

async fn pairing_complete(
    State(state): State<AppState>,
    Json(body): Json<PairingCompleteBody>,
) -> Result<Json<PairingCompleteResponse>, axum::http::StatusCode> {
    let row = sqlx::query_as::<_, (Vec<u8>, i64, i64)>(
        r#"
        SELECT principal_id, expires_at, approved
        FROM pairing_requests
        WHERE code = ?
        "#,
    )
    .bind(body.code.to_uppercase())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let (principal_bytes, expires_at, approved) = row;

    if now_unix() > expires_at {
        return Err(axum::http::StatusCode::GONE);
    }

    if approved == 0 {
        return Err(axum::http::StatusCode::FORBIDDEN);
    }

    let principal_id =
        entity_id_to_string(&principal_bytes).map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let token = issue_device_token(&state, &principal_id)
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(PairingCompleteResponse {
        device_token: token,
        principal_id,
    }))
}

async fn seed_bot_for_principal(pool: &SqlitePool, principal_id: &Uuid) -> sqlx::Result<()> {
    let bot_id = new_entity_id();
  sqlx::query(
        r#"
        INSERT INTO bots (id, owner_principal_id, name, slug, instructions, default_model, accent_color, created_at)
        VALUES (?, ?, 'Boots', 'default', ?, 'openai/gpt-4o-mini', '#3b82f6', ?)
        "#,
    )
    .bind(entity_id_bytes(&bot_id).as_slice())
    .bind(entity_id_bytes(principal_id).as_slice())
    .bind("You are Boots, a helpful assistant.")
    .bind(now_unix())
    .execute(pool)
    .await?;
    Ok(())
}