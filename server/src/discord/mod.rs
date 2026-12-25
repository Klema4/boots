//! Chatting with bots on Discord. Each user brings their own Discord application: its Bot Token
//! is the `discord` connector, and only the account that owns the application is listened to.

pub mod api;
mod chat;
mod gateway;

use crate::{
    auth::AuthPrincipal,
    connectors::{
        ConnectorSecrets, decrypt_json,
        tools::{ActiveToolSet, fn_def},
    },
    ids::parse_entity_id,
    state::AppState,
};
use anyhow::{Context, Result, bail, ensure};
use api::Api;
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tokio::task::AbortHandle;
use uuid::Uuid;

pub const TOOL: &str = "send_to_discord";

/// View Channels, Send Messages, Embed Links, Attach Files, Read Message History and Send
/// Messages in Threads.
const PERMISSIONS: u64 = 1 << 10 | 1 << 11 | 1 << 14 | 1 << 15 | 1 << 16 | 1 << 38;
/// Reading all messages is allowed for the application (for large and for small ones).
const CONTENT_FLAGS: u64 = 1 << 18 | 1 << 19;
const CONTENT_LIMITED: u64 = 1 << 19;
const SEND_COMMAND: &str = "Send to a bot";

/// Connections that are running now.
#[derive(Default)]
pub struct Hub {
    wake: tokio::sync::Notify,
    running: Mutex<HashMap<Uuid, Running>>,
    /// Messages from one channel are answered in order.
    queues: Mutex<HashMap<(Uuid, String), Weak<tokio::sync::Mutex<()>>>>,
    /// Messages waiting until the user chooses a bot for them.
    picked: Mutex<Vec<(String, chat::Quoted)>>,
}

struct Running {
    /// Changes when the connection has to be opened again.
    version: String,
    status: Arc<Status>,
    task: AbortHandle,
}

#[derive(Default)]
pub(super) struct Status(Mutex<StatusValue>);

#[derive(Clone, Default)]
struct StatusValue {
    online: bool,
    error: Option<&'static str>,
    note: Option<&'static str>,
}

impl Status {
    fn set(&self, online: bool, error: Option<&'static str>) {
        let mut value = self.0.lock().unwrap_or_else(|e| e.into_inner());
        value.online = online;
        value.error = error;
    }

    fn note(&self, note: &'static str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).note = Some(note);
    }

    fn get(&self) -> StatusValue {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Hub {
    /// Call after any change of the connector or its settings.
    pub fn changed(&self) {
        self.wake.notify_one();
    }

    fn queue(&self, connector: Uuid, channel: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut queues = self.queues.lock().unwrap_or_else(|e| e.into_inner());
        queues.retain(|_, queue| queue.strong_count() > 0);
        let key = (connector, channel.to_owned());
        if let Some(queue) = queues.get(&key).and_then(Weak::upgrade) {
            return queue;
        }
        let queue = Arc::default();
        queues.insert(key, Arc::downgrade(&queue));
        queue
    }

    fn status(&self, connector: Uuid) -> Option<StatusValue> {
        let running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        running.get(&connector).map(|r| r.status.get())
    }
}

/// Everything a running connection needs.
pub(super) struct Link {
    state: AppState,
    api: Api,
    status: Arc<Status>,
    connector: Uuid,
    owner: Uuid,
    application: String,
    user: String,
    /// The id of the bot itself. Old applications have another one than their bot.
    me: std::sync::OnceLock<String>,
    /// Channels where a stranger was already told that the bots are private.
    refused: Mutex<HashSet<String>>,
}

impl Link {
    fn me(&self) -> &str {
        self.me.get().unwrap_or(&self.application)
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    connector_id: Uuid,
    owner: Uuid,
    credentials_enc: String,
    application_id: String,
    user_id: String,
    user_name: String,
    dm_channel: Option<String>,
    bot_id: Option<Uuid>,
    enabled: bool,
    routines: bool,
    /// The whole connector is on.
    active: bool,
    listening: bool,
}

const SELECT: &str = "SELECT l.*, c.owner_principal_id AS owner, c.credentials_enc, c.enabled AS active,
    EXISTS(SELECT 1 FROM discord_channels WHERE connector_id=c.id AND listening) AS listening
    FROM discord_links l JOIN connectors c ON c.id=l.connector_id";

impl Row {
    async fn active(pool: &SqlitePool, owner: Uuid) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(&format!(
            "{SELECT} WHERE c.owner_principal_id=? AND l.enabled AND c.enabled"
        ))
        .bind(owner)
        .fetch_optional(pool)
        .await
    }

    fn api(&self, state: &AppState) -> Result<Api> {
        api_for(state, &self.credentials_enc)
    }

    /// The user's private messages with the application.
    async fn dm(&self, state: &AppState, api: &Api) -> Result<String> {
        if let Some(channel) = &self.dm_channel {
            return Ok(channel.clone());
        }
        let opened = api
            .post("/users/@me/channels", json!({"recipient_id": self.user_id}))
            .await?;
        let channel = opened["id"].as_str().context("no channel")?.to_owned();
        sqlx::query("UPDATE discord_links SET dm_channel=? WHERE connector_id=?")
            .bind(&channel)
            .bind(self.connector_id)
            .execute(&state.pool)
            .await?;
        Ok(channel)
    }
}

fn api_for(state: &AppState, credentials: &str) -> Result<Api> {
    let secrets: ConnectorSecrets = decrypt_json(&state.config, credentials)?;
    let token = secrets.access_token.context("missing Bot Token")?;
    Ok(Api::new(&token))
}

/// Keeps one connection open for every enabled link.
pub fn start(state: AppState) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = reconcile(&state).await {
                tracing::warn!(%error, "discord links could not be read");
            }
            let _ = tokio::time::timeout(Duration::from_secs(300), state.discord.wake.notified()).await;
        }
    });
}

