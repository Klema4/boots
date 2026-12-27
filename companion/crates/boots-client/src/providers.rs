use crate::BootsClient;
use anyhow::{Context, ensure};
pub use boots_stream::providers::{ChatRoute, Generation, Provider, Providers};
use futures::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

impl BootsClient {
    pub async fn providers(&self) -> anyhow::Result<Providers> {
        Ok(self
            .http
            .get(format!("{}/v1/models/providers", self.base_url))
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

    pub async fn add_model_key(&self, label: &str, key: &str) -> anyhow::Result<()> {
        let response = self
            .http
            .post(format!("{}/v1/models/keys", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(&serde_json::json!({"label":label,"key":key}))
            .send()
            .await?;
        ensure!(response.status() != 409, "That key name is already in use");
        ensure!(
            response.status().is_success(),
            "Check your key and its name"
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
