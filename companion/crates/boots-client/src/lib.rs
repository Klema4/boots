use anyhow::Context;
use async_stream::stream;
use boots_stream::parse_ndjson_line;
use futures::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::pin::Pin;

#[derive(Debug, Clone)]
pub enum StreamItem {
    TextDelta(String),
    TurnCompleted { continuation_token: String },
}

pub type MessageStream = Pin<Box<dyn Stream<Item = anyhow::Result<StreamItem>> + Send>>;

#[derive(Clone, Debug)]
pub struct BootsClient {
    base_url: String,
    token: Option<String>,
    http: Client,
}

#[derive(Debug, Deserialize)]
pub struct Bot {
    pub id: String,
    pub name: String,
    pub instructions: String,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub chat_model: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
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
    continuation_token: &'a str,
    message: &'a str,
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

impl BootsClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            token: None,
            http: Client::new(),
        }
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
    ) -> anyhow::Result<MessageStream> {
        let url = format!("{}/v1/sessions/{session_id}/messages", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(self.bearer()?)
            .json(&PostMessageBody {
                continuation_token,
                message,
            })
            .send()
            .await?;
        resp.error_for_status_ref()?;
        let byte_stream = resp.bytes_stream();
        Ok(Box::pin(stream! {
            let mut buffer = String::new();
            futures::pin_mut!(byte_stream);
            while let Some(chunk) = byte_stream.next().await {
                let chunk = match chunk {
                    Ok(c) => c,
                    Err(e) => {
                        yield Err(anyhow::Error::from(e));
                        break;
                    }
                };
                buffer.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(pos) = buffer.find('\n') {
                    let line: String = buffer.drain(..=pos).collect();
                    if let Some(event) = parse_ndjson_line(&line) {
                        match event.event_type.as_str() {
                            "text.delta" => {
                                if let Some(text) = event.text {
                                    yield Ok(StreamItem::TextDelta(text));
                                }
                            }
                            "turn.completed" => {
                                if let Some(token) = event.continuation_token {
                                    yield Ok(StreamItem::TurnCompleted {
                                        continuation_token: token,
                                    });
                                }
                            }
                            "error" => {
                                yield Err(anyhow::anyhow!(
                                    event.message.unwrap_or_else(|| "stream error".into())
                                ));
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }))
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
}