use crate::BootsClient;
use anyhow::{Context, ensure};
pub use boots_stream::providers::{ChatRoute, Generation, Provider, Providers};
use futures::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

/// Only send an API credential over TLS or to the same computer.
pub fn can_save_model_key(base: &str) -> bool {
    reqwest::Url::parse(base).is_ok_and(|url| {
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && (url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
    })
}

#[test]
fn remote_api_keys_require_https() {
    assert!(can_save_model_key("https://boots.example.com"));
    assert!(can_save_model_key("http://[::1]:8080"));
    assert!(!can_save_model_key("http://localhost.example.com"));
    assert!(!can_save_model_key("http://localhost@untrusted.example"));
    assert!(!can_save_model_key("https://user:pass@boots.example.com"));
}

impl BootsClient {
    pub async fn providers(&self) -> anyhow::Result<Providers> {
        Ok(self
            .http
            .get(format!("{}/v1/models/providers?multi=true", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn catalog_models(&self, full: bool) -> anyhow::Result<Vec<String>> {
        Ok(self
            .http
            .get(format!("{}/v1/models/catalog", self.base_url))
            .query(&[("full", full)])
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn allow_models(&self, ids: &[String]) -> anyhow::Result<()> {
        self.http
            .put(format!("{}/v1/models/allowed", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(ids)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn key_models(&self, id: &str) -> anyhow::Result<Vec<String>> {
        let id = uuid::Uuid::parse_str(id)?;
        Ok(self
            .http
            .get(format!("{}/v1/models/keys/{id}/models", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    /// The original OpenRouter-only endpoint is also supported by older servers.
    pub async fn add_model_key(&self, label: &str, key: &str) -> anyhow::Result<()> {
        self.save_key("keys", serde_json::json!({"label":label,"key":key}))
            .await
    }

    pub async fn connect_provider(
        &self,
        provider: &str,
        label: &str,
        key: &str,
        base: Option<&str>,
        tools: bool,
    ) -> anyhow::Result<()> {
        if provider == "openrouter" && base.is_none() && tools {
            return self.add_model_key(label, key).await;
        }
        self.save_key(
            "connections",
            serde_json::json!({
                "label": label, "key": key, "provider": provider, "base": base, "tools": tools
            }),
        )
        .await
    }

    async fn save_key(&self, path: &str, data: serde_json::Value) -> anyhow::Result<()> {
        ensure!(
            can_save_model_key(&self.base_url)
                || (data["provider"] == "kilo-free" && data["key"] == "" && data["base"].is_null()),
            "Save keys over HTTPS or on the computer running your Boots server."
        );
        let response = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()?
            .post(format!("{}/v1/models/{path}", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&data)
            .timeout(Duration::from_secs(20))
            .send()
            .await?;
        ensure!(
            response.status() != 404,
            "Update your Boots server to connect more providers"
        );
        ensure!(response.status() != 409, "That key name is already in use");
        ensure!(
            response.status().is_success(),
            "Check your provider, endpoint, key and name"
        );
        Ok(())
    }

    pub async fn remove_model_key(&self, id: &str) -> anyhow::Result<()> {
        let id = uuid::Uuid::parse_str(id)?;
        self.http
            .delete(format!("{}/v1/models/keys/{id}", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    /// The provider is fixed by the local user. A remote request cannot pass a
    /// model ID, flags, executable or file paths to the CLI.
    pub async fn serve_provider<F, Fut>(
        &self,
        provider: Provider,
        mut generate: F,
    ) -> anyhow::Result<()>
    where
        F: FnMut(Generation) -> Fut,
        Fut: Future<Output = anyhow::Result<String>>,
    {
        let mut ws = self
            .socket(&format!("/v1/models/desktop/{provider:?}"))
            .await?;
        loop {
            let frame = timeout(Duration::from_secs(60), ws.next())
                .await?
                .context("Relay closed")??;
            let data = match frame {
                Message::Text(data) => data,
                Message::Ping(_) => {
                    ws.flush().await?;
                    continue;
                }
                Message::Pong(_) => continue,
                _ => anyhow::bail!("Relay closed"),
            };
            let request: Generation = serde_json::from_str(&data)?;
            ensure!(
                request.provider == provider && request.images.len() <= 5,
                "Invalid generation"
            );
            ensure!(
                provider != Provider::Antigravity || request.images.is_empty(),
                "Text only"
            );
            for image in &request.images {
                ensure!(
                    matches!(
                        image.mime_type.as_str(),
                        "image/jpeg" | "image/png" | "image/webp" | "image/gif"
                    ) && image.data_base64.len() <= 7 * 1024 * 1024,
                    "Invalid image"
                );
            }
            // Never send process diagnostics or login information back.
            let reply = super::desktop::wait_for_reply(&mut ws, async {
                Ok(generate(request)
                    .await
                    .ok()
                    .filter(|reply| super::desktop::check_reply(reply).is_ok())
                    .unwrap_or_default())
            })
            .await?;
            timeout(
                Duration::from_secs(15),
                ws.send(Message::Text(reply.into())),
            )
            .await??;
        }
    }
}