async fn reconcile(state: &AppState) -> Result<()> {
    let rows: Vec<Row> = sqlx::query_as(&format!("{SELECT} WHERE l.enabled AND c.enabled"))
        .fetch_all(&state.pool)
        .await?;
    let mut running = state.discord.running.lock().unwrap_or_else(|e| e.into_inner());
    running.retain(|id, link| {
        let keep = rows.iter().any(|row| row.connector_id == *id && link.version == version(row));
        if !keep {
            link.task.abort();
        }
        keep
    });
    for row in rows {
        if running.contains_key(&row.connector_id) {
            continue;
        }
        let version = version(&row);
        let status = Arc::<Status>::default();
        let link = Link {
            api: match row.api(state) {
                Ok(api) => api,
                Err(error) => {
                    tracing::warn!(%error, "discord token could not be read");
                    continue;
                }
            },
            state: state.clone(),
            status: status.clone(),
            connector: row.connector_id,
            owner: row.owner,
            application: row.application_id,
            user: row.user_id,
            me: Default::default(),
            refused: Mutex::default(),
        };
        let task = tokio::spawn(gateway::run(Arc::new(link), row.listening)).abort_handle();
        running.insert(row.connector_id, Running { version, status, task });
    }
    Ok(())
}

fn version(row: &Row) -> String {
    format!("{}{}{}", row.credentials_enc, row.application_id, row.listening)
}

/// Settings of the application on Discord: who owns it, where it can be installed and its commands.
struct Setup {
    application: String,
    user: String,
    user_name: String,
}

