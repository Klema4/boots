use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get},
};
use serde::Deserialize;
use serde_json::json;

use crate::auth::AuthPrincipal;
use crate::ids::{entity_id_bytes, parse_entity_id};
use crate::memory::{self, normalize_category};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/memories", get(list).post(create))
        .route("/v1/memories/{memory_id}", delete(remove))
}

fn api_err(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "error": msg.into() }))).into_response()
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    bot_id: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Query(query): Query<ListQuery>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let bot_bytes = match query.bot_id.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(bid) => match parse_entity_id(bid) {
            Ok(id) => Some(entity_id_bytes(&id)),
            Err(_) => return api_err(StatusCode::BAD_REQUEST, "invalid bot id"),
        },
        None => None,
    };

    match memory::list_memories(
        &state.pool,
        entity_id_bytes(&principal).as_slice(),
        bot_bytes.as_ref().map(|b| b.as_slice()),
    )
    .await
    {
        Ok(items) => Json(items).into_response(),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}")),
    }
}

#[derive(Deserialize)]
struct CreateMemoryBody {
    #[serde(default)]
    bot_id: Option<String>,
    content: String,
    #[serde(default)]
    category: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<CreateMemoryBody>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let trimmed = body.content.trim();
    if trimmed.is_empty() {
        return api_err(StatusCode::BAD_REQUEST, "memory content cannot be empty");
    }
    let bot_bytes = match body.bot_id.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(bid) => match parse_entity_id(bid) {
            Ok(id) => {
                let exists: Option<i64> = sqlx::query_scalar(
                    "SELECT 1 FROM bots WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL",
                )
                .bind(entity_id_bytes(&id).as_slice())
                .bind(entity_id_bytes(&principal).as_slice())
                .fetch_optional(&state.pool)
                .await
                .unwrap_or(None);
                if exists.is_none() {
                    return api_err(StatusCode::NOT_FOUND, "bot not found");
                }
                Some(entity_id_bytes(&id))
            }
            Err(_) => return api_err(StatusCode::BAD_REQUEST, "invalid bot id"),
        },
        None => None,
    };
    let category = normalize_category(body.category.as_deref());

    match memory::create_memory(
        &state.pool,
        entity_id_bytes(&principal).as_slice(),
        bot_bytes.as_ref().map(|b| b.as_slice()),
        trimmed,
        category,
    )
    .await
    {
        Ok(view) => Json(view).into_response(),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}")),
    }
}

async fn remove(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(memory_id): Path<String>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let Ok(mem_id) = parse_entity_id(&memory_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid memory id");
    };
    match sqlx::query("DELETE FROM memories WHERE id = ? AND principal_id = ?")
        .bind(entity_id_bytes(&mem_id).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .execute(&state.pool)
        .await
    {
        Ok(res) if res.rows_affected() > 0 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => api_err(StatusCode::NOT_FOUND, "memory not found"),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}")),
    }
}
