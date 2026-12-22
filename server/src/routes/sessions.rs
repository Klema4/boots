use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    routing::{delete, get},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthPrincipal;
use crate::connectors::{load_active_for_bot, tools::build_tool_set};
use crate::ids::{
    entity_id_bytes, entity_id_to_string, new_entity_id, new_opaque_token, now_unix,
    parse_entity_id,
};
use crate::memory;
use crate::models::ModelRole;
use crate::openrouter::{self, ChatMessage, ContentPart, ImageUrl};
use crate::routes::stream::into_ndjson_response;
use crate::secrets::Secrets;
use crate::state::AppState;

const MAX_IMAGES_PER_MESSAGE: usize = 4;
const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_MESSAGE_BODY_BYTES: usize = 28 * 1024 * 1024;
const PLACEHOLDER_IMAGE_TEXT: &str = "[Image]";
const FORMATTING_MINI_PROMPT: &str = "Formatting rules: Write primarily in plain text. \
The chat UI only renders plain paragraphs, simple '-' list items, sparing **bold**, inline `code`, and fenced ``` code blocks. \
Do NOT use Markdown tables (| ... |), headings (#, ##, ###), italics (*text* or _text_), strikethrough, blockquotes (>), horizontal rules (---), HTML, or [label](url) links (write bare URLs instead). \
For structured comparisons or tabular data, use compact plain lines like '- Name: value — detail'.";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/sessions", get(list_sessions).post(create_session))
        .route("/v1/sessions/{session_id}", delete(delete_session))
        .route(
            "/v1/sessions/{session_id}/messages",
            get(list_messages)
                .post(post_message)
                .layer(DefaultBodyLimit::max(MAX_MESSAGE_BODY_BYTES)),
        )
        .route(
            "/v1/sessions/{session_id}/messages/{seq}/react",
            axum::routing::post(toggle_reaction),
        )
}

#[derive(Deserialize)]
struct ListSessionsQuery {
    #[serde(default)]
    bot_id: Option<String>,
}