async fn set_up(api: &Api) -> Result<Setup> {
    let app = api.get("/applications/@me").await?;
    let application = app["id"].as_str().context("no application")?.to_owned();
    ensure!(
        app["interactions_endpoint_url"].as_str().unwrap_or_default().is_empty(),
        "This Discord app sends its commands to another address. Clear Interactions Endpoint URL on its General Information page, or create a new app for Boots."
    );
    // An app that belongs to a team has an owner that nobody can sign in as.
    let user = app["team"]["owner_user_id"]
        .as_str()
        .or(app["owner"]["id"].as_str())
        .context("Discord did not say who owns this app")?
        .to_owned();
    let profile = api.get(&format!("/users/{user}")).await?;
    let user_name = profile["username"].as_str().unwrap_or("Discord user").to_owned();

    let mut installs = app["integration_types_config"].clone();
    if !installs.is_object() {
        installs = json!({});
    }
    for (kind, scopes, permissions) in [
        ("0", &["applications.commands", "bot"][..], PERMISSIONS),
        ("1", &["applications.commands"][..], 0),
    ] {
        let params = &installs[kind]["oauth2_install_params"];
        let mut all: Vec<&str> = params["scopes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        all.extend(scopes);
        all.sort_unstable();
        all.dedup();
        let own: u64 = params["permissions"].as_str().and_then(|p| p.parse().ok()).unwrap_or(0);
        let params = json!({"scopes": all, "permissions": (own | permissions).to_string()});
        installs[kind] = json!({"oauth2_install_params": params});
    }
    api.patch("/applications/@me", json!({"integration_types_config": installs})).await?;

    set_commands(api, &application, true).await?;
    Ok(Setup { application, user, user_name })
}

/// Adds or removes the commands of Boots and keeps any others the application has.
async fn set_commands(api: &Api, application: &str, add: bool) -> Result<()> {
    let path = format!("/applications/{application}/commands");
    let ours = commands();
    let same = |a: &Value, b: &Value| {
        a["name"] == b["name"] && a["type"].as_u64().unwrap_or(1) == b["type"].as_u64().unwrap_or(1)
    };
    let mut all = match api.get(&path).await? {
        Value::Array(all) => all,
        _ => Vec::new(),
    };
    all.retain(|command| !ours.iter().any(|own| same(own, command)));
    if add {
        all.extend(ours);
    }
    api.put(&path, Value::Array(all)).await?;
    Ok(())
}

fn commands() -> Vec<Value> {
    let bot = |required: bool| {
        json!({"type": 3, "name": "bot", "description": "Which bot", "autocomplete": true, "required": required})
    };
    let command = |name: &str, description: &str, options: Value| {
        // Usable in servers, in private messages with the app and in other conversations.
        json!({"type": 1, "name": name, "description": description, "options": options,
            "integration_types": [0, 1], "contexts": [0, 1, 2]})
    };
    let mut listen = command(
        "listen",
        "Answer every message you write in this channel",
        json!([{"type": 5, "name": "on", "description": "Turn it on or off", "required": true}]),
    );
    listen["integration_types"] = json!([0]);
    listen["contexts"] = json!([0]);
    vec![
        command("ask", "Write to one of your bots", json!([
            {"type": 3, "name": "message", "description": "Your message", "required": true},
            bot(false),
            {"type": 11, "name": "image", "description": "An image for the bot"},
            {"type": 5, "name": "private", "description": "Show the reply only to you"},
        ])),
        command("bot", "Choose the bot that answers here", json!([bot(true)])),
        command("new", "Start a new chat here", json!([])),
        command("stop", "Stop the reply that is being written", json!([])),
        listen,
        json!({"type": 3, "name": SEND_COMMAND, "integration_types": [0, 1], "contexts": [0, 1, 2]}),
    ]
}

// ---------------------------------------------------------------------------
// Messages from bots
// ---------------------------------------------------------------------------

pub async fn attach(pool: &SqlitePool, tools: &mut ActiveToolSet) -> sqlx::Result<()> {
    let Some(owner) = tools.chat.as_ref().and_then(|c| Uuid::from_slice(&c.owner).ok()) else {
        return Ok(());
    };
    if Row::active(pool, owner).await?.is_none() {
        return Ok(());
    }
    tools.definitions.push(fn_def(
        TOOL,
        "Send the user a private message on Discord. Only they receive it. Use it when they ask to get something on Discord. Write the complete message in their language.",
        json!({"type":"object","additionalProperties":false,"required":["message"],
            "properties":{"message":{"type":"string","minLength":1,"maxLength":6000}}}),
    ));
    Ok(())
}

pub async fn invoke(state: &AppState, tools: &ActiveToolSet, args: &Value) -> Result<()> {
    let scope = tools.chat.as_ref().context("Discord is unavailable in this chat")?;
    ensure!(
        tools.definitions.iter().any(|d| d.function.name == TOOL),
        "Discord is not connected"
    );
    let message = args["message"].as_str().unwrap_or_default().trim();
    ensure!(!message.is_empty(), "Message is empty");
    let row = Row::active(&state.pool, Uuid::from_slice(&scope.owner)?)
        .await?
        .context("Discord is not connected")?;
    let text = signed(&state.pool, row.owner, Uuid::from_slice(&scope.bot)?, None, message).await?;
    post_private(state, &row, scope.private_session, &text).await
}

/// Adds the name of the bot when the user has more of them.
async fn signed(
    pool: &SqlitePool,
    owner: Uuid,
    bot: Uuid,
    title: Option<&str>,
    text: &str,
) -> Result<String> {
    let bots = chat::bots(pool, owner).await?;
    let name = bots.iter().find(|b| b.0 == bot).filter(|_| bots.len() > 1).map(|b| b.1.as_str());
    let head: Vec<&str> = name.into_iter().chain(title).collect();
    Ok(if head.is_empty() {
        text.to_owned()
    } else {
        format!("-# {}\n{text}", head.join(" · ").replace('\n', " "))
    })
}

async fn post_private(state: &AppState, row: &Row, session: Option<Uuid>, text: &str) -> Result<()> {
    let api = row.api(state)?;
    let channel = row.dm(state, &api).await;
    let sent = match channel {
        Ok(channel) => api.send(&channel, text, None, json!([])).await,
        Err(error) => Err(error),
    };
    match sent {
        Ok(ids) => remember(&state.pool, row.connector_id, session, &ids).await,
        Err(error) if api::is_refused(&error) => bail!(
            "Discord did not deliver the message. The app has to be added to the user's account, or to a server they are in, and they must accept private messages there. ({error})"
        ),
        Err(error) => Err(error),
    }
}

async fn remember(pool: &SqlitePool, connector: Uuid, session: Option<Uuid>, ids: &[String]) -> Result<()> {
    let Some(session) = session else {
        return Ok(());
    };
    for id in ids {
        sqlx::query("INSERT INTO discord_posts(connector_id,message_id,session_id) VALUES(?,?,?)")
            .bind(connector)
            .bind(id)
            .bind(session)
            .execute(pool)
            .await?;
    }
    sqlx::query("DELETE FROM discord_posts WHERE id <= (SELECT max(id) FROM discord_posts) - 20000")
        .execute(pool)
        .await?;
    Ok(())
}

/// Sends the result of a routine to the Discord chat where it was made, or to private messages.
pub fn deliver(state: &AppState, owner: Uuid, bot: Uuid, session: Uuid, title: String, text: String) {
    let state = state.clone();
    tokio::spawn(async move {
        let result = async {
            let Some(row) = Row::active(&state.pool, owner).await? else {
                return Ok(());
            };
            let channel: Option<String> = sqlx::query_scalar(
                "SELECT channel_id FROM discord_chats WHERE connector_id=? AND session_id=?",
            )
            .bind(row.connector_id)
            .bind(session)
            .fetch_optional(&state.pool)
            .await?;
            if channel.is_none() && !row.routines {
                return Ok(());
            }
            let text = signed(&state.pool, owner, bot, Some(&title), &text).await?;
            if let Some(channel) = channel {
                match row.api(&state)?.send(&channel, &text, None, json!([])).await {
                    Ok(ids) => {
                        return remember(&state.pool, row.connector_id, Some(session), &ids).await;
                    }
                    // The chat was in a conversation the app itself cannot write to.
                    Err(error) if api::is_refused(&error) => {}
                    Err(error) => return Err(error),
                }
            }
            post_private(&state, &row, Some(session), &text).await
        };
        if let Err(error) = result.await {
            tracing::warn!(%error, "routine result was not sent to discord");
        }
    });
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/discord", get(show).put(save))
}

#[derive(Serialize)]
struct View {
    connector_id: Uuid,
    enabled: bool,
    online: bool,
    problem: Option<&'static str>,
    user_name: Option<String>,
    bot_id: Option<Uuid>,
    routines: bool,
    /// Adds the app to a server.
    server_url: Option<String>,
    /// Adds the app to the user's account, so its commands work everywhere.
    account_url: Option<String>,
}

#[derive(Deserialize)]
struct Save {
    enabled: Option<bool>,
    bot_id: Option<Uuid>,
    routines: Option<bool>,
    timezone: Option<String>,
}

type Failure = (StatusCode, Json<Value>);

fn failure(status: StatusCode, message: impl std::fmt::Display) -> Failure {
    (status, Json(json!({"error": message.to_string()})))
}

fn internal(error: impl std::fmt::Display) -> Failure {
    failure(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// The user's Discord connector.
#[derive(sqlx::FromRow)]
struct Connector {
    id: Uuid,
    credentials_enc: String,
}

async fn connector(state: &AppState, auth: &AuthPrincipal) -> Result<Option<Connector>, Failure> {
    let owner = parse_entity_id(&auth.principal_id).map_err(|e| failure(StatusCode::BAD_REQUEST, e))?;
    sqlx::query_as("SELECT id,credentials_enc FROM connectors WHERE owner_principal_id=? AND provider='discord'")
        .bind(owner)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal)
}

async fn row(state: &AppState, connector: Uuid) -> Result<Option<Row>, Failure> {
    sqlx::query_as(&format!("{SELECT} WHERE l.connector_id=?"))
        .bind(connector)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal)
}

/// `null` until the Discord connector is connected.
async fn show(State(state): State<AppState>, auth: AuthPrincipal) -> Result<Json<Option<View>>, Failure> {
    let Some(connector) = connector(&state, &auth).await? else {
        return Ok(Json(None));
    };
    view(&state, connector.id).await.map(|view| Json(Some(view)))
}

async fn view(state: &AppState, connector_id: Uuid) -> Result<View, Failure> {
    let Some(row) = row(state, connector_id).await? else {
        return Ok(View {
            connector_id,
            enabled: false,
            online: false,
            problem: None,
            user_name: None,
            bot_id: None,
            routines: true,
            server_url: None,
            account_url: None,
        });
    };
    let status = state.discord.status(connector_id).filter(|_| row.enabled).unwrap_or_default();
    let link = |kind: u8, rest: &str| {
        format!(
            "https://discord.com/oauth2/authorize?client_id={}&integration_type={kind}&scope={rest}",
            row.application_id
        )
    };
    let bots = chat::bots(&state.pool, row.owner).await.map_err(internal)?;
    let chosen = bots.iter().find(|bot| Some(bot.0) == row.bot_id).or(bots.first());
    Ok(View {
        connector_id,
        enabled: row.enabled,
        online: status.online,
        problem: if row.enabled && !row.active {
            Some("The Discord connector is turned off.")
        } else {
            status.error.or(status.note)
        },
        bot_id: chosen.map(|bot| bot.0),
        routines: row.routines,
        server_url: Some(link(0, &format!("bot+applications.commands&permissions={PERMISSIONS}"))),
        account_url: Some(link(1, "applications.commands")),
        user_name: Some(row.user_name),
    })
}

async fn save(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<Save>,
) -> Result<Json<View>, Failure> {
    let connector = connector(&state, &auth)
        .await?
        .ok_or_else(|| failure(StatusCode::NOT_FOUND, "Connect Discord first"))?;
    let before = row(&state, connector.id).await?;
    if let Some(bot) = body.bot_id {
        sqlx::query("SELECT 1 FROM bot_access WHERE bot=? AND viewer=?")
            .bind(bot)
            .bind(parse_entity_id(&auth.principal_id).map_err(internal)?)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal)?
            .ok_or_else(|| failure(StatusCode::NOT_FOUND, "bot not found"))?;
    }
    if body.timezone.as_ref().is_some_and(|zone| zone.parse::<chrono_tz::Tz>().is_err()) {
        return Err(failure(StatusCode::BAD_REQUEST, "unknown time zone"));
    }
    let api = api_for(&state, &connector.credentials_enc).map_err(internal)?;
    match body.enabled {
        Some(true) => {
            let setup = set_up(&api).await.map_err(|e| failure(StatusCode::BAD_GATEWAY, format!("{e:#}")))?;
            let taken = sqlx::query("SELECT 1 FROM discord_links WHERE application_id=? AND connector_id<>?")
                .bind(&setup.application)
                .bind(connector.id)
                .fetch_optional(&state.pool)
                .await
                .map_err(internal)?;
            if taken.is_some() {
                return Err(failure(
                    StatusCode::CONFLICT,
                    "Another Boots account already uses this Discord app. Create your own.",
                ));
            }
            // Another application has other private messages and channels.
            if before.as_ref().is_some_and(|row| row.application_id != setup.application) {
                sqlx::query("DELETE FROM discord_links WHERE connector_id=?")
                    .bind(connector.id)
                    .execute(&state.pool)
                    .await
                    .map_err(internal)?;
            }
            sqlx::query(
                "INSERT INTO discord_links(connector_id,application_id,user_id,user_name) VALUES(?,?,?,?)
                 ON CONFLICT(connector_id) DO UPDATE SET enabled=1,user_name=excluded.user_name,
                    dm_channel=CASE WHEN user_id=excluded.user_id THEN dm_channel END,user_id=excluded.user_id",
            )
            .bind(connector.id)
            .bind(setup.application)
            .bind(setup.user)
            .bind(setup.user_name)
            .execute(&state.pool)
            .await
            .map_err(internal)?;
        }
        Some(false) => {
            if let Some(row) = &before
                && let Err(error) = set_commands(&api, &row.application_id, false).await
            {
                tracing::warn!(%error, "discord commands were not removed");
            }
            sqlx::query("UPDATE discord_links SET enabled=0 WHERE connector_id=?")
                .bind(connector.id)
                .execute(&state.pool)
                .await
                .map_err(internal)?;
        }
        None => {}
    }
    sqlx::query(
        "UPDATE discord_links SET bot_id=COALESCE(?,bot_id),routines=COALESCE(?,routines),
            timezone=COALESCE(?,timezone) WHERE connector_id=?",
    )
    .bind(body.bot_id)
    .bind(body.routines)
    .bind(body.timezone)
    .bind(connector.id)
    .execute(&state.pool)
    .await
    .map_err(internal)?;
    state.discord.changed();
    if body.enabled == Some(true) {
        // Connecting takes a moment. Answer with the result.
        for _ in 0..50 {
            let status = state.discord.status(connector.id);
            if status.is_some_and(|s| s.online || s.error.is_some()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    view(&state, connector.id).await.map(Json)
}


#[cfg(test)]
mod tests;
