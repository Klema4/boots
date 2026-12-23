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
        .route("/v1/bots/{bot_id}/permanent", axum::routing::delete(delete_bot))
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
    owned: bool,
    shared: bool,
    is_global: bool,
    last_reply_preview: Option<String>,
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

// Find only the newest assistant row per session via (session_id, seq).
// The autoincrement message id orders replies across chats even within one second.
const BOT_SELECT: &str = r#"
    SELECT id, name, slug, owner_principal_id=?1 AS owned, is_global, (SELECT shared FROM bot_scope WHERE bot=bots.id) AS shared, CASE WHEN owner_principal_id=?1 THEN instructions ELSE '' END AS instructions, default_model, chat_model, sub_agent_model,
           role_overrides_json, accent_color, avatar_shape,
           (SELECT substr(content, 1, 256) FROM messages WHERE id = (
               SELECT MAX((
                   SELECT m.id FROM messages m
                   WHERE m.session_id = s.id AND m.role = 'assistant'
                     AND trim(m.content, char(9, 10, 13, 32)) <> ''
                   ORDER BY m.seq DESC LIMIT 1
               ))
               FROM sessions s
               WHERE s.bot_id = bots.id
           )) AS last_reply_preview
    FROM bots
    WHERE id IN (SELECT bot FROM bot_access WHERE viewer = ?1)
"#;

async fn list_bots(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<BotRow>>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let rows = sqlx::query_as::<_, BotDbRow>(&format!("{BOT_SELECT} ORDER BY created_at ASC"))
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

    let welcome = crate::questions::welcome(&state, chat_model.as_deref(), name,
        body.instructions.as_deref().unwrap_or_default()).await;
    let err = |_| axum::http::StatusCode::INTERNAL_SERVER_ERROR;
    let mut tx = state.pool.begin().await.map_err(err)?;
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
    .execute(&mut *tx).await.map_err(err)?;
    let sid = new_entity_id();
    let now = now_unix();
    sqlx::query("INSERT INTO sessions (id, principal_id, bot_id, message_count, continuation_token, last_message_at, created_at) VALUES (?, ?, ?, 1, ?, ?, ?)")
        .bind(sid.as_bytes().as_slice()).bind(principal.as_bytes().as_slice()).bind(id.as_bytes().as_slice())
        .bind(crate::ids::new_opaque_token().as_bytes().as_slice()).bind(now).bind(now)
        .execute(&mut *tx).await.map_err(err)?;
    sqlx::query("INSERT INTO messages (session_id, seq, role, content, created_at, question_json) VALUES (?, 1, 'assistant', ?, ?, ?)")
        .bind(sid.as_bytes().as_slice()).bind(&welcome.question).bind(now).bind(sqlx::types::Json(&welcome))
        .execute(&mut *tx).await.map_err(err)?;
    tx.commit().await.map_err(err)?;

    state.notify_users(vec![principal], boots_stream::LiveEvent::Bots);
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

    state.notify_bot(bot, boots_stream::LiveEvent::Bots).await;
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
    state.notify_bot(bot, boots_stream::LiveEvent::Bots).await;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn delete_bot(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(bot_id): Path<String>,
) -> Result<axum::http::StatusCode, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let bot = parse_entity_id(&bot_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let res = sqlx::query(
        "DELETE FROM bots WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL",
    )
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if res.rows_affected() == 0 {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }
    // The membership rows have already cascaded away.
    state.notify_all(boots_stream::LiveEvent::Bots);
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

    let row = sqlx::query_as::<_, BotDbRow>(&format!("{BOT_SELECT} AND id = ?2"))
        .bind(entity_id_bytes(&principal).as_slice())
        .bind(entity_id_bytes(&bot).as_slice())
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
    owned: bool,
    shared: bool,
    is_global: bool,
    last_reply_preview: Option<String>,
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
            owned: self.owned,
            shared: self.shared,
            is_global: self.is_global,
            name: self.name,
            slug: self.slug,
            instructions: self.instructions,
            last_reply_preview: self.last_reply_preview,
            default_model: self.chat_model.clone().or(self.default_model),
            chat_model: self.chat_model,
            sub_agent_model: self.sub_agent_model,
            role_overrides,
            accent_color: self.accent_color,
            avatar_shape: self.avatar_shape,
        })
    }
}

#[tokio::test]
async fn preview_uses_latest_assistant_reply_across_chats() -> anyhow::Result<()> {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    let owner: Vec<u8> = sqlx::query_scalar("SELECT owner_principal_id FROM bots WHERE slug = 'default'")
        .fetch_one(&pool).await?;
    let preview = || async {
        sqlx::query_as::<_, BotDbRow>(BOT_SELECT)
            .bind(&owner)
            .fetch_one(&pool)
            .await
            .unwrap()
            .last_reply_preview
    };
    assert_eq!(preview().await, None);
    sqlx::raw_sql(
        "INSERT INTO sessions (id, principal_id, bot_id, continuation_token, created_at)
         SELECT zeroblob(16), owner_principal_id, id, randomblob(16), 1 FROM bots WHERE slug = 'default';
         INSERT INTO sessions (id, principal_id, bot_id, continuation_token, created_at)
         SELECT id, owner_principal_id, id, randomblob(16), 2 FROM bots WHERE slug = 'default';
         INSERT INTO messages (session_id, seq, role, content, created_at)
         SELECT id, 1, 'assistant', 'Older', 3 FROM sessions WHERE created_at = 2;
         INSERT INTO messages (session_id, seq, role, content, created_at) VALUES
         (zeroblob(16), 1, 'assistant', 'Nová odpověď', 3),
         (zeroblob(16), 2, 'user', 'Question', 4),
         (zeroblob(16), 3, 'assistant', '  ', 5);",
    ).execute(&pool).await?;
    assert_eq!(preview().await.as_deref(), Some("Nová odpověď"));
    sqlx::query("DELETE FROM sessions WHERE id = zeroblob(16)").execute(&pool).await?;
    assert_eq!(preview().await.as_deref(), Some("Older"));
    Ok(())
}

#[tokio::test]
async fn new_bot_starts_with_one_persisted_question() -> anyhow::Result<()> {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let owner = new_entity_id();
    sqlx::query("INSERT INTO principals (id, created_at) VALUES (?, 1)")
        .bind(owner.as_bytes().as_slice())
        .execute(&pool)
        .await?;
    let mut config = crate::config::Config::from_env()?;
    config.openrouter_api_key = None;
    let state = AppState::new(
        pool.clone(), config, crate::models::ModelRegistry::load(None)?, Default::default(),
    );
    let Json(bot) = create_bot(
        State(state),
        AuthPrincipal { principal_id: owner.to_string() },
        Json(serde_json::from_str(r#"{"name":"Max"}"#)?),
    ).await.unwrap();
    let rows: Vec<(i64, i64, String, String, String)> = sqlx::query_as(
        "SELECT s.message_count, m.seq, m.role, m.content, m.question_json
         FROM sessions s JOIN messages m ON m.session_id = s.id
         WHERE s.bot_id = ? AND s.principal_id = ?",
    )
    .bind(parse_entity_id(&bot.id)?.as_bytes().as_slice())
    .bind(owner.as_bytes().as_slice())
    .fetch_all(&pool)
    .await?;
    assert_eq!(rows.len(), 1);
    let (count, seq, role, content, json) = &rows[0];
    assert_eq!((*count, *seq, role.as_str()), (1, 1, "assistant"));
    let q = boots_stream::Question::parse(json).unwrap();
    assert!(q.multiple && q.question.contains("Max"));
    assert_eq!(&q.question, content);
    assert_eq!(bot.last_reply_preview.as_ref(), Some(content));
    Ok(())
}

#[tokio::test]
async fn only_owner_can_remove_bot_and_only_delete_erases_chats() -> anyhow::Result<()> {
    use axum::http::StatusCode;
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let owner = new_entity_id();
    sqlx::query("INSERT INTO principals (id, created_at) VALUES (?, 1)")
        .bind(owner.as_bytes().as_slice())
        .execute(&pool)
        .await?;
    let state = AppState::new(
        pool.clone(),
        crate::config::Config::from_env()?,
        crate::models::ModelRegistry::load(None)?,
        Default::default(),
    );
    let auth = || AuthPrincipal { principal_id: owner.to_string() };
    for permanent in [false, true] {
        let Json(bot) = create_bot(
            State(state.clone()),
            auth(),
            Json(serde_json::from_str(r#"{"name":"Test"}"#)?),
        ).await.unwrap();
        let target = || Path(bot.id.clone());
        let other = || AuthPrincipal { principal_id: new_entity_id().to_string() };
        assert_eq!(delete_bot(State(state.clone()), other(), target()).await, Err(StatusCode::NOT_FOUND));
        assert_eq!(archive_bot(State(state.clone()), other(), target()).await, Err(StatusCode::NOT_FOUND));
        let result = if permanent {
            delete_bot(State(state.clone()), auth(), target()).await
        } else {
            archive_bot(State(state.clone()), auth(), target()).await
        };
        assert_eq!(result, Ok(StatusCode::NO_CONTENT));
        let id = parse_entity_id(&bot.id)?;
        let counts: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM bots WHERE id=?1 AND archived_at IS NOT NULL),
                    (SELECT count(*) FROM sessions WHERE bot_id=?1),
                    (SELECT count(*) FROM messages JOIN sessions ON sessions.id=messages.session_id WHERE bot_id=?1)"
        ).bind(id.as_bytes().as_slice()).fetch_one(&pool).await?;
        assert_eq!(counts, if permanent { (0,0,0) } else { (1,1,1) });
    }
    Ok(())
}