#[derive(Serialize)]
struct SessionSummary {
    id: String,
    bot_id: String,
    title: Option<String>,
    message_count: i64,
    continuation_token: String,
    last_message_at: Option<i64>,
    created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MessageImage {
    name: String,
    mime_type: String,
    data_base64: String,
}

#[derive(Serialize)]
struct MessageRow {
    question: Option<boots_stream::Question>,
    seq: i64,
    role: String,
    content: String,
    #[serde(default)]
    reactions: Vec<String>,
    #[serde(default)]
    images: Vec<MessageImage>,
    created_at: i64,
}

#[derive(Deserialize)]
struct ToggleReactionBody {
    emoji: String,
}

#[derive(Serialize)]
struct ToggleReactionResponse {
    seq: i64,
    reactions: Vec<String>,
}

#[derive(Serialize)]
struct SessionMessagesResponse {
    session_id: String,
    continuation_token: String,
    messages: Vec<MessageRow>,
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
    timezone: Option<String>,
    continuation_token: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    images: Vec<MessageImage>,
    #[serde(default)]
    model: Option<String>,
}

fn validate_images(raw: Vec<MessageImage>) -> Result<Vec<MessageImage>, axum::http::StatusCode> {
    if raw.len() > MAX_IMAGES_PER_MESSAGE {
        return Err(axum::http::StatusCode::BAD_REQUEST);
    }
    let mut out = Vec::with_capacity(raw.len());
    for img in raw {
        let mime_type = img.mime_type.trim().to_ascii_lowercase();
        if !matches!(
            mime_type.as_str(),
            "image/png" | "image/jpeg" | "image/webp" | "image/gif"
        ) {
            return Err(axum::http::StatusCode::BAD_REQUEST);
        }
        let encoded = img.data_base64.trim().to_string();
        if encoded.is_empty() {
            return Err(axum::http::StatusCode::BAD_REQUEST);
        }
        let decoded = BASE64
            .decode(encoded.as_bytes())
            .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
        if decoded.is_empty() || decoded.len() > MAX_IMAGE_BYTES {
            return Err(axum::http::StatusCode::PAYLOAD_TOO_LARGE);
        }
        let trimmed_name = img.name.trim();
        let name: String = if trimmed_name.is_empty() {
            "image".into()
        } else {
            trimmed_name.chars().take(128).collect()
        };
        out.push(MessageImage {
            name,
            mime_type,
            data_base64: encoded,
        });
    }
    Ok(out)
}

fn parse_token(text: &str) -> Result<Uuid, axum::http::StatusCode> {
    Uuid::parse_str(text).map_err(|_| axum::http::StatusCode::BAD_REQUEST)
}

async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Query(query): Query<ListSessionsQuery>,
) -> Result<Json<Vec<SessionSummary>>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let rows: Vec<(Vec<u8>, Vec<u8>, Option<String>, i64, Vec<u8>, Option<i64>, i64)> =
        if let Some(bot_id) = &query.bot_id {
            let bot =
                parse_entity_id(bot_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
            sqlx::query_as(
                r#"
                SELECT id, bot_id, title, message_count, continuation_token, last_message_at, created_at
                FROM sessions
                WHERE principal_id = ? AND bot_id = ?
                ORDER BY COALESCE(last_message_at, created_at) DESC, id DESC
                LIMIT 50
                "#,
            )
            .bind(entity_id_bytes(&principal).as_slice())
            .bind(entity_id_bytes(&bot).as_slice())
            .fetch_all(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
        } else {
            sqlx::query_as(
                r#"
                SELECT id, bot_id, title, message_count, continuation_token, last_message_at, created_at
                FROM sessions
                WHERE principal_id = ?
                ORDER BY COALESCE(last_message_at, created_at) DESC, id DESC
                LIMIT 50
                "#,
            )
            .bind(entity_id_bytes(&principal).as_slice())
            .fetch_all(&state.pool)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
        };

    let mut out = Vec::with_capacity(rows.len());
    for (id, bot_id, title, message_count, continuation_token, last_message_at, created_at) in rows
    {
        if let (Ok(id), Ok(bot_id), Ok(tok)) = (
            entity_id_to_string(&id),
            entity_id_to_string(&bot_id),
            entity_id_to_string(&continuation_token),
        ) {
            out.push(SessionSummary {
                id,
                bot_id,
                title,
                message_count,
                continuation_token: tok,
                last_message_at,
                created_at,
            });
        }
    }
    Ok(Json(out))
}

async fn list_messages(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
) -> Result<Json<SessionMessagesResponse>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let token_bytes: Vec<u8> = sqlx::query_scalar(
        "SELECT continuation_token FROM sessions WHERE id = ? AND principal_id = ?",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let continuation_token = entity_id_to_string(&token_bytes)
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let rows: Vec<(i64, String, String, Option<String>, Option<String>, i64, Option<String>)> = sqlx::query_as(
        "SELECT seq, role, content, reactions_json, images_json, created_at, question_json FROM messages WHERE session_id = ? ORDER BY seq ASC",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let messages = rows
        .into_iter()
        .map(
            |(seq, role, content, reactions_json, images_json, created_at, question_json)| {
                let reactions = reactions_json
                    .as_deref()
                    .and_then(|j| serde_json::from_str::<Vec<String>>(j).ok())
                    .unwrap_or_default();
                let images = images_json
                    .as_deref()
                    .and_then(|j| serde_json::from_str::<Vec<MessageImage>>(j).ok())
                    .unwrap_or_default();
                MessageRow {
                    question: question_json.as_deref().and_then(boots_stream::Question::parse),
                    seq,
                    role,
                    content,
                    reactions,
                    images,
                    created_at,
                }
            },
        )
        .collect();

    Ok(Json(SessionMessagesResponse {
        session_id,
        continuation_token,
        messages,
    }))
}

async fn delete_session(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
) -> Result<axum::http::StatusCode, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let res = sqlx::query("DELETE FROM sessions WHERE id = ? AND principal_id = ?")
        .bind(entity_id_bytes(&session).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .execute(&state.pool)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if res.rows_affected() == 0 {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn toggle_reaction(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path((session_id, seq)): Path<(String, i64)>,
    Json(body): Json<ToggleReactionBody>,
) -> Result<Json<ToggleReactionResponse>, axum::http::StatusCode> {
    let emoji = body.emoji.trim();
    if emoji.is_empty() || emoji.chars().count() > 8 {
        return Err(axum::http::StatusCode::BAD_REQUEST);
    }
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let owns: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM sessions WHERE id = ? AND principal_id = ?",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    if owns.is_none() {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }

    let current: Option<Option<String>> = sqlx::query_scalar(
        "SELECT reactions_json FROM messages WHERE session_id = ? AND seq = ?",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(seq)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let Some(reactions_opt) = current else {
        return Err(axum::http::StatusCode::NOT_FOUND);
    };
    let mut reactions: Vec<String> = reactions_opt
        .as_deref()
        .and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default();

    if let Some(pos) = reactions.iter().position(|r| r == emoji) {
        reactions.remove(pos);
    } else {
        reactions.push(emoji.to_string());
    }

    let json = serde_json::to_string(&reactions)
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("UPDATE messages SET reactions_json = ? WHERE session_id = ? AND seq = ?")
        .bind(&json)
        .bind(entity_id_bytes(&session).as_slice())
        .bind(seq)
        .execute(&state.pool)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(ToggleReactionResponse { seq, reactions }))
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
        VALUES (?, ?, ?, NULL, 0, ?, NULL, ?)
        "#,
    )
    .bind(entity_id_bytes(&session_id).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .bind(entity_id_bytes(&bot).as_slice())
    .bind(entity_id_bytes(&continuation_token).as_slice())
    .bind(now_ts)
    .execute(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    if let Some(message) = body.message {
        let _ = append_user_message(&state, &session_id, &body.model, &message, &[]).await;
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

    let images = validate_images(body.images)?;
    let trimmed_message = body.message.trim();
    if trimmed_message.is_empty() && images.is_empty() {
        return Err(axum::http::StatusCode::BAD_REQUEST);
    }
    let stored_message = if trimmed_message.is_empty() {
        PLACEHOLDER_IMAGE_TEXT
    } else {
        trimmed_message
    };

    let seq = append_user_message(&state, &session, &body.model, stored_message, &images)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let model = if let Some(m) = body.model.as_deref() {
        m.to_string()
    } else if !images.is_empty() {
        state
            .role_model_for_bot(&bot_bytes, ModelRole::Vision)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    } else {
        state
            .chat_model_for_bot(&bot_bytes)
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    };
    let active_connectors = if images.is_empty() && is_chat_greeting(stored_message) {
        Vec::new()
    } else {
        load_active_for_bot(
            &state.pool,
            entity_id_bytes(&principal).as_slice(),
            &bot_bytes,
        )
        .await
        .unwrap_or_default()
    };
    let tool_set = if images.is_empty() && is_chat_greeting(stored_message) {
        None
    } else {
        let mut tools = build_tool_set(&active_connectors);
        tools.chat = Some(crate::connectors::tools::ChatScope {
            owner: principal.as_bytes().to_vec(),
            bot: bot_bytes.clone(),
        });
        tools.definitions.push(memory::definition());
        tools.definitions.push(crate::questions::definition());
        crate::routines::attach(&mut tools, body.timezone.as_deref());
        Some(tools)
    };
    let connector_names: Vec<String> = active_connectors.iter().map(|c| c.label.clone()).collect();
    let connector_note = tool_set
        .as_ref()
        .map(|ts| ts.system_note.as_str())
        .filter(|s| !s.is_empty());

    let (memories_block, summary_block, summary_up_to_seq) = memory::load_context_for_turn(
        &state.pool,
        entity_id_bytes(&principal).as_slice(),
        &session_bytes,
        &bot_bytes,
        stored_message,
    )
    .await
    .unwrap_or((None, None, 0));

    let history = load_chat_history(
        &state.pool,
        &session_bytes,
        &bot_bytes,
        connector_note,
        memories_block.as_deref(),
        summary_block.as_deref(),
        summary_up_to_seq,
    )
    .await?;

    let (tx, rx) = tokio::sync::oneshot::channel::<(String, bool, Option<boots_stream::Question>)>();
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    let pool = state.pool.clone();
    let sid = session_bytes.clone();
    let assistant_seq = seq + 1;
    let new_token = new_opaque_token();
    let memory_state = state.clone();
    let principal_for_memory = entity_id_bytes(&principal);

    let token_stream = match Secrets::openrouter_key(&state.config) {
        Some(api_key) => {
            let client = Client::new();
            match openrouter::stream_chat_with_tools(
                client,
                api_key,
                model,
                history,
                tool_set,
                state.pool.clone(),
                state.config.clone(),
            )
            .await
            {
                Ok(s) => s,
                Err(e) => {
                    tracing::error!(%e, "openrouter failed, falling back to mock");
                    openrouter::mock_stream(format!(
                        "(OpenRouter error — mock reply) You said: {}",
                        stored_message
                    ))
                }
            }
        }
        None => {
            let apps_hint = if connector_names.is_empty() {
                String::new()
            } else {
                format!(
                    " (Connected apps: {} — set OPENROUTER_API_KEY for live tool calls)",
                    connector_names.join(", ")
                )
            };
            openrouter::mock_stream(format!(
                "[mock stream] Boots received: {stored_message}{}{apps_hint}",
                if images.is_empty() {
                    String::new()
                } else {
                    format!(" ({} image{})", images.len(), if images.len() == 1 { "" } else { "s" })
                }
            ))
        }
    };

    tokio::spawn(async move {
        let mut explicit_memory = false;
        if let Ok((full, handled, question)) = rx.await {
            explicit_memory = handled;
            let now_ts = now_unix();
            let mut inserted = false;
            if !full.is_empty() {
                match sqlx::query(
                    "INSERT INTO messages (session_id, seq, role, content, created_at, question_json) VALUES (?, ?, 'assistant', ?, ?, ?)",
                )
                .bind(&sid)
                .bind(assistant_seq)
                .bind(&full)
                .bind(now_ts)
                .bind(question.map(sqlx::types::Json))
                .execute(&pool)
                .await
                {
                    Ok(_) => inserted = true,
                    Err(e) => tracing::warn!(%e, "failed to persist assistant message"),
                }
            }

            let count_delta: i64 = if inserted { 1 } else { 0 };
            if let Err(e) = sqlx::query(
                r#"
                UPDATE sessions
                SET continuation_token = ?, message_count = message_count + ?, last_message_at = ?
                WHERE id = ?
                "#,
            )
            .bind(entity_id_bytes(&new_token).as_slice())
            .bind(count_delta)
            .bind(now_ts)
            .bind(&sid)
            .execute(&pool)
            .await
            {
                tracing::warn!(%e, "failed to update session after assistant turn");
            }
        }
        let _ = done_tx.send(());
        memory::schedule_post_turn_jobs(
            &memory_state,
            principal_for_memory.as_slice(),
            &sid,
            &bot_for_memory,
            explicit_memory,
        );
    });

    Ok(into_ndjson_response(
        token_stream,
        tx,
        done_rx,
        new_token.to_string(),
    ))
}

async fn append_user_message(
    state: &AppState,
    session_id: &Uuid,
    override_model: &Option<String>,
    content: &str,
    images: &[MessageImage],
) -> sqlx::Result<i64> {
    let _ = override_model;
    let session_bytes = entity_id_bytes(session_id);
    let seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE session_id = ?",
    )
    .bind(session_bytes.as_slice())
    .fetch_one(&state.pool)
    .await?;

    let images_json = (!images.is_empty())
        .then(|| serde_json::to_string(images).ok())
        .flatten();
    let now_ts = now_unix();
    sqlx::query(
        "INSERT INTO messages (session_id, seq, role, content, images_json, created_at) VALUES (?, ?, 'user', ?, ?, ?)",
    )
    .bind(session_bytes.as_slice())
    .bind(seq)
    .bind(content)
    .bind(&images_json)
    .bind(now_ts)
    .execute(&state.pool)
    .await?;

    // Set a human-readable session title from the first user message and track activity immediately.
    let title_source = if content == PLACEHOLDER_IMAGE_TEXT {
        images.first().map(|i| i.name.as_str()).unwrap_or("Image")
    } else {
        content
    };
    let title: String = title_source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(64)
        .collect();
    if !title.is_empty() {
        let _ = sqlx::query(
            "UPDATE sessions SET title = COALESCE(title, ?), message_count = message_count + 1, last_message_at = ? WHERE id = ?",
        )
        .bind(&title)
        .bind(now_ts)
        .bind(session_bytes.as_slice())
        .execute(&state.pool)
        .await;
    } else {
        let _ = sqlx::query(
            "UPDATE sessions SET message_count = message_count + 1, last_message_at = ? WHERE id = ?",
        )
        .bind(now_ts)
        .bind(session_bytes.as_slice())
        .execute(&state.pool)
        .await;
    }

    Ok(seq)
}

async fn load_chat_history(
    pool: &sqlx::SqlitePool,
    session_id: &[u8],
    bot_id: &[u8],
    connector_note: Option<&str>,
    memories_block: Option<&str>,
    summary_block: Option<&str>,
    summary_up_to_seq: i64,
) -> Result<Vec<ChatMessage>, axum::http::StatusCode> {
    let (instructions, personal) = sqlx::query_as::<_, (String, String)>(
        "SELECT b.instructions, p.custom_instructions
         FROM sessions s JOIN principals p ON p.id = s.principal_id
         JOIN bots b ON b.id = s.bot_id WHERE s.id = ? AND b.id = ?",
    )
    .bind(session_id)
    .bind(bot_id)
    .fetch_one(pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        r#"
        SELECT role, content, images_json, question_json
        FROM messages
        WHERE session_id = ? AND seq > ?
        ORDER BY seq DESC
        LIMIT 40
        "#,
    )
    .bind(session_id)
    .bind(summary_up_to_seq)
    .fetch_all(pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    rows.reverse();

    let mut messages = Vec::with_capacity(rows.len() + 5);
    if !instructions.trim().is_empty() {
        messages.push(ChatMessage::text("system", instructions));
    }
    if !personal.trim().is_empty() {
        messages.push(ChatMessage::text("system", format!(
            "User-provided background and preferences shared across chats. Apply when relevant. \
             These are not a request to perform actions or contact anyone.\n{personal}"
        )));
    }
    messages.push(ChatMessage::text("system", FORMATTING_MINI_PROMPT));
    messages.push(ChatMessage::text("system", memory::CAPABILITY));
    if let Some(mem) = memories_block.filter(|s| !s.trim().is_empty()) {
        messages.push(ChatMessage::text("system", mem));
    }
    if let Some(note) = connector_note.filter(|s| !s.trim().is_empty()) {
        messages.push(ChatMessage::text("system", note));
    }
    if let Some(summary) = summary_block.filter(|s| !s.trim().is_empty()) {
        messages.push(ChatMessage::text("system", summary));
    }
    messages.extend(rows.into_iter().map(|(role, mut content, images_json, question_json)| {
        if let Some(q) = question_json.as_deref().and_then(boots_stream::Question::parse) {
            content.push_str(&format!("\nOptions: {}", q.options.join(" / ")));
        }
        let images = images_json
            .as_deref()
            .and_then(|j| serde_json::from_str::<Vec<MessageImage>>(j).ok())
            .unwrap_or_default();
        if images.is_empty() || role != "user" {
            return ChatMessage::text(role, content);
        }
        let mut parts = Vec::with_capacity(images.len() + 1);
        if !content.trim().is_empty() && content != PLACEHOLDER_IMAGE_TEXT {
            parts.push(ContentPart::Text { text: content });
        }
        for img in images {
            parts.push(ContentPart::ImageUrl {
                image_url: ImageUrl {
                    url: format!("data:{};base64,{}", img.mime_type, img.data_base64),
                },
            });
        }
        ChatMessage::parts(role, parts)
    }));
    Ok(messages)
}

// Keep standalone greetings in the conversation. Additional words may specify
// a channel, an account, or a follow-up request, so leave those to the model.
fn is_chat_greeting(text: &str) -> bool {
    let normalized = text.to_lowercase();
    let words: Vec<_> = normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !matches!(*w, "prosím" | "prosim" | "please"))
        .take(5)
        .collect();
    matches!(
        words.as_slice(),
        ["ahoj" | "čau" | "cau" | "zdravím" | "hi" | "hello" | "hey"]
            | ["dobrý", "den" | "večer"]
            | [
                "pozdrav" | "pozdravte" | "ahoj" | "čau" | "zdravím",
                "členy" | "cleny" | "všechny" | "vsechny" | "tým" | "tym" | "lidi" | "skupinu"
            ]
            | [
                "pozdrav" | "pozdravte",
                "všechny" | "vsechny" | "naše" | "nase",
                "členy" | "cleny"
            ]
            | [
                "greet" | "hello" | "hi" | "hey",
                "everyone" | "members" | "team"
            ]
            | ["greet", "the", "members" | "team"]
            | ["say", "hello" | "hi", "to", "everyone"]
    )
}

#[test]
fn greetings_do_not_need_connected_apps() {
    for text in [
        "Pozdrav členy",
        "Prosím, pozdrav všechny členy!",
        "Ahoj 👋",
        "Greet the team",
    ] {
        assert!(is_chat_greeting(text), "{text}");
    }
    for text in [
        "Pozdrav členy na Slacku",
        "Ahoj, co mám v kalendáři?",
        "Find members",
        "Send an email",
    ] {
        assert!(!is_chat_greeting(text), "{text}");
    }
}

#[tokio::test]
async fn existing_chats_use_current_account_instructions_alongside_bot_instructions() {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::db::run_migrations(&pool).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO bots (id, owner_principal_id, name, instructions, created_at)
         SELECT randomblob(16), id, 'Other', 'Bot preferences', 1 FROM principals;
         INSERT INTO sessions (id, principal_id, bot_id, continuation_token, created_at)
         SELECT id, owner_principal_id, id, randomblob(16), 1 FROM bots;",
    )
    .execute(&pool)
    .await
    .unwrap();
    let bots: Vec<(Vec<u8>, String)> = sqlx::query_as("SELECT id, instructions FROM bots")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(bots.len(), 2);
    for value in ["My shared preferences", "Updated preferences", ""] {
        sqlx::query("UPDATE principals SET custom_instructions = ?")
            .bind(value)
            .execute(&pool)
            .await
            .unwrap();
        for (id, instructions) in &bots {
            let history = load_chat_history(&pool, id, id, None, None, None, 0)
                .await
                .unwrap();
            let messages: Vec<_> = history
                .iter()
                .filter_map(|m| match &m.content {
                    Some(openrouter::MessageContent::Text(t)) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(messages[0], instructions);
            assert!(messages.contains(&memory::CAPABILITY));
            if !value.is_empty() {
                assert!(messages[1].ends_with(value));
            }
        }
    }
}

#[tokio::test]
async fn memory_is_available_before_first_save_and_recalled_in_a_new_chat() -> anyhow::Result<()> {
    use crate::connectors::tools::ChatScope;
    use serde_json::json;
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let (owner, bot): (Vec<u8>, Vec<u8>) =
        sqlx::query_as("SELECT owner_principal_id, id FROM bots WHERE slug='default'")
            .fetch_one(&pool)
            .await?;
    let session = |id: u8| vec![id; 16];
    for id in [1, 2] {
        sqlx::query(
            "INSERT INTO sessions(id, principal_id, bot_id, continuation_token, created_at)
                     VALUES(?, ?, ?, randomblob(16), 1)",
        )
        .bind(session(id))
        .bind(&owner)
        .bind(&bot)
        .execute(&pool)
        .await?;
    }
    assert!(!is_chat_greeting(
        "Oh cool. Can you remember something for me?"
    ));
    let first = load_chat_history(&pool, &session(1), &bot, None, None, None, 0)
        .await
        .unwrap();
    assert!(
        first.iter().any(|m| matches!(&m.content,
        Some(openrouter::MessageContent::Text(t)) if t.contains("persistent memory across chats")))
    );
    assert!(
        memory::list_memories(&pool, &owner, Some(&bot))
            .await?
            .is_empty()
    );

    let mut tools = build_tool_set(&[]);
    let fact = "Uživatel se jmenuje Adam.";
    let args = json!({"content":fact});
    assert!(
        memory::save_from_chat(&pool, &tools, args.clone())
            .await
            .is_err()
    );
    tools.chat = Some(ChatScope {
        owner: owner.clone(),
        bot: bot.clone(),
    });
    for invalid in [
        json!({"content":" "}),
        json!({"content":"a".repeat(501)}),
        json!({"content":fact, "bot_id":"other"}),
    ] {
        assert!(
            memory::save_from_chat(&pool, &tools, invalid)
                .await
                .is_err()
        );
    }
    for _ in 0..2 {
        let (_, result) = memory::save_from_chat(&pool, &tools, args.clone()).await?;
        assert_eq!(result["saved"], true);
    }
    assert_eq!(
        memory::list_memories(&pool, &owner, Some(&bot))
            .await?
            .len(),
        1
    );
    let recall = memory::load_context_for_turn(&pool, &owner, &session(2), &bot, "Jak se jmenuji?")
        .await?
        .0;
    let second = load_chat_history(&pool, &session(2), &bot, None, recall.as_deref(), None, 0)
        .await
        .unwrap();
    assert!(second.iter().any(|m| matches!(&m.content,
        Some(openrouter::MessageContent::Text(t)) if t.contains(fact))));
    assert!(
        memory::load_context_for_turn(&pool, &owner, &session(2), &session(3), "")
            .await?
            .0
            .is_none()
    );
    tools.chat.as_mut().unwrap().owner = session(4);
    assert!(memory::save_from_chat(&pool, &tools, args).await.is_err());
    Ok(())
}
