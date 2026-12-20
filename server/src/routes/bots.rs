use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, patch, post},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::auth::AuthPrincipal;
use crate::ids::{
    entity_id_bytes, entity_id_to_string, new_entity_id, now_unix, parse_entity_id,
};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/bots", get(list_bots).post(create_bot))
        .route("/v1/bots/{bot_id}", get(get_bot).patch(update_bot))
}

#[derive(Serialize)]
struct BotRow {
    id: String,
    name: String,
    slug: Option<String>,
    instructions: String,
    /// Legacy alias for `chat_model`.
    #[serde(skip_serializing_if = "Option::is_none")]
    default_model: Option<String>,
    chat_model: Option<String>,
    sub_agent_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role_overrides: Option<HashMap<String, String>>,
    accent_color: Option<String>,
}

#[derive(Deserialize)]
struct CreateBotBody {
    name: String,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    chat_model: Option<String>,
    #[serde(default)]
    default_model: Option<String>,
    #[serde(default)]
    sub_agent_model: Option<String>,
    #[serde(default)]
    role_overrides: Option<HashMap<String, String>>,
}

#[derive(Deserialize)]
struct UpdateBotBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    chat_model: Option<String>,
    #[serde(default)]
    sub_agent_model: Option<String>,
    #[serde(default)]
    role_overrides: Option<HashMap<String, String>>,
}

async fn list_bots(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<BotRow>>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let rows = sqlx::query_as::<_, BotDbRow>(
        r#"
        SELECT id, name, slug, instructions, default_model, chat_model, sub_agent_model, role_overrides_json, accent_color
        FROM bots
        WHERE owner_principal_id = ? AND archived_at IS NULL
        ORDER BY created_at ASC
        "#,
    )
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(rows.into_iter().filter_map(|r| r.into_bot_row().ok()).collect()))
}

async fn get_bot(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(bot_id): Path<String>,
) -> Result<Json<BotRow>, axum::http::StatusCode> {
    fetch_bot(&state, &auth, &bot_id).await
}

async fn create_bot(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<CreateBotBody>,
) -> Result<Json<BotRow>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let id = new_entity_id();
    let instructions = body
        .instructions
        .unwrap_or_else(|| "You are a helpful Boots assistant.".into());
    let chat_model = body.chat_model.or(body.default_model);
    let role_json = role_overrides_json(&body.role_overrides);

    sqlx::query(
        r#"
        INSERT INTO bots (
            id, owner_principal_id, name, slug, instructions,
            default_model, chat_model, sub_agent_model, role_overrides_json,
            accent_color, created_at
        )
        VALUES (?, ?, ?, NULL, ?, ?, ?, ?, ?, '#6366f1', ?)
        "#,
    )
    .bind(entity_id_bytes(&id).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .bind(&body.name)
    .bind(&instructions)
    .bind(&chat_model)
    .bind(&chat_model)
    .bind(&body.sub_agent_model)
    .bind(&role_json)
    .bind(now_unix())
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    fetch_bot(&state, &auth, &id.to_string()).await
}

async fn update_bot(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(bot_id): Path<String>,
    Json(body): Json<UpdateBotBody>,
) -> Result<Json<BotRow>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let bot = parse_entity_id(&bot_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT 1 FROM bots WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL",
    )
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if existing.is_none() {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }

    if let Some(name) = &body.name {
        sqlx::query("UPDATE bots SET name = ? WHERE id = ?")
            .bind(name)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(instructions) = &body.instructions {
        sqlx::query("UPDATE bots SET instructions = ? WHERE id = ?")
            .bind(instructions)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(chat_model) = &body.chat_model {
        sqlx::query("UPDATE bots SET chat_model = ?, default_model = ? WHERE id = ?")
            .bind(chat_model)
            .bind(chat_model)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(sub) = &body.sub_agent_model {
        sqlx::query("UPDATE bots SET sub_agent_model = ? WHERE id = ?")
            .bind(sub)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(roles) = &body.role_overrides {
        let json = role_overrides_json(&Some(roles.clone()));
        sqlx::query("UPDATE bots SET role_overrides_json = ? WHERE id = ?")
            .bind(json)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    fetch_bot(&state, &auth, &bot_id).await
}

async fn fetch_bot(
    state: &AppState,
    auth: &AuthPrincipal,
    bot_id: &str,
) -> Result<Json<BotRow>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let bot = parse_entity_id(bot_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let row = sqlx::query_as::<_, BotDbRow>(
        r#"
        SELECT id, name, slug, instructions, default_model, chat_model, sub_agent_model, role_overrides_json, accent_color
        FROM bots
        WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL
        "#,
    )
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    row.into_bot_row()
        .map(Json)
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)
}

fn role_overrides_json(map: &Option<HashMap<String, String>>) -> Option<String> {
    map.as_ref()
        .and_then(|m| serde_json::to_string(m).ok())
}

#[derive(sqlx::FromRow)]
struct BotDbRow {
    id: Vec<u8>,
    name: String,
    slug: Option<String>,
    instructions: String,
    default_model: Option<String>,
    chat_model: Option<String>,
    sub_agent_model: Option<String>,
    role_overrides_json: Option<String>,
    accent_color: Option<String>,
}

impl BotDbRow {
    fn into_bot_row(self) -> anyhow::Result<BotRow> {
        let id = entity_id_to_string(&self.id)?;
        let role_overrides = self
            .role_overrides_json
            .as_deref()
            .and_then(|j| serde_json::from_str::<HashMap<String, String>>(j).ok());
        Ok(BotRow {
            id,
            name: self.name,
            slug: self.slug,
            instructions: self.instructions,
            default_model: self.chat_model.clone().or(self.default_model),
            chat_model: self.chat_model,
            sub_agent_model: self.sub_agent_model,
            role_overrides,
            accent_color: self.accent_color,
        })
    }
}