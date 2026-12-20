use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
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
        .route(
            "/v1/bots/{bot_id}",
            get(get_bot).patch(update_bot).delete(archive_bot),
        )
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
    avatar_shape: Option<String>,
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
    #[serde(default)]
    accent_color: Option<String>,
    #[serde(default)]
    avatar_shape: Option<String>,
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
    #[serde(default)]
    accent_color: Option<String>,
    #[serde(default)]
    avatar_shape: Option<String>,
}

fn normalize_hex_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{}", hex.to_ascii_lowercase()))
    } else {
        None
    }
}

fn normalize_optional_field(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

async fn list_bots(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<BotRow>>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let rows = sqlx::query_as::<_, BotDbRow>(
        r#"
        SELECT id, name, slug, instructions, default_model, chat_model, sub_agent_model, role_overrides_json, accent_color, avatar_shape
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
    let name = body.name.trim();
    if name.is_empty() {
        return Err(axum::http::StatusCode::BAD_REQUEST);
    }
    let instructions = body
        .instructions
        .as_deref()
        .and_then(normalize_optional_field)
        .unwrap_or_else(|| "You are a helpful Boots assistant.".into());
    let chat_model = body
        .chat_model
        .or(body.default_model)
        .as_deref()
        .and_then(normalize_optional_field);
    let sub_agent_model = body
        .sub_agent_model
        .as_deref()
        .and_then(normalize_optional_field);
    let accent_color = body
        .accent_color
        .as_deref()
        .and_then(normalize_hex_color)
        .unwrap_or_else(|| "#ff9310".into());
    let avatar_shape = body
        .avatar_shape
        .as_deref()
        .and_then(normalize_optional_field);
    let role_json = role_overrides_json(&body.role_overrides);

    sqlx::query(
        r#"
        INSERT INTO bots (
            id, owner_principal_id, name, slug, instructions,
            default_model, chat_model, sub_agent_model, role_overrides_json,
            accent_color, avatar_shape, created_at
        )
        VALUES (?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(entity_id_bytes(&id).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .bind(name)
    .bind(&instructions)
    .bind(&chat_model)
    .bind(&chat_model)
    .bind(&sub_agent_model)
    .bind(&role_json)
    .bind(&accent_color)
    .bind(&avatar_shape)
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
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(axum::http::StatusCode::BAD_REQUEST);
        }
        sqlx::query("UPDATE bots SET name = ? WHERE id = ?")
            .bind(trimmed)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(instructions) = &body.instructions {
        let trimmed = instructions.trim();
        if trimmed.is_empty() {
            return Err(axum::http::StatusCode::BAD_REQUEST);
        }
        sqlx::query("UPDATE bots SET instructions = ? WHERE id = ?")
            .bind(trimmed)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(chat_model) = &body.chat_model {
        let value = normalize_optional_field(chat_model);
        sqlx::query("UPDATE bots SET chat_model = ?, default_model = ? WHERE id = ?")
            .bind(&value)
            .bind(&value)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(sub) = &body.sub_agent_model {
        let value = normalize_optional_field(sub);
        sqlx::query("UPDATE bots SET sub_agent_model = ? WHERE id = ?")
            .bind(&value)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(color) = &body.accent_color {
        let Some(hex) = normalize_hex_color(color) else {
            return Err(axum::http::StatusCode::BAD_REQUEST);
        };
        sqlx::query("UPDATE bots SET accent_color = ? WHERE id = ?")
            .bind(hex)
            .bind(entity_id_bytes(&bot).as_slice())
            .execute(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    if let Some(shape) = &body.avatar_shape {
        let value = normalize_optional_field(shape);
        sqlx::query("UPDATE bots SET avatar_shape = ? WHERE id = ?")
            .bind(&value)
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

async fn archive_bot(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(bot_id): Path<String>,
) -> Result<axum::http::StatusCode, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let bot = parse_entity_id(&bot_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let res = sqlx::query(
        "UPDATE bots SET archived_at = ? WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL",
    )
    .bind(now_unix())
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if res.rows_affected() == 0 {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }
    Ok(axum::http::StatusCode::NO_CONTENT)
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
        SELECT id, name, slug, instructions, default_model, chat_model, sub_agent_model, role_overrides_json, accent_color, avatar_shape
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
    avatar_shape: Option<String>,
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
            avatar_shape: self.avatar_shape,
        })
    }
}