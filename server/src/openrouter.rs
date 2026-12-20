use futures::{StreamExt, stream::BoxStream};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct ImageUrl {
    pub url: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentPart {
    Text { text: String },
    ImageUrl { image_url: ImageUrl },
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum MessageContent {
    Text(String),
    Parts(Vec<ContentPart>),
}

#[derive(Debug, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: MessageContent,
}

impl ChatMessage {
    pub fn text(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: MessageContent::Text(content.into()),
        }
    }
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage>,
    stream: bool,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Debug, Deserialize)]
struct StreamDelta {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

pub async fn stream_chat(
    client: &Client,
    api_key: &str,
    model: &str,
    messages: Vec<ChatMessage>,
) -> anyhow::Result<BoxStream<'static, String>> {
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(api_key)
        .header("HTTP-Referer", "https://github.com/Klema4/boots")
        .header("X-Title", "Boots")
        .json(&ChatRequest {
            model,
            messages,
            stream: true,
        })
        .send()
        .await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("OpenRouter error {status}: {body}");
    }

    let byte_stream = response.bytes_stream();
    Ok(async_stream::stream! {
        let mut buffer = String::new();
        futures::pin_mut!(byte_stream);
        while let Some(chunk) = byte_stream.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(%e, "openrouter stream read error");
                    break;
                }
            };
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buffer.find('\n') {
                let line: String = buffer.drain(..=pos).collect();
                let line = line.trim();
                if line.is_empty() || line == "data: [DONE]" {
                    continue;
                }
                let json = line.strip_prefix("data: ").unwrap_or(line);
                if let Ok(parsed) = serde_json::from_str::<StreamChunk>(json) {
                    if let Some(choice) = parsed.choices.first() {
                        if let Some(content) = &choice.delta.content {
                            if !content.is_empty() {
                                yield content.clone();
                            }
                        }
                    }
                }
            }
        }
    }
    .boxed())
}

#[derive(Debug, Deserialize)]
struct CompletionChoice {
    message: CompletionMessage,
}

#[derive(Debug, Deserialize)]
struct CompletionMessage {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CompletionResponse {
    choices: Vec<CompletionChoice>,
}

pub async fn complete_once(
    client: &Client,
    api_key: &str,
    model: &str,
    prompt: &str,
) -> anyhow::Result<String> {
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(api_key)
        .header("HTTP-Referer", "https://github.com/Klema4/boots")
        .header("X-Title", "Boots")
        .json(&ChatRequest {
            model,
            messages: vec![ChatMessage::text("user", prompt)],
            stream: false,
        })
        .send()
        .await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("OpenRouter completion error {status}: {body}");
    }

    let parsed: CompletionResponse = response.json().await?;
    Ok(parsed
        .choices
        .first()
        .and_then(|c| c.message.content.clone())
        .unwrap_or_default())
}

#[derive(Debug, Serialize)]
struct EmbeddingRequest<'a> {
    model: &'a str,
    input: &'a str,
}

#[derive(Debug, Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
}

#[derive(Debug, Deserialize)]
struct EmbeddingResponse {
    data: Vec<EmbeddingData>,
}

pub async fn embedding_once(
    client: &Client,
    api_key: &str,
    model: &str,
    input: &str,
) -> anyhow::Result<usize> {
    let response = client
        .post("https://openrouter.ai/api/v1/embeddings")
        .bearer_auth(api_key)
        .header("HTTP-Referer", "https://github.com/Klema4/boots")
        .header("X-Title", "Boots")
        .json(&EmbeddingRequest { model, input })
        .send()
        .await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("OpenRouter embedding error {status}: {body}");
    }

    let parsed: EmbeddingResponse = response.json().await?;
    Ok(parsed
        .data
        .first()
        .map(|d| d.embedding.len())
        .unwrap_or(0))
}

pub async fn fetch_model_catalog(
    client: &Client,
    api_key: &str,
) -> anyhow::Result<Vec<String>> {
    let response = client
        .get("https://openrouter.ai/api/v1/models")
        .bearer_auth(api_key)
        .send()
        .await?;
    if !response.status().is_success() {
        anyhow::bail!("OpenRouter models list failed: {}", response.status());
    }
    #[derive(Deserialize)]
    struct ModelEntry {
        id: String,
    }
    #[derive(Deserialize)]
    struct ModelsList {
        data: Vec<ModelEntry>,
    }
    let parsed: ModelsList = response.json().await?;
    Ok(parsed.data.into_iter().map(|m| m.id).collect())
}

pub fn mock_stream(reply: String) -> BoxStream<'static, String> {
    async_stream::stream! {
        for word in reply.split_whitespace() {
            yield format!("{word} ");
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    }
    .boxed()
}