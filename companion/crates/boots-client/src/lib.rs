pub mod auth;
pub mod vault;
use anyhow::Context;
use async_stream::stream;
use boots_stream::parse_ndjson_line;
pub use boots_stream::{Dialogue, Question, RoutineTrigger};
use futures::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::pin::Pin;

#[derive(Debug, Clone)]
pub enum StreamItem {
    MessageBreak,
    DialogueUpdated(Dialogue),
    Question(Question),
    TextDelta(String),
    ToolStarted {
        dialogue: Option<Dialogue>,
        connector: String,
        tool: String,
        summary: String,
    },
    ToolCompleted {
        dialogue: Option<Dialogue>,
        connector: String,
        tool: String,
        summary: String,
        ok: bool,
    },
    TurnCompleted { continuation_token: String },
}

pub type MessageStream = Pin<Box<dyn Stream<Item = anyhow::Result<StreamItem>> + Send>>;

#[derive(Clone, Debug)]
pub struct BootsClient {
    base_url: String,
    token: Option<String>,
    http: Client,
}

fn default_owned() -> bool {
    true
}
#[derive(Debug, Clone, Deserialize)]
pub struct Bot {
    #[serde(default = "default_owned")]
    pub owned: bool,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub is_global: bool,
    pub id: String,
    pub name: String,
    pub instructions: String,
    #[serde(default)]
    pub last_reply_preview: Option<String>,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub chat_model: Option<String>,
    #[serde(default)]
    pub sub_agent_model: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub avatar_shape: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CreateBotRequest {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_agent_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_shape: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct UpdateBotRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_agent_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_shape: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub bot_id: String,
    #[serde(default)]
    pub title: Option<String>,
    pub message_count: i64,
    pub continuation_token: String,
    #[serde(default)]
    pub last_message_at: Option<i64>,
    pub created_at: i64,
}

pub use boots_stream::providers::MessageImage;

#[derive(Debug, Clone, Deserialize)]
pub struct MessageRecord {
    #[serde(default)]
    pub tool_results: Vec<boots_stream::ToolResult>,
    pub bot_exchange: Option<boots_stream::BotExchange>,
    pub routine: Option<RoutineTrigger>,
    pub author: Option<String>,
    pub author_id: Option<String>,
    pub question: Option<Question>,
    pub seq: i64,
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub reactions: Vec<String>,
    #[serde(default)]
    pub images: Vec<MessageImage>,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
struct ToggleReactionBody<'a> {
    emoji: &'a str,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToggleReactionResponse {
    #[serde(default)]
    pub added: bool,
    pub seq: i64,
    pub reactions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionMessagesResponse {
    pub session_id: String,
    pub continuation_token: String,
    /// Older messages exist. Servers before 0.2 always send the whole chat.
    #[serde(default)]
    pub has_more: bool,
    pub messages: Vec<MessageRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PairingRequestResponse {
    pub request_id: String,
    pub code: String,
    pub expires_at: String,
}

#[derive(Debug, Serialize)]
struct PairingCompleteBody<'a> {
    code: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct PairingCompleteResponse {
    pub device_token: String,
    pub principal_id: String,
}

#[derive(Debug, Serialize)]
struct CreateSessionBody<'a> {
    bot_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSessionResponse {
    pub session_id: String,
    pub continuation_token: String,
}

#[derive(Debug, Serialize)]
struct PostMessageBody<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    reaction_to: Option<(i64, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    route: Option<providers::ChatRoute>,
    computer_images: bool,
    timezone: Option<String>,
    continuation_token: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    images: Vec<MessageImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlobalModelSettings {
    #[serde(default)]
    pub chat_model: Option<String>,
    #[serde(default)]
    pub sub_agent_model: Option<String>,
    #[serde(default)]
    pub roles: HashMap<String, String>,
    #[serde(default)]
    pub use_one_model_for_all: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelSettingsView {
    pub global: GlobalModelSettings,
    pub file_defaults: HashMap<String, String>,
    pub effective_global: HashMap<String, String>,
    pub config_path: String,
    pub openrouter_catalog: String,
}

#[derive(Debug, Serialize)]
pub struct PatchModelSettingsBody {
    pub global: GlobalModelSettings,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectorCatalogEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub accent_hex: String,
    pub auth_methods: Vec<String>,
    pub supports_write: bool,
    pub allow_multiple: bool,
    #[serde(default = "default_true")]
    pub requires_token: bool,
    pub token_label: String,
    pub token_placeholder: String,
    #[serde(default)]
    pub requires_base_url: bool,
    #[serde(default)]
    pub optional_base_url: bool,
    #[serde(default)]
    pub base_url_label: Option<String>,
    #[serde(default)]
    pub base_url_placeholder: Option<String>,
    #[serde(default)]
    pub default_base_url: Option<String>,
    #[serde(default)]
    pub requires_username: bool,
    #[serde(default)]
    pub username_label: Option<String>,
    #[serde(default)]
    pub username_placeholder: Option<String>,
    #[serde(default)]
    pub requires_secondary_secret: bool,
    #[serde(default)]
    pub secondary_secret_label: Option<String>,
    #[serde(default)]
    pub secondary_secret_placeholder: Option<String>,
    pub setup_hint: String,
    #[serde(default)]
    pub default_scopes: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub write_capabilities: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub docs_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpPresetEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub accent_hex: String,
    pub url: String,
    #[serde(default)]
    pub url_template: bool,
    pub auth_mode: String,
    #[serde(default)]
    pub auth_header: Option<String>,
    pub token_label: String,
    pub token_placeholder: String,
    pub setup_hint: String,
    #[serde(default)]
    pub docs_url: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleOAuthStatus {
    pub configured: bool,
    pub source: String,
    #[serde(default)]
    pub client_id_preview: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectorCatalogResponse {
    pub providers: Vec<ConnectorCatalogEntry>,
    #[serde(default)]
    pub mcp_presets: Vec<McpPresetEntry>,
    pub oauth_redirect_uri: String,
    #[serde(default)]
    pub google_oauth: Option<GoogleOAuthStatus>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectorView {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub category: String,
    pub status: String,
    #[serde(default)]
    pub account_label: Option<String>,
    pub auth_kind: String,
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub enabled_for_bot: bool,
    pub allow_write: bool,
    pub supports_write: bool,
    #[serde(default)]
    pub tools_count: usize,
    #[serde(default)]
    pub mcp_url: Option<String>,
    #[serde(default)]
    pub mcp_preset_id: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_checked_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CreateConnectorRequest {
    pub provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_auth_header: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_preset_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bearer_token: Option<String>,
    pub allow_write: bool,
}

/// Chatting with bots on Discord.
#[derive(Debug, Clone, Deserialize)]
pub struct Discord {
    pub enabled: bool,
    pub online: bool,
    pub problem: Option<String>,
    pub user_name: Option<String>,
    pub bot_id: Option<String>,
    pub routines: bool,
    pub server_url: Option<String>,
    pub account_url: Option<String>,
}

/// Only what should change.
#[derive(Debug, Clone, Serialize, Default)]
pub struct SaveDiscord {
    pub enabled: Option<bool>,
    pub bot_id: Option<String>,
    pub routines: Option<bool>,
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct UpdateConnectorRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_write: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bearer_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_auth_header: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct StartOAuthRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect_uri: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_preset_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub allow_write: bool,
}

#[derive(Debug, Serialize)]
struct SaveGoogleOAuthBody<'a> {
    client_id: &'a str,
    client_secret: &'a str,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartOAuthResponse {
    pub authorization_url: String,
    pub state: String,
    pub redirect_uri: String,
    /// The user has to copy the final browser address back into the app.
    #[serde(default)]
    pub manual_callback: bool,
}

#[derive(Debug, Serialize)]
struct SetBotConnectorBody {
    enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MemoryView {
    pub id: String,
    #[serde(default)]
    pub bot_id: Option<String>,
    pub content: String,
    pub category: String,
    #[serde(default)]
    pub has_embedding: bool,
    #[serde(default)]
    pub from_chat: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateMemoryRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<String>,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

async fn ensure_ok(resp: reqwest::Response) -> anyhow::Result<reqwest::Response> {
    if resp.status().is_success() {
        return Ok(resp);
    }
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(msg) = val.get("error").and_then(|v| v.as_str()) {
            anyhow::bail!("{msg}");
        }
    }
    if body.trim().is_empty() {
        anyhow::bail!("HTTP {status}");
    }
    anyhow::bail!("HTTP {status}: {}", body.trim())
}

impl BootsClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            token: None,
            http: Client::new(),
        }
    }

    /// Reuses the open connections of `http`. Making a client reads the system
    /// certificates and every first request needs a new TLS handshake.
    pub fn with_http(base_url: impl Into<String>, http: Client) -> Self {
        Self { base_url: base_url.into().trim_end_matches('/').to_string(), token: None, http }
    }

    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn bearer(&self) -> anyhow::Result<&str> {
        self.token.as_deref().context("not paired")
    }

    pub async fn health(&self) -> anyhow::Result<()> {
        let url = format!("{}/health", self.base_url);
        let resp = self.http.get(&url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("health check failed: {}", resp.status());
        }
        Ok(())
    }

    pub async fn pairing_complete(&self, code: &str) -> anyhow::Result<PairingCompleteResponse> {
        let url = format!("{}/v1/pairing/complete", self.base_url);
        let resp = self
            .http
            .post(&url)
            .json(&PairingCompleteBody { code })
            .send()
            .await?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            anyhow::bail!("This code is invalid, expired or already used. Request a new code.");
        }
        resp.error_for_status_ref()?;
        resp.json().await.context("decode pairing complete")
    }

    pub async fn list_bots(&self) -> anyhow::Result<Vec<Bot>> {
        let url = format!("{}/v1/bots", self.base_url);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode bots")
    }

    pub async fn get_bot(&self, bot_id: &str) -> anyhow::Result<Bot> {
        self.http
            .get(format!("{}/v1/bots/{bot_id}", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("decode bot")
    }

    pub async fn create_bot(&self, body: &CreateBotRequest) -> anyhow::Result<Bot> {
        let url = format!("{}/v1/bots", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(body)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode created bot")
    }

    pub async fn update_bot(&self, bot_id: &str, body: &UpdateBotRequest) -> anyhow::Result<Bot> {
        let url = format!("{}/v1/bots/{bot_id}", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(self.bearer()?)
            .json(body)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode updated bot")
    }

    pub async fn archive_bot(&self, bot_id: &str) -> anyhow::Result<()> {
        self.remove_bot(bot_id, "").await
    }

    pub async fn delete_bot(&self, bot_id: &str) -> anyhow::Result<()> {
        self.remove_bot(bot_id, "/permanent").await
    }

    async fn remove_bot(&self, bot_id: &str, suffix: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/bots/{bot_id}{suffix}", self.base_url);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        Ok(())
    }

    pub async fn list_sessions(&self, bot_id: Option<&str>) -> anyhow::Result<Vec<SessionSummary>> {
        let url = match bot_id {
            Some(id) => format!("{}/v1/sessions?bot_id={id}", self.base_url),
            None => format!("{}/v1/sessions", self.base_url),
        };
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode sessions")
    }

    /// Asks the server to end the running reply. The text written so far is kept.
    pub async fn stop_reply(&self, session_id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/sessions/{session_id}/stop", self.base_url);
        self.http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    /// Returns the newest `limit` messages.
    pub async fn list_messages(
        &self,
        session_id: &str,
        limit: usize,
    ) -> anyhow::Result<SessionMessagesResponse> {
        let url = format!(
            "{}/v1/sessions/{session_id}/messages?limit={limit}",
            self.base_url
        );
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode session messages")
    }

    pub async fn delete_session(&self, session_id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/sessions/{session_id}", self.base_url);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        Ok(())
    }

    pub async fn toggle_reaction(
        &self,
        session_id: &str,
        seq: i64,
        emoji: &str,
    ) -> anyhow::Result<ToggleReactionResponse> {
        let url = format!("{}/v1/sessions/{session_id}/messages/{seq}/react", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(&ToggleReactionBody { emoji })
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode reaction response")
    }

    pub async fn create_session(&self, bot_id: &str) -> anyhow::Result<CreateSessionResponse> {
        let url = format!("{}/v1/sessions", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(&CreateSessionBody {
                bot_id,
                message: None,
            })
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode create session")
    }

    pub async fn post_message_stream(
        &self,
        session_id: &str,
        continuation_token: &str,
        message: &str,
        images: Vec<MessageImage>,
    ) -> anyhow::Result<MessageStream> {
        self.post_routed_message(session_id, continuation_token, message, images, None)
            .await
    }

    pub async fn post_routed_message(
        &self,
        session_id: &str,
        continuation_token: &str,
        message: &str,
        images: Vec<MessageImage>,
        route: Option<providers::ChatRoute>,
    ) -> anyhow::Result<MessageStream> {
        self.post_routed_turn(session_id, continuation_token, message, images, route, None).await
    }

    pub async fn post_routed_turn(
        &self,
        session_id: &str,
        continuation_token: &str,
        message: &str,
        images: Vec<MessageImage>,
        route: Option<providers::ChatRoute>,
        reaction_to: Option<(i64, String)>,
    ) -> anyhow::Result<MessageStream> {
        let server = matches!(route, None | Some(providers::ChatRoute::Server { .. }));
        let path = if route.is_some() {
            "routed"
        } else {
            "messages"
        };
        let url = format!("{}/v1/sessions/{session_id}/{path}", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(&PostMessageBody {
                reaction_to,
                route,
                computer_images: false,
                timezone: iana_time_zone::get_timezone().ok(),
                continuation_token,
                message,
                images,
            })
            .send()
            .await?;
        if server && resp.status() == reqwest::StatusCode::SERVICE_UNAVAILABLE {
            anyhow::bail!("Server chat is unavailable. Add or select a provider in Settings → Models.");
        }
        resp.error_for_status_ref()?;
        let byte_stream = resp.bytes_stream();
        Ok(Box::pin(stream! {
            let mut buffer = Vec::new();
            futures::pin_mut!(byte_stream);
            while let Some(chunk) = byte_stream.next().await {
                let chunk = match chunk {
                    Ok(c) => c,
                    Err(e) => {
                        yield Err(anyhow::Error::from(e));
                        break;
                    }
                };
                // Decode complete lines so a split UTF-8 character survives chunk boundaries.
                buffer.extend_from_slice(&chunk);
                while let Some(pos) = buffer.iter().position(|&b| b == b'\n') {
                    let bytes: Vec<_> = buffer.drain(..=pos).collect();
                    let line = String::from_utf8_lossy(&bytes);
                    if let Some(event) = parse_ndjson_line(&line) {
                        if let Some(item) = stream_item(event) {
                            yield item;
                        }
                    }
                }
            }
        }))
    }

    pub async fn get_custom_instructions(&self) -> anyhow::Result<String> {
        self.http
            .get(format!("{}/v1/settings/instructions", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("decode custom instructions")
    }

    pub async fn save_custom_instructions(&self, text: &str) -> anyhow::Result<()> {
        self.http
            .put(format!("{}/v1/settings/instructions", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(text)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn get_model_settings(&self) -> anyhow::Result<ModelSettingsView> {
        let url = format!("{}/v1/settings/models", self.base_url);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode model settings")
    }

    pub async fn patch_model_settings(
        &self,
        global: GlobalModelSettings,
    ) -> anyhow::Result<ModelSettingsView> {
        let url = format!("{}/v1/settings/models", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(self.bearer()?)
            .json(&PatchModelSettingsBody { global })
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode model settings")
    }

    pub async fn list_connector_catalog(&self) -> anyhow::Result<ConnectorCatalogResponse> {
        let url = format!("{}/v1/connectors/catalog", self.base_url);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode connector catalog")
    }

    pub async fn list_connectors(
        &self,
        bot_id: Option<&str>,
    ) -> anyhow::Result<Vec<ConnectorView>> {
        let url = match bot_id {
            Some(id) => format!("{}/v1/connectors?bot_id={id}", self.base_url),
            None => format!("{}/v1/connectors", self.base_url),
        };
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode connectors")
    }

    pub async fn create_connector(
        &self,
        req: &CreateConnectorRequest,
    ) -> anyhow::Result<ConnectorView> {
        let url = format!("{}/v1/connectors", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(req)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode created connector")
    }

    pub async fn update_connector(
        &self,
        connector_id: &str,
        req: &UpdateConnectorRequest,
    ) -> anyhow::Result<ConnectorView> {
        let url = format!("{}/v1/connectors/{connector_id}", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(self.bearer()?)
            .json(req)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode updated connector")
    }

    pub async fn delete_connector(&self, connector_id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/connectors/{connector_id}", self.base_url);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let _ = ensure_ok(resp).await?;
        Ok(())
    }

    pub async fn test_connector(&self, connector_id: &str) -> anyhow::Result<ConnectorView> {
        let url = format!("{}/v1/connectors/{connector_id}/test", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode tested connector")
    }

    /// `None` until the Discord connector is connected.
    pub async fn discord(&self) -> anyhow::Result<Option<Discord>> {
        let request = self.http.get(format!("{}/v1/discord", self.base_url));
        let resp = ensure_ok(request.bearer_auth(self.bearer()?).send().await?).await?;
        resp.json().await.context("decode discord settings")
    }

    pub async fn save_discord(&self, change: &SaveDiscord) -> anyhow::Result<Discord> {
        let change = SaveDiscord {
            timezone: iana_time_zone::get_timezone().ok(),
            ..change.clone()
        };
        let request = self.http.put(format!("{}/v1/discord", self.base_url));
        let resp = request.bearer_auth(self.bearer()?).json(&change).send().await?;
        ensure_ok(resp).await?.json().await.context("decode discord settings")
    }

    pub async fn set_bot_connector_enabled(
        &self,
        bot_id: &str,
        connector_id: &str,
        enabled: bool,
    ) -> anyhow::Result<()> {
        let url = format!(
            "{}/v1/bots/{bot_id}/connectors/{connector_id}",
            self.base_url
        );
        let resp = self
            .http
            .put(&url)
            .bearer_auth(self.bearer()?)
            .json(&SetBotConnectorBody { enabled })
            .send()
            .await?;
        let _ = ensure_ok(resp).await?;
        Ok(())
    }

    pub async fn start_connector_oauth(
        &self,
        provider: &str,
        req: &StartOAuthRequest,
    ) -> anyhow::Result<StartOAuthResponse> {
        let url = format!("{}/v1/connectors/{provider}/oauth/start", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(req)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode oauth start response")
    }

    /// Finishes a sign-in with the address the browser ended on.
    pub async fn complete_connector_oauth(&self, url: &str) -> anyhow::Result<ConnectorView> {
        let resp = self
            .http
            .post(format!("{}/v1/connectors/oauth/complete", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&serde_json::json!({ "url": url }))
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode connector")
    }

    pub async fn save_google_oauth(
        &self,
        client_id: &str,
        client_secret: &str,
    ) -> anyhow::Result<GoogleOAuthStatus> {
        let url = format!("{}/v1/connectors/google-oauth", self.base_url);
        let resp = self
            .http
            .put(&url)
            .bearer_auth(self.bearer()?)
            .json(&SaveGoogleOAuthBody {
                client_id,
                client_secret,
            })
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode google oauth status")
    }

    pub async fn delete_google_oauth(&self) -> anyhow::Result<GoogleOAuthStatus> {
        let url = format!("{}/v1/connectors/google-oauth", self.base_url);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode google oauth status")
    }

    pub async fn list_memories(&self, bot_id: Option<&str>) -> anyhow::Result<Vec<MemoryView>> {
        let url = match bot_id {
            Some(id) => format!("{}/v1/memories?bot_id={id}", self.base_url),
            None => format!("{}/v1/memories", self.base_url),
        };
        let resp = self
            .http
            .get(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode memories")
    }

    pub async fn create_memory(&self, req: &CreateMemoryRequest) -> anyhow::Result<MemoryView> {
        let url = format!("{}/v1/memories", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(req)
            .send()
            .await?;
        let resp = ensure_ok(resp).await?;
        resp.json().await.context("decode created memory")
    }

    pub async fn edit_memory(&self, id: &str, original: &str, content: &str) -> anyhow::Result<()> {
        let response = self.http.patch(format!("{}/v1/memories/{id}", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&serde_json::json!({"original": original, "content": content}))
            .send().await?;
        ensure_ok(response).await?;
        Ok(())
    }

    pub async fn delete_memory(&self, memory_id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/memories/{memory_id}", self.base_url);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(self.bearer()?)
            .send()
            .await?;
        let _ = ensure_ok(resp).await?;
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Routine {
    pub id: String,
    pub bot_id: String,
    pub session_id: Option<String>,
    pub run_id: Option<i64>,
    pub started_at: Option<i64>,
    pub delivery_seq: Option<i64>,
    pub spec: RoutineSpec,
    pub next: Option<String>,
    pub paused: bool,
    pub queued: bool,
    pub status: Option<String>,
    pub unread: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RoutineSpec {
    pub title: String,
    pub prompt: String,
    pub reminder: bool,
    pub write_tools: Vec<String>,
    pub schedule: RoutineSchedule,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RoutineSchedule {
    pub timezone: String,
    pub repeat: String,
    pub start: String,
    pub until: Option<String>,
    pub times: Vec<String>,
    pub weekdays: Vec<u32>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RoutineRun {
    pub id: i64,
    pub started_at: i64,
    pub status: String,
    pub result: String,
}

impl BootsClient {
    pub async fn routines(&self) -> anyhow::Result<Vec<Routine>> {
        self.http
            .get(format!("{}/v1/routines", self.base_url))
            .bearer_auth(self.bearer()?)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("decode routines")
    }

    pub async fn routine_runs(&self, id: &str) -> anyhow::Result<Vec<RoutineRun>> {
        self.http
            .get(format!("{}/v1/routines/{id}/runs", self.base_url))
            .bearer_auth(self.bearer()?)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("decode routine history")
    }

    pub async fn control_routine(&self, id: &str, action: &str) -> anyhow::Result<()> {
        self.http
            .post(format!("{}/v1/routines/{id}/{action}", self.base_url))
            .bearer_auth(self.bearer()?)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct RegistrationSettings {
    pub public: bool,
    pub password_required: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub admin: bool,
    pub me: bool,
    pub shares: Vec<String>,
    /// Only returned on the current admin's row by servers with registration controls.
    pub registration: Option<RegistrationSettings>,
    pub server_update: Option<String>,
}
impl Member {
    pub fn label(&self) -> String {
        format!("{} {}", self.avatar, self.name)
    }
}
impl Bot {
    pub fn label(&self) -> String {
        if self.is_global {
            format!("{} · Server", self.name)
        } else if self.shared {
            format!("{} · Shared", self.name)
        } else {
            self.name.clone()
        }
    }
}
impl BootsClient {
    pub async fn register(&self, password: &str) -> anyhow::Result<PairingRequestResponse> {
        let response = self
            .http
            .post(format!("{}/v1/pairing/request", self.base_url))
            .json(&serde_json::json!({"password":password}))
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::FORBIDDEN && response.content_length() == Some(0)
        {
            anyhow::bail!("Ask an admin for an invitation or check the server password.");
        }
        Ok(ensure_ok(response).await?.json().await?)
    }
    pub async fn set_registration(&self, public: bool) -> anyhow::Result<()> {
        let response = self
            .http
            .put(format!("{}/v1/settings/registration", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&serde_json::json!({ "public": public }))
            .send()
            .await?;
        ensure_ok(response).await?;
        Ok(())
    }
    pub async fn members(&self) -> anyhow::Result<Vec<Member>> {
        Ok(self
            .http
            .get(format!("{}/v1/members", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
    pub async fn update_members(
        &self,
        bot: Option<&str>,
        body: serde_json::Value,
    ) -> anyhow::Result<()> {
        let route = bot
            .map(|b| format!("bots/{b}/access"))
            .unwrap_or_else(|| "members".into());
        self.http
            .put(format!("{}/v1/{route}", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&body)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }
    /// The server address as seen from a phone, or `None` when only this computer can reach it.
    pub async fn phone_address(&self) -> Option<String> {
        let mut url = reqwest::Url::parse(&self.base_url).ok()?;
        let host = url.host_str()?.trim_matches(['[', ']']);
        let loopback = host == "localhost"
            || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
        if !loopback {
            return Some(self.base_url.clone());
        }
        // Connecting a UDP socket only picks the outgoing interface. Nothing is sent.
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        url.set_ip_host(socket.local_addr().ok()?.ip()).ok()?;
        let address = url.as_str().trim_end_matches('/').to_owned();
        self.http
            .get(format!("{address}/health"))
            .timeout(std::time::Duration::from_secs(2))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        Some(address)
    }

    pub async fn invite(&self, device: bool) -> anyhow::Result<String> {
        #[derive(Deserialize)]
        struct Invite {
            code: String,
        }
        Ok(self
            .http
            .post(format!("{}/v1/invitations", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&serde_json::json!({"device":device}))
            .send()
            .await?
            .error_for_status()?
            .json::<Invite>()
            .await?
            .code)
    }
}

mod desktop;
pub mod providers;
pub mod runners;
mod live;

fn stream_item(event: boots_stream::StreamEvent) -> Option<anyhow::Result<StreamItem>> {
    Some(Ok(match event.event_type.as_str() {
        "dialogue.updated" => StreamItem::DialogueUpdated(event.dialogue?),
        "question" => StreamItem::Question(event.question?),
        "message.break" => StreamItem::MessageBreak,
        "text.delta" => StreamItem::TextDelta(event.text?),
        "tool.started" => StreamItem::ToolStarted {
            dialogue: event.dialogue,
            connector: event.connector.unwrap_or_default(),
            tool: event.tool.unwrap_or_default(),
            summary: event.summary.unwrap_or_default(),
        },
        "tool.completed" => StreamItem::ToolCompleted {
            dialogue: event.dialogue,
            connector: event.connector.unwrap_or_default(),
            tool: event.tool.unwrap_or_default(),
            summary: event.summary.unwrap_or_default(),
            ok: event.ok.unwrap_or(true),
        },
        "turn.completed" => StreamItem::TurnCompleted {
            continuation_token: event.continuation_token?,
        },
        "error" => return Some(Err(anyhow::anyhow!(
            event.message.unwrap_or_else(|| "stream error".into())
        ))),
        _ => return None,
    }))
}
pub use live::LiveEvent;
