//! What bots remember: list, add, change and forget.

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
        .route("/v1/memories/{memory_id}", delete(remove).patch(edit))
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
        principal.as_bytes(),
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
    let mut owner = principal.as_bytes().to_vec();
    let bot_bytes = if let Some(bid) = body.bot_id.as_deref().filter(|s| !s.trim().is_empty()) {
        let Ok(bot) = parse_entity_id(bid) else {
            return api_err(StatusCode::BAD_REQUEST, "invalid bot id");
        };
        owner = match sqlx::query_scalar(
            "SELECT owner FROM bot_scope JOIN bot_access USING(bot) WHERE bot=? AND viewer=?",
        )
        .bind(bot.as_bytes().as_slice())
        .bind(&owner)
        .fetch_optional(&state.pool)
        .await
        {
            Ok(Some(owner)) => owner,
            Ok(None) => return api_err(StatusCode::NOT_FOUND, "bot not found"),
            Err(_) => return api_err(StatusCode::INTERNAL_SERVER_ERROR, "database error"),
        };
        Some(entity_id_bytes(&bot))
    } else {
        None
    };
    let category = normalize_category(body.category.as_deref());

    match memory::create_memory(
        &state.pool,
        &owner,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditMemory {
    content: String,
    original: String,
}

async fn edit(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(memory_id): Path<String>,
    Json(body): Json<EditMemory>,
) -> Response {
    let (Ok(owner), Ok(id)) = (
        parse_entity_id(&auth.principal_id),
        parse_entity_id(&memory_id),
    ) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid id");
    };
    let content = body.content.trim();
    if !(1..=memory::MAX_MEMORY_CHARS).contains(&content.chars().count()) {
        return api_err(StatusCode::BAD_REQUEST, "invalid memory length");
    }
    // Compare the original text because timestamps only have second precision.
    match sqlx::query(
        "UPDATE memories SET content=?, updated_at=?, embedding=NULL, source_session_id=NULL
         WHERE id=? AND principal_id=? AND content=?",
    )
    .bind(content)
    .bind(crate::ids::now_unix())
    .bind(id.as_bytes().as_slice())
    .bind(owner.as_bytes().as_slice())
    .bind(body.original)
    .execute(&state.pool)
    .await
    {
        Ok(result) if result.rows_affected() == 1 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => api_err(StatusCode::CONFLICT, "memory changed or unavailable"),
        Err(_) => api_err(StatusCode::INTERNAL_SERVER_ERROR, "database error"),
    }
}
