use axum::{
    Json, Router,
    extract::{Path, State},
    routing::post,
};
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthPrincipal;
use crate::ids::{
    entity_id_bytes, new_entity_id, new_opaque_token, now_unix, parse_entity_id,
};
use crate::memory;
use crate::openrouter::{self, ChatMessage};
use crate::routes::stream::into_ndjson_response;
use crate::secrets::Secrets;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/sessions", post(create_session))
        .route("/v1/sessions/{session_id}/messages", post(post_message))
}

#[derive(Deserialize)]
struct CreateSessionBody {
    bot_id: String,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    model: Option<String>,
}

#[derive(Serialize)]
struct CreateSessionResponse {
    session_id: String,
    continuation_token: String,
}

#[derive(Deserialize)]
struct PostMessageBody {
    continuation_token: String,
    message: String,
    #[serde(default)]
    model: Option<String>,
}

fn parse_token(text: &str) -> Result<Uuid, axum::http::StatusCode> {
    Uuid::parse_str(text).map_err(|_| axum::http::StatusCode::BAD_REQUEST)
}

async fn create_session(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<CreateSessionBody>,
) -> Result<Json<CreateSessionResponse>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let bot = parse_entity_id(&body.bot_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let session_id = new_entity_id();
    let continuation_token = new_opaque_token();
    let now_ts = now_unix();

    let bot_exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM bots WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL",
    )
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if bot_exists.is_none() {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }

    sqlx::query(
        r#"
        INSERT INTO sessions (id, principal_id, bot_id, title, message_count, continuation_token, last_message_at, created_at)
        VALUES (?, ?, ?, NULL, 0, ?, ?, ?)
        "#,
    )
    .bind(entity_id_bytes(&session_id).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&continuation_token).as_slice())
    .bind(now_ts)
    .bind(now_ts)
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if let Some(message) = body.message {
        let _ = append_user_message(
            &state,
            &session_id,
            &body.model,
            &message,
        )
        .await;
    }

    Ok(Json(CreateSessionResponse {
        session_id: session_id.to_string(),
        continuation_token: continuation_token.to_string(),
    }))
}

async fn post_message(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
    Json(body): Json<PostMessageBody>,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let client_token = parse_token(&body.continuation_token)?;

    let row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>)>(
        r#"
        SELECT bot_id, continuation_token, id
        FROM sessions
        WHERE id = ? AND principal_id = ?
        "#,
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let (bot_bytes, stored_token_bytes, session_bytes) = row;
    let bot_for_memory = bot_bytes.clone();
    let stored_token = Uuid::from_bytes(
        stored_token_bytes
            .as_slice()
            .try_into()
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?,
    );
    if stored_token != client_token {
        return Err(axum::http::StatusCode::CONFLICT);
    }

    let seq = append_user_message(&state, &session, &body.model, &body.message)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let model = if let Some(m) = body.model.as_deref() {
        m.to_string()
    } else {
        state
            .chat_model_for_bot(&bot_bytes)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    };
    let history = load_chat_history(&state.pool, &session_bytes).await?;

    let (tx, rx) = tokio::sync::oneshot::channel();
    let pool = state.pool.clone();
    let sid = session_bytes.clone();
    let assistant_seq = seq + 1;
    let new_token = new_opaque_token();
    let memory_state = state.clone();

    let token_stream = match Secrets::openrouter_key(&state.config) {
        Some(api_key) => {
            let client = Client::new();
            match openrouter::stream_chat(&client, &api_key, &model, history).await {
                Ok(s) => s,
                Err(e) => {
                    tracing::error!(%e, "openrouter failed, falling back to mock");
                    openrouter::mock_stream(format!(
                        "(OpenRouter error — mock reply) You said: {}",
                        body.message
                    ))
                }
            }
        }
        None => openrouter::mock_stream(format!(
            "[mock stream] Boots received: {}",
            body.message
        )),
    };

    tokio::spawn(async move {
        if let Ok(full) = rx.await {
            let _ = sqlx::query(
                "INSERT INTO messages (session_id, seq, role, content, created_at) VALUES (?, ?, 'assistant', ?, ?)",
            )
            .bind(&sid)
            .bind(assistant_seq)
            .bind(&full)
            .bind(now_unix())
            .execute(&pool)
            .await;

            let _ = sqlx::query(
                r#"
                UPDATE sessions
                SET continuation_token = ?, message_count = message_count + 2, last_message_at = ?
                WHERE id = ?
                "#,
            )
            .bind(entity_id_bytes(&new_token).as_slice())
            .bind(now_unix())
            .bind(&sid)
            .execute(&pool)
            .await;
        }
        memory::schedule_post_turn_jobs(&memory_state, &sid, &bot_for_memory).await;
    });

    Ok(into_ndjson_response(
        token_stream,
        tx,
        new_token.to_string(),
    ))
}

async fn append_user_message(
    state: &AppState,
    session_id: &Uuid,
    override_model: &Option<String>,
    content: &str,
) -> sqlx::Result<i64> {
    let _ = override_model;
    let session_bytes = entity_id_bytes(session_id);
    let seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE session_id = ?",
    )
    .bind(session_bytes.as_slice())
    .fetch_one(&state.pool)
    .await?;

    sqlx::query(
        "INSERT INTO messages (session_id, seq, role, content, created_at) VALUES (?, ?, 'user', ?, ?)",
    )
    .bind(session_bytes.as_slice())
    .bind(seq)
    .bind(content)
    .bind(now_unix())
    .execute(&state.pool)
    .await?;

    Ok(seq)
}

async fn load_chat_history(
    pool: &sqlx::SqlitePool,
    session_id: &[u8],
) -> Result<Vec<ChatMessage>, axum::http::StatusCode> {
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT role, content FROM messages WHERE session_id = ? ORDER BY seq ASC LIMIT 40",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(rows
        .into_iter()
        .map(|(role, content)| ChatMessage { role, content })
        .collect())
}