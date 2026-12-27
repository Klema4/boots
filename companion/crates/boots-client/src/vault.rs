use crate::BootsClient;
use anyhow::{Result, ensure};
pub use boots_stream::vault::*;
use reqwest::{Client, Method, Url, redirect::Policy};
use std::time::Duration;

fn secure_url(base: &str) -> bool {
    Url::parse(base).is_ok_and(|url| {
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && (url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
    })
}

impl BootsClient {
    async fn vault_call(
        &self,
        bot: &str,
        method: Method,
        suffix: &str,
        save: Option<&Save>,
    ) -> Result<List> {
        ensure!(
            secure_url(&self.base_url),
            "Vault requires HTTPS or a local server."
        );
        let bot = uuid::Uuid::parse_str(bot)?;
        let url = format!("{}/v1/bots/{bot}/vault{suffix}", self.base_url);
        let mut req = Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(Policy::none())
            .build()?
            .request(method, url)
            .bearer_auth(self.bearer()?);
        if let Some(save) = save {
            req = req.json(save);
        }
        let response = req
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("Can’t reach the vault."))?;
        match response.status().as_u16() {
            200 => response
                .json()
                .await
                .map_err(|_| anyhow::anyhow!("Invalid vault response.")),
            400 | 409 | 503 => {
                let body = response
                    .json::<serde_json::Value>()
                    .await
                    .unwrap_or_default();
                anyhow::bail!(
                    "{}",
                    body["error"]
                        .as_str()
                        .unwrap_or("Check the vault settings.")
                );
            }
            _ => anyhow::bail!(
                "Vault unavailable. Check your connection, bot access and server version."
            ),
        }
    }

    pub async fn list_vault(&self, bot: &str) -> Result<List> {
        self.vault_call(bot, Method::GET, "", None).await
    }

    pub async fn save_vault(&self, bot: &str, data: &Save) -> Result<List> {
        self.vault_call(bot, Method::POST, "", Some(data)).await
    }

    pub async fn remove_vault(&self, bot: &str, name: &str, revision: i64) -> Result<List> {
        ensure!(valid_name(name), "Invalid vault name.");
        self.vault_call(
            bot,
            Method::DELETE,
            &format!("/{name}?revision={revision}"),
            None,
        )
        .await
    }
}

#[test]
fn vault_disallows_cleartext_remote_servers() {
    assert!(secure_url("https://my.domain"));
    assert!(secure_url("http://[::1]:8080"));
    assert!(!secure_url("http://localhost.example.org"));
    assert!(!secure_url("http://localhost@evil.example"));
}
