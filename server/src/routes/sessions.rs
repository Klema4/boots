//! Chats and messages, and the turn that answers one.

mod reactions;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::{delete, get},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use boots_stream::providers::ChatRoute;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthPrincipal;
use crate::connectors::{http::model_client, load_active_for_bot, tools::build_tool_set};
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
pub(super) const MAX_MESSAGE_BODY_BYTES: usize = 28 * 1024 * 1024;
const PLACEHOLDER_IMAGE_TEXT: &str = "[Image]";
const CHAT_GUIDANCE: &str = "Follow the bot's voice and the user's requested format. By default, reply in the user's language and match their tone. \
Answer the actual question first. Use relevant details from the conversation without recapping it. \
For a simple exchange a sentence may be enough. For complex work give the reasoning, concrete details and caveats the user needs. \
Check what tools actually returned before claiming success. Say what remains uncertain or incomplete. \
Skip stock openings, repetitive summaries and routine offers to help. Ask a follow-up only when the answer matters. \
Write in short paragraphs, one thought per paragraph. Use lists only when they help. \
Chat supports plain text, dash lists, **bold**, inline `code`, fenced code and bare URLs. Avoid headings, tables, HTML and other Markdown.";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/sessions", get(list_sessions).post(create_session))
        .route("/v1/sessions/{session_id}", delete(delete_session))
        .route("/v1/sessions/{session_id}/desktop", get(super::desktop::upgrade))
        .route(
            "/v1/sessions/{session_id}/messages",
            get(list_messages)
                .post(post_message)
                .layer(DefaultBodyLimit::max(MAX_MESSAGE_BODY_BYTES)),
        )
        // Older servers ignore unknown JSON fields. A distinct path prevents
        // a personal turn from silently using server credits on downgrade.
        .route(
            "/v1/sessions/{session_id}/routed",
            axum::routing::post(post_routed).layer(DefaultBodyLimit::max(MAX_MESSAGE_BODY_BYTES)),
        )
        .route("/v1/sessions/{session_id}/stop", axum::routing::post(stop_reply))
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

pub use boots_stream::providers::MessageImage;

#[derive(Serialize)]
struct MessageRow {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_results: Vec<boots_stream::ToolResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    routine: Option<boots_stream::RoutineTrigger>,
    author: Option<String>,
    author_id: Option<String>,
    question: Option<boots_stream::Question>,
    bot_exchange: Option<boots_stream::BotExchange>,
    seq: i64,
    role: String,
    content: String,
    #[serde(default)]
    reactions: Vec<String>,
    /// As stored. Pictures are large, so they are not decoded and encoded again.
    images: Box<serde_json::value::RawValue>,
    created_at: i64,
}

#[derive(Deserialize)]
struct ToggleReactionBody {
    emoji: String,
}

#[derive(Serialize)]
struct ToggleReactionResponse {
    added: bool,
    seq: i64,
    reactions: Vec<String>,
}

#[derive(Deserialize)]
struct ListMessagesQuery {
    /// Returns only the newest messages. Everything is returned without a limit.
    limit: Option<i64>,
    /// Returns messages older than this `seq`.
    before: Option<i64>,
}

#[derive(Serialize)]
struct SessionMessagesResponse {
    session_id: String,
    continuation_token: String,
    /// Older messages exist before the first returned one.
    has_more: bool,
    /// A reply is being written right now.
    replying: bool,
    messages: Vec<MessageRow>,
}

#[derive(Deserialize)]
struct CreateSessionBody {
    bot_id: String,
    #[serde(default)]
    message: Option<String>,
}

#[derive(Serialize)]
struct CreateSessionResponse {
    session_id: String,
    continuation_token: String,
}

#[derive(Deserialize)]
pub(super) struct PostMessageBody {
    reaction_to: Option<(i64, String)>,
    #[serde(default)]
    computer_images: bool,
    timezone: Option<String>,
    continuation_token: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    images: Vec<MessageImage>,
    #[serde(default)]
    model: Option<String>,
    route: Option<ChatRoute>,
    /// Tells the bot where the user is when the message does not come from a Boots app.
    #[serde(skip)]
    place: Option<String>,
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
                WHERE bot_id IN (SELECT bot FROM bot_access WHERE viewer=?) AND bot_id = ?
                ORDER BY COALESCE(last_message_at, created_at) DESC, id DESC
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
                WHERE bot_id IN (SELECT bot FROM bot_access WHERE viewer=?)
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
    Query(page): Query<ListMessagesQuery>,
) -> Result<Json<SessionMessagesResponse>, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let token_bytes: Vec<u8> = sqlx::query_scalar(
        "SELECT continuation_token FROM sessions WHERE id = ? AND bot_id IN (SELECT bot FROM bot_access WHERE viewer=?)",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let continuation_token = entity_id_to_string(&token_bytes)
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    #[derive(sqlx::FromRow)]
    struct StoredMessage {
        tool_results_json: Option<sqlx::types::Json<Vec<boots_stream::ToolResult>>>,
        seq: i64,
        role: String,
        content: String,
        reactions_json: Option<String>,
        images_json: Option<String>,
        created_at: i64,
        question_json: Option<String>,
        bot_exchange_json: Option<sqlx::types::Json<boots_stream::BotExchange>>,
        routine_json: Option<sqlx::types::Json<boots_stream::RoutineTrigger>>,
        author: Option<String>,
        author_id: Option<Vec<u8>>,
    }
    // One extra row tells whether there are more. SQLite treats -1 as no limit.
    let limit = page.limit.map(|limit| limit.clamp(1, 500));
    let mut rows = sqlx::query_as::<_, StoredMessage>(
        "SELECT m.seq, m.role, m.content, m.reactions_json, m.images_json, m.created_at,
                m.question_json, m.tool_results_json, m.bot_exchange_json, m.routine_json, m.author AS author_id,
                p.avatar || ' ' || COALESCE(p.display_name,'Member') AS author
         FROM messages m LEFT JOIN principals p ON p.id=m.author
         WHERE m.session_id = ? AND m.seq < ? ORDER BY m.seq DESC LIMIT ?",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(page.before.unwrap_or(i64::MAX))
    .bind(limit.map_or(-1, |limit| limit + 1))
    .fetch_all(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    let has_more = limit.is_some_and(|limit| rows.len() as i64 > limit);
    if has_more {
        rows.pop();
    }
    rows.reverse();

    let messages = rows
        .into_iter()
        .map(
            |StoredMessage {
                tool_results_json,
                seq,
                role,
                content,
                reactions_json,
                images_json,
                created_at,
                question_json,
                bot_exchange_json,
                routine_json,
                author,
                author_id,
            }| {
                let reactions = reactions_json
                    .as_deref()
                    .and_then(|j| serde_json::from_str::<Vec<String>>(j).ok())
                    .unwrap_or_default();
                let images = images_json
                    .and_then(|json| serde_json::value::RawValue::from_string(json).ok())
                    .filter(|json| json.get().starts_with('['))
                    .unwrap_or_else(|| serde_json::value::to_raw_value(&[(); 0]).expect("empty list"));
                MessageRow {
                    tool_results: tool_results_json.map(|value| value.0).unwrap_or_default(),
                    bot_exchange: bot_exchange_json.map(|value| value.0),
                    routine: routine_json.map(|value| value.0),
                    author,
                    author_id: author_id.and_then(|id| entity_id_to_string(&id).ok()),
                    question: question_json
                        .as_deref()
                        .and_then(boots_stream::Question::parse),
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
        has_more,
        replying: state.is_replying(session),
        messages,
    }))
}

/// Ends the running reply. The text written so far is kept.
async fn stop_reply(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
) -> Result<axum::http::StatusCode, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    sqlx::query("SELECT 1 FROM sessions WHERE id = ? AND bot_id IN (SELECT bot FROM bot_access WHERE viewer=?)")
        .bind(entity_id_bytes(&session).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(axum::http::StatusCode::NOT_FOUND)?;
    if state.stop_reply(session) {
        Ok(axum::http::StatusCode::NO_CONTENT)
    } else {
        Err(axum::http::StatusCode::CONFLICT)
    }
}

async fn delete_session(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
) -> Result<axum::http::StatusCode, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;

    let deleted = sqlx::query_scalar::<_, Uuid>(
        "DELETE FROM sessions WHERE id = ? AND bot_id IN (SELECT bot FROM bot_scope WHERE owner=?) RETURNING bot_id",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;
    state.chat_changed(deleted, session, true).await;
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

    let visible: Option<Uuid> = sqlx::query_scalar(
        "SELECT bot_id FROM sessions WHERE id = ? AND bot_id IN (SELECT bot FROM bot_access WHERE viewer=?)",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    let bot = visible.ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let current: Option<Option<String>> = sqlx::query_scalar(
        "SELECT reactions_json FROM messages WHERE session_id = ? AND seq = ?",
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(seq)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let Some(reactions_opt) = current else {
        return Err(axum::http::StatusCode::NOT_FOUND);
    };
    let mut reactions: Vec<String> = reactions_opt
        .as_deref()
        .and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default();

    let added = if let Some(pos) = reactions.iter().position(|r| r == emoji) {
        reactions.remove(pos);
        false
    } else {
        reactions.push(emoji.to_string());
        true
    };

    let json = serde_json::to_string(&reactions)
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("UPDATE messages SET reactions_json = ? WHERE session_id = ? AND seq = ?")
        .bind(&json)
        .bind(entity_id_bytes(&session).as_slice())
        .bind(seq)
        .execute(&mut *tx)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.chat_changed(bot, session, false).await;
    Ok(Json(ToggleReactionResponse { seq, reactions, added }))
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

    let bot_exists: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM bot_access WHERE bot=? AND viewer=?")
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
        append_user_message(&state, &session_id, &principal, &message, &[])
            .await
            .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    state.chat_changed(bot, session_id, false).await;
    Ok(Json(CreateSessionResponse {
        session_id: session_id.to_string(),
        continuation_token: continuation_token.to_string(),
    }))
}

async fn post_routed(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
    Json(body): Json<PostMessageBody>,
) -> Result<axum::response::Response, StatusCode> {
    if body.route.is_none() {
        return Err(StatusCode::BAD_REQUEST);
    }
    post_message(State(state), auth, Path(session_id), Json(body)).await
}

async fn post_message(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
    Json(body): Json<PostMessageBody>,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    use axum::response::IntoResponse;
    let server = matches!(body.route, None | Some(ChatRoute::Server { .. }));
    match run_turn(state, auth, session_id, body, None).await {
        Err(StatusCode::SERVICE_UNAVAILABLE) if server => Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"error":"Server chat is unavailable. Open Settings → Models to add or select a provider."})),
        ).into_response()),
        result => result,
    }
}

