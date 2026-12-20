use anyhow::Context;
use reqwest::Client;
use serde::{Deserialize, Serialize};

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
    pub default_model: Option<String>,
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

    pub async fn health(&self) -> anyhow::Result<()> {
        let url = format!("{}/health", self.base_url);
        let resp = self.http.get(&url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("health check failed: {}", resp.status());
        }
        Ok(())
    }

    pub async fn pairing_request(&self) -> anyhow::Result<PairingRequestResponse> {
        let url = format!("{}/v1/pairing/request", self.base_url);
        let resp = self.http.post(&url).send().await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode pairing request")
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
            .bearer_auth(self.token.as_deref().context("not paired")?)
            .send()
            .await?;
        resp.error_for_status_ref()?;
        resp.json().await.context("decode bots")
    }
}