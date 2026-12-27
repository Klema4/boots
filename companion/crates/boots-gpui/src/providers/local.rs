//! Loopback inference stays on the paired computer. Neither the Boots server
//! nor a phone can choose a destination, start a model server or install models.
use super::{MessageImage, Provider};
use anyhow::{Context, ensure};
use reqwest::{Client, Response, redirect::Policy};
use serde_json::{Value, json};
use std::time::Duration;

fn client() -> Client {
    Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(175))
        .build()
        .expect("local model client")
}

async fn read(mut response: Response) -> anyhow::Result<Value> {
    ensure!(response.status().is_success(), "Local model request failed");
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= 8 * 1024 * 1024,
            "Local model response too large"
        );
        bytes.extend(chunk);
    }
    Ok(serde_json::from_slice(&bytes)?)
}

impl Provider {
    pub fn local(self) -> bool {
        matches!(self, Self::Ollama | Self::LmStudio)
    }

    fn local_base(self) -> &'static str {
        match self {
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::LmStudio => "http://127.0.0.1:1234/v1",
            _ => unreachable!(),
        }
    }

    pub(super) async fn local_models(self) -> anyhow::Result<Vec<String>> {
        let response = client()
            .get(format!("{}/models", self.local_base()))
            .timeout(Duration::from_secs(4))
            .send()
            .await?;
        let data = read(response).await?;
        let ids = data["data"]
            .as_array()
            .context("Expected a model list")?
            .iter()
            .filter_map(|row| row["id"].as_str())
            .filter(|id| {
                !id.is_empty() && !id.contains("embed") && super::validate_model(id).is_ok()
            })
            .map(String::from)
            .collect::<Vec<_>>();
        ensure!(!ids.is_empty(), "Load a chat model and refresh");
        Ok(ids)
    }

    pub(super) async fn local_reply(
        self,
        id: &str,
        prompt: String,
        images: &[MessageImage],
    ) -> anyhow::Result<String> {
        super::validate_model(id)?;
        ensure!(!id.is_empty(), "Choose a model on your computer");
        let mut content = json!(prompt);
        if !images.is_empty() {
            let mut parts = vec![json!({"type":"text","text":prompt})];
            for img in images {
                parts.push(json!({"type":"image_url","image_url":{"url":format!("data:{};base64,{}",img.mime_type,img.data_base64)}}));
            }
            content = Value::Array(parts);
        }
        let response = client()
            .post(format!("{}/chat/completions", self.local_base()))
            .json(
                &json!({"model":id,"messages":[{"role":"user","content":content}],"stream":false}),
            )
            .send()
            .await
            .context("Check your local model server")?;
        let data = read(response).await?;
        data["choices"][0]["message"]["content"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .context("No reply from local model")
    }
}