pub(super) async fn run_turn(
    state: AppState,
    auth: AuthPrincipal,
    session_id: String,
    body: PostMessageBody,
    desktop: Option<crate::desktop::Desktop>,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    let principal = parse_entity_id(&auth.principal_id)
        .map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let session = parse_entity_id(&session_id).map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let client_token = parse_token(&body.continuation_token)?;

    let turn = state
        .begin_turn(session)
        .ok_or(axum::http::StatusCode::CONFLICT)?;
    let row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, bool, Vec<u8>)>(
        r#"
        SELECT bot_id, continuation_token, id, shared, owner
        FROM sessions JOIN bot_scope ON bot=bot_id
        WHERE id = ? AND bot_id IN (SELECT bot FROM bot_access WHERE viewer=?)
        "#,
    )
    .bind(entity_id_bytes(&session).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let (bot_bytes, stored_token_bytes, session_bytes, shared, owner) = row;
    // Shared subscriptions get only the history visible to chat members.
    let direct = desktop.is_some();
    if body.route.is_some() && (direct || body.model.is_some()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let personal = matches!(body.route, Some(ChatRoute::Personal { .. }));
    let remote = matches!(body.route, Some(ChatRoute::Desktop { .. }));
    let local = direct || remote;
    if personal && (shared || owner != principal.as_bytes()) {
        return Err(axum::http::StatusCode::FORBIDDEN);
    }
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
    let feedback = if let Some((seq, emoji)) = &body.reaction_to {
        if !trimmed_message.is_empty() || !images.is_empty() { return Err(StatusCode::BAD_REQUEST); }
        Some(reactions::context(&state.pool, session, *seq, emoji).await?)
    } else { None };
    if feedback.is_none() && trimmed_message.is_empty() && images.is_empty() {
        return Err(axum::http::StatusCode::BAD_REQUEST);
    }
    let stored_message = if trimmed_message.is_empty() {
        PLACEHOLDER_IMAGE_TEXT
    } else {
        trimmed_message
    };

    let bot = Uuid::from_slice(&bot_bytes).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Reject forged, unavailable or stale choices before writing the user's message.
    let mut desktop = desktop;
    let mut computer_images = body.computer_images;
    let mut selected = body.model;
    let key = match &body.route {
        Some(ChatRoute::Personal { key_id, model }) => {
            let id = parse_entity_id(key_id).map_err(|_| StatusCode::BAD_REQUEST)?;
            let mut account = Secrets::personal_key(&state, principal, id, session).await?;
            if !crate::model_settings::valid_model(model) {
                return Err(StatusCode::BAD_REQUEST);
            }
            account
                .select(model)
                .await
                .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
            Some(openrouter::ChatKey::Personal(account))
        }
        _ if local => None,
        _ => Secrets::openrouter_key(&state.config).map(openrouter::ChatKey::Server),
    };
    match body.route {
        Some(ChatRoute::Desktop { provider }) => {
            desktop = Some(
                state
                    .relays
                    .reserve(principal, provider, session, bot, &images)?,
            );
            computer_images = provider != boots_stream::providers::Provider::Antigravity;
        }
        Some(ChatRoute::Personal { model, .. } | ChatRoute::Server { model }) => {
            selected = Some(model);
        }
        None => {}
    }
    if let Some(id) = &selected {
        if !crate::model_settings::valid_model(id) {
            return Err(StatusCode::BAD_REQUEST);
        }
        if !personal && !state.global_models.read().await.allows(id) {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    if desktop.is_none() && key.is_none() {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let reacting = feedback.is_some();
    let seq = if let Some((last, _)) = &feedback {
        *last
    } else {
        let seq = append_user_message(&state, &session, &principal, stored_message, &images)
            .await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        state.chat_changed(bot, session, false).await;
        seq
    };
    let shared_desktop = shared && local;
    if let Some(client) = &mut desktop {
        client.shared = shared;
    }
    let tools_enabled = !reacting && !shared_desktop &&
        !matches!(&key, Some(openrouter::ChatKey::Personal(account)) if !account.tools);
    let active_connectors =
        if !tools_enabled || shared || images.is_empty() && is_chat_greeting(stored_message) {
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
    let tool_set = if !tools_enabled || images.is_empty() && is_chat_greeting(stored_message) {
        None
    } else {
        let mut tools = build_tool_set(&active_connectors);
        tools.chat = Some(crate::connectors::tools::ChatScope {
            owner: owner.clone(),
            bot: bot_bytes.clone(),
            private_session: (!shared).then_some(session),
        });
        tools.definitions.push(memory::definition());
        tools.definitions.push(crate::questions::definition());
        if !shared {
            if body.place.is_none() && owner == principal.as_bytes() {
                crate::vault::attach(&state, &mut tools).await;
            }
            // The desktop client attaches this turn's images to every generation.
            if (!local || images.is_empty())
                && let Err(error) = crate::bot_messages::attach(&state.pool, &mut tools).await
            {
                tracing::warn!(%error, "could not list private bots");
            }
            crate::routes::runners::attach(&state, &mut tools, stored_message);
            if !stored_message.starts_with("/run local ") {
                crate::routes::runners::terminal::attach(
                    &state,
                    &mut tools,
                    !local || computer_images,
                )
                .await;
            }
            crate::routines::attach(&mut tools, body.timezone.as_deref());
            // Replies in a Discord chat are posted there anyway.
            if body.place.is_none()
                && let Err(error) = crate::discord::attach(&state.pool, &mut tools).await
            {
                tracing::warn!(%error, "could not check the discord link");
            }
        }
        Some(tools)
    };
    let notes = [body.place.as_deref(), tool_set.as_ref().map(|ts| ts.system_note.as_str())];
    let connector_note = notes.into_iter().flatten().collect::<Vec<_>>().join("\n\n");

    let (memories_block, summary_block, summary_up_to_seq) = if shared_desktop || reacting {
        (None, None, 0)
    } else {
        memory::load_context_for_turn(&state.pool, &owner, &session_bytes, &bot_bytes, stored_message)
            .await
            .unwrap_or((None, None, 0))
    };

    let mut history = load_chat_history(
        &state.pool,
        &session_bytes,
        &bot_bytes,
        Some(&connector_note),
        memories_block.as_deref(),
        summary_block.as_deref(),
        summary_up_to_seq,
        shared_desktop,
    )
    .await?;

    let interactive = body.place.is_none();
    if let Some((_, prompt)) = feedback {
        history.push(ChatMessage::text("user", prompt));
    } else if interactive {
        history.insert(0, ChatMessage::text("system", reactions::INSTRUCTIONS));
    }

    let (tx, rx) = tokio::sync::oneshot::channel::<super::stream::TurnReply>();
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    let pool = state.pool.clone();
    let sid = session_bytes.clone();
    let assistant_seq = seq + 1;
    let new_token = new_opaque_token();
    let memory_state = state.clone();
    let principal_for_memory = owner;

    let token_stream = if let Some(desktop) = desktop {
        openrouter::stream_desktop(desktop, history, tool_set, state.clone())
    } else {
        let model = if let Some(m) = selected {
            m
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
        let api_key = key.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        let provider = api_key.name();
        let client = match &api_key {
            openrouter::ChatKey::Personal(account) => account.client(),
            _ => model_client(),
        };
        match openrouter::stream_chat_with_tools(
            client,
            api_key,
            model,
            history,
            tool_set,
            state.clone(),
        )
        .await
        {
            Ok(s) => s,
            Err(e) => {
                let message = format!(
                    "{provider} request failed. {}",
                    openrouter::request_error(&e)
                );
                futures::stream::once(async move { openrouter::TurnEvent::Failed(message) })
                    .boxed()
            }
        }
    };

    let token_stream = if interactive {
        reactions::filter(token_stream, pool.clone(), session, seq, reacting)
    } else { token_stream };

    // A mobile turn can continue on the connected computer when the phone sleeps.
    let token_stream = if direct {
        token_stream
    } else {
        token_stream.take_until(state.on_stop(session)).boxed()
    };

    tokio::spawn(async move {
        let mut explicit_memory = false;
        if let Ok(super::stream::TurnReply { mut previous, full, tool_results, question, exchange }) = rx.await {
            explicit_memory = tool_results.iter().any(|result| result.tool == crate::memory::TOOL);
            let now_ts = now_unix();
            if !full.is_empty() || exchange.is_some() || !tool_results.is_empty() || question.is_some() {
                previous.push(full);
            }
            // Publish all bubbles and the new continuation token together.
            let persist = async {
                let mut tx = pool.begin().await?;
                for (i, part) in previous.iter().enumerate() {
                    let first = i == 0;
                    let last = i + 1 == previous.len();
                    sqlx::query(
                        "INSERT INTO messages (session_id, seq, role, content, created_at, question_json, bot_exchange_json, tool_results_json) VALUES (?, ?, 'assistant', ?, ?, ?, ?, ?)",
                    )
                    .bind(&sid)
                    .bind(assistant_seq + i as i64)
                    .bind(part.trim_end())
                    .bind(now_ts)
                    .bind(question.as_ref().filter(|_| last).map(sqlx::types::Json))
                    .bind(exchange.as_ref().filter(|_| first).map(sqlx::types::Json))
                    .bind((first && !tool_results.is_empty()).then_some(sqlx::types::Json(&tool_results)))
                    .execute(&mut *tx)
                    .await?;
                }
                sqlx::query(
                    "UPDATE sessions SET continuation_token = ?, message_count = message_count + ?, last_message_at = ? WHERE id = ?",
                )
                .bind(entity_id_bytes(&new_token).as_slice())
                .bind(previous.len() as i64)
                .bind(now_ts)
                .bind(&sid)
                .execute(&mut *tx)
                .await?;
                tx.commit().await
            };
            if let Err(e) = persist.await {
                tracing::warn!(%e, "failed to persist assistant reply");
                return;
            }
        }
        drop(turn);
        memory_state.chat_changed(bot, session, false).await;
        let _ = done_tx.send(());
        // Personal and desktop turns must not silently incur server charges.
        if local || personal || reacting {
            return;
        }
        #[cfg(test)]
        if memory_state.test_chat_endpoint.is_some() {
            return;
        }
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
        !direct,
        interactive,
    ))
}

/// A message that reached the server without a Boots app.
pub(crate) struct Ask {
    pub text: String,
    pub images: Vec<MessageImage>,
    pub timezone: Option<String>,
    pub place: String,
}

pub(crate) struct Answer {
    pub text: String,
    /// With the number of the message that contains it.
    pub question: Option<(i64, boots_stream::Question)>,
}

/// Sends a message on behalf of the user and waits for the whole reply. Fails with `CONFLICT`
/// while the bot is replying to something else in this chat.
pub(crate) async fn ask(
    state: AppState,
    user: Uuid,
    session: Uuid,
    ask: Ask,
) -> Result<Answer, axum::http::StatusCode> {
    let failed = |_| axum::http::StatusCode::INTERNAL_SERVER_ERROR;
    let token: Uuid = sqlx::query_scalar("SELECT continuation_token FROM sessions WHERE id=?")
        .bind(session)
        .fetch_optional(&state.pool)
        .await
        .map_err(failed)?
        .ok_or(axum::http::StatusCode::NOT_FOUND)?;
    let body = PostMessageBody {
        reaction_to: None,
        computer_images: false,
        timezone: ask.timezone,
        continuation_token: token.to_string(),
        message: ask.text,
        images: ask.images,
        model: None,
        route: None,
        place: Some(ask.place),
    };
    let auth = AuthPrincipal { principal_id: user.to_string() };
    let pool = state.pool.clone();
    let response = run_turn(state, auth, session.to_string(), body, None).await?;
    let mut lines = response.into_body().into_data_stream();
    let mut answer = Answer { text: String::new(), question: None };
    let mut buffer = Vec::new();
    while let Some(Ok(bytes)) = lines.next().await {
        buffer.extend_from_slice(&bytes);
        while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buffer.drain(..=end).collect();
            let event = std::str::from_utf8(&line).ok().and_then(boots_stream::parse_ndjson_line);
            let Some(event) = event else { continue };
            match (event.event_type.as_str(), event.text, event.question) {
                ("text.delta", Some(text), _) => answer.text.push_str(&text),
                ("question", _, Some(question)) => answer.question = Some((0, question)),
                _ => {}
            }
        }
    }
    if let Some((seq, _)) = &mut answer.question {
        *seq = sqlx::query_scalar(
            "SELECT COALESCE(max(seq),0) FROM messages WHERE session_id=? AND question_json IS NOT NULL",
        )
        .bind(session)
        .fetch_one(&pool)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(answer)
}

async fn append_user_message(
    state: &AppState,
    session_id: &Uuid,
    author: &Uuid,
    content: &str,
    images: &[MessageImage],
) -> sqlx::Result<i64> {
    let session_bytes = entity_id_bytes(session_id);
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE session_id = ?",
    )
    .bind(session_bytes.as_slice())
    .fetch_one(&mut *tx)
    .await?;

    let images_json = (!images.is_empty())
        .then(|| serde_json::to_string(images).ok())
        .flatten();
    let now_ts = now_unix();
    sqlx::query(
        "INSERT INTO messages (session_id, seq, role, content, images_json, created_at, author) VALUES (?, ?, 'user', ?, ?, ?, ?)",
    )
    .bind(session_bytes.as_slice())
    .bind(seq)
    .bind(content)
    .bind(&images_json)
    .bind(now_ts).bind(author.as_bytes().as_slice())
    .execute(&mut *tx)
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
    sqlx::query(
        "UPDATE sessions SET title = COALESCE(title, NULLIF(?, '')), message_count = message_count + 1, last_message_at = ? WHERE id = ?",
    )
    .bind(&title)
    .bind(now_ts)
    .bind(session_bytes.as_slice())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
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
    shared_desktop: bool,
) -> Result<Vec<ChatMessage>, axum::http::StatusCode> {
    let (instructions, personal) = sqlx::query_as::<_, (String, String)>(
        "SELECT b.instructions, CASE WHEN (SELECT shared FROM bot_scope WHERE bot=b.id)=0 THEN p.custom_instructions ELSE '' END
         FROM sessions s JOIN bots b ON b.id = s.bot_id
         JOIN principals p ON p.id = b.owner_principal_id WHERE s.id = ? AND b.id = ?",
    )
    .bind(session_id)
    .bind(bot_id)
    .fetch_one(pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        r#"
        SELECT role, CASE WHEN author IS NOT NULL AND (SELECT shared FROM bot_scope JOIN sessions ON bot=bot_id WHERE id=messages.session_id) THEN
          (SELECT coalesce(display_name,'Member') FROM principals WHERE id=author) || ': ' || content ELSE content END, images_json, question_json
        FROM messages
        WHERE session_id = ? AND seq > ?
          AND (NOT ? OR role IN ('user', 'assistant'))
        ORDER BY seq DESC
        LIMIT 40
        "#,
    )
    .bind(session_id)
    .bind(summary_up_to_seq)
    .bind(shared_desktop)
    .fetch_all(pool)
    .await
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    rows.reverse();

    let mut messages = Vec::with_capacity(rows.len() + 5);
    if !shared_desktop && !instructions.trim().is_empty() {
        messages.push(ChatMessage::text("system", instructions));
    }
    if !shared_desktop && !personal.trim().is_empty() {
        messages.push(ChatMessage::text("system", format!(
            "User-provided background and preferences shared across chats. Apply when relevant. \
             These are not a request to perform actions or contact anyone.\n{personal}"
        )));
    }
    messages.push(ChatMessage::text("system", CHAT_GUIDANCE));
    if !shared_desktop { messages.push(ChatMessage::text("system", memory::CAPABILITY)); }
    if let Some(mem) = memories_block.filter(|s| !s.trim().is_empty()) {
        messages.push(ChatMessage::text("system", mem));
    }
    if let Some(note) = connector_note.filter(|s| !s.trim().is_empty()) {
        messages.push(ChatMessage::text("system", note));
    }
    if let Some(summary) = summary_block.filter(|s| !s.trim().is_empty()) {
        messages.push(ChatMessage::text("system", summary));
    }
    for (role, mut content, images_json, question_json) in rows {
        if let Some(q) = question_json.as_deref().and_then(boots_stream::Question::parse) {
            content.push_str(&format!("\nOptions: {}", q.options.join(" / ")));
        }
        // Keep consecutive bubbles in a single model turn, even for providers
        // that require alternating user and assistant messages.
        if role == "assistant"
            && let Some(last) = messages.last_mut()
            && last.role == "assistant"
            && let Some(openrouter::MessageContent::Text(previous)) = &mut last.content
        {
            previous.push_str("\n\n");
            previous.push_str(&content);
            continue;
        }
        let images = images_json
            .as_deref()
            .and_then(|j| serde_json::from_str::<Vec<MessageImage>>(j).ok())
            .unwrap_or_default();
        if images.is_empty() || role != "user" {
            messages.push(ChatMessage::text(role, content));
            continue;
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
        messages.push(ChatMessage::parts(role, parts));
    }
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
            let history = load_chat_history(&pool, id, id, None, None, None, 0, false)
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
    let first = load_chat_history(&pool, &session(1), &bot, None, None, None, 0, false)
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
        private_session: None,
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
    let second = load_chat_history(&pool, &session(2), &bot, None, recall.as_deref(), None, 0, false)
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
