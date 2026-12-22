use futures::{StreamExt, stream::BoxStream};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

use crate::config::Config;
use crate::connectors::providers::http_client as connector_http_client;
use crate::connectors::tools::{ActiveToolSet, ToolDefinition, execute_tool_call, summarize_tool_call};

// Preserve the six-request ceiling, reserving the last request for an answer.
const MAX_TOOL_ROUNDS: usize = 5;

fn prepare_round<'a>(
    round: usize,
    messages: &mut Vec<ChatMessage>,
    tools: Option<&'a [ToolDefinition]>,
) -> Option<&'a [ToolDefinition]> {
    if round < MAX_TOOL_ROUNDS {
        return tools;
    }
    let position = messages.iter().take_while(|m| m.role == "system").count();
    messages.insert(position, ChatMessage::text(
        "system",
        "Answer the user now in their language using the conversation and the results already obtained. \
         No more tools are available. If essential information is missing, briefly explain what is missing \
         and ask one focused question. Never invent results or claim unconfirmed actions.",
    ));
    None
}

#[derive(Debug, Clone)]
pub enum TurnEvent {
    Question(boots_stream::Question),
    Failed(String),
    TextDelta(String),
    ToolStarted {
        connector: String,
        tool: String,
        summary: String,
    },
    ToolCompleted {
        connector: String,
        tool: String,
        summary: String,
        ok: bool,
    },
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: ToolCallFunction,
}

#[derive(Debug, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: Option<MessageContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    pub fn text(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: Some(MessageContent::Text(content.into())),
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn parts(role: impl Into<String>, parts: Vec<ContentPart>) -> Self {
        Self {
            role: role.into(),
            content: Some(MessageContent::Parts(parts)),
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn assistant_tool_calls(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self {
            role: "assistant".into(),
            content: content.filter(|s| !s.is_empty()).map(MessageContent::Text),
            tool_calls: Some(tool_calls),
            tool_call_id: None,
        }
    }

    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: "tool".into(),
            content: Some(MessageContent::Text(content.into())),
            tool_calls: None,
            tool_call_id: Some(tool_call_id.into()),
        }
    }
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<&'a [ToolDefinition]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Debug, Deserialize)]
struct StreamToolCallFnDelta {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StreamToolCallDelta {
    index: usize,
    id: Option<String>,
    #[serde(rename = "type")]
    call_type: Option<String>,
    function: Option<StreamToolCallFnDelta>,
}

#[derive(Debug, Deserialize)]
struct StreamDelta {
    content: Option<String>,
    tool_calls: Option<Vec<StreamToolCallDelta>>,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

pub async fn stream_chat_with_tools(
    client: Client,
    api_key: String,
    model: String,
    mut messages: Vec<ChatMessage>,
    tool_set: Option<ActiveToolSet>,
    pool: SqlitePool,
    config: std::sync::Arc<Config>,
) -> anyhow::Result<BoxStream<'static, TurnEvent>> {
    let mut tool_defs: Option<Vec<ToolDefinition>> = tool_set
        .as_ref()
        .filter(|ts| !ts.definitions.is_empty())
        .map(|ts| ts.definitions.clone());

    // Preflight the first request so HTTP/auth errors surface immediately to the caller.
    let first_resp = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(&api_key)
        .header("HTTP-Referer", "https://github.com/Klema4/boots")
        .header("X-Title", "Boots")
        .json(&ChatRequest {
            model: &model,
            messages: &messages,
            stream: true,
            tools: tool_defs.as_deref(),
            temperature: None,
            max_tokens: None,
        })
        .send()
        .await?;

    if !first_resp.status().is_success() {
        let status = first_resp.status();
        let body = first_resp.text().await.unwrap_or_default();
        anyhow::bail!("OpenRouter error {status}: {body}");
    }

    let tool_http = connector_http_client();

    Ok(async_stream::stream! {
        let mut current_resp = Some(first_resp);
        let mut external_data = false;
        let mut local_turn = false;
        for round in 0..=MAX_TOOL_ROUNDS {
            let tools = prepare_round(round, &mut messages, tool_defs.as_deref());
            let resp = match current_resp.take() {
                Some(r) => r,
                None => {
                    let req = client
                        .post("https://openrouter.ai/api/v1/chat/completions")
                        .bearer_auth(&api_key)
                        .header("HTTP-Referer", "https://github.com/Klema4/boots")
                        .header("X-Title", "Boots")
                        .json(&ChatRequest {
                            model: &model,
                            messages: &messages,
                            stream: true,
                            tools,
                            temperature: None,
                            max_tokens: None,
                        })
                        .send()
                        .await;
                    match req {
                        Ok(r) if r.status().is_success() => r,
                        Ok(r) => {
                            let status = r.status();
                            let body = r.text().await.unwrap_or_default();
                            tracing::warn!(%status, %body, "openrouter follow-up error");
                            yield TurnEvent::Failed(format!("Tool follow-up error {status}"));
                            break;
                        }
                        Err(e) => {
                            tracing::warn!(%e, "openrouter follow-up request failed");
                            yield TurnEvent::Failed("Tool follow-up failed".into());
                            break;
                        }
                    }
                }
            };

            let mut buffer = Vec::new();
            let mut round_text = String::new();
            let mut pending_calls: BTreeMap<usize, ToolCall> = BTreeMap::new();
            let byte_stream = resp.bytes_stream();
            futures::pin_mut!(byte_stream);

            while let Some(chunk) = byte_stream.next().await {
                let chunk = match chunk {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::warn!(%e, "openrouter stream read error");
                        yield TurnEvent::Failed("Reply interrupted".into());
                        return;
                    }
                };
                // Decode complete lines so a split UTF-8 character survives chunk boundaries.
                buffer.extend_from_slice(&chunk);
                while let Some(pos) = buffer.iter().position(|&b| b == b'\n') {
                    let bytes: Vec<_> = buffer.drain(..=pos).collect();
                    let line = String::from_utf8_lossy(&bytes);
                    let line = line.trim();
                    if line.is_empty() || line == "data: [DONE]" {
                        continue;
                    }
                    let json = line.strip_prefix("data: ").unwrap_or(line);
                    if let Ok(parsed) = serde_json::from_str::<StreamChunk>(json) {
                        if let Some(choice) = parsed.choices.first() {
                            if let Some(content) = &choice.delta.content {
                                if !content.is_empty() {
                                    round_text.push_str(content);
                                    yield TurnEvent::TextDelta(content.clone());
                                }
                            }
                            if let Some(tc_deltas) = &choice.delta.tool_calls {
                                for d in tc_deltas {
                                    let entry = pending_calls.entry(d.index).or_insert_with(|| ToolCall {
                                        id: String::new(),
                                        call_type: "function".into(),
                                        function: ToolCallFunction {
                                            name: String::new(),
                                            arguments: String::new(),
                                        },
                                    });
                                    if let Some(id) = &d.id {
                                        if !id.is_empty() {
                                            entry.id = id.clone();
                                        }
                                    }
                                    if let Some(ct) = &d.call_type {
                                        if !ct.is_empty() {
                                            entry.call_type = ct.clone();
                                        }
                                    }
                                    if let Some(f) = &d.function {
                                        if let Some(name) = &f.name {
                                            entry.function.name.push_str(name);
                                        }
                                        if let Some(args) = &f.arguments {
                                            entry.function.arguments.push_str(args);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if tools.is_none() {
                if round_text.trim().is_empty() {
                    yield TurnEvent::Failed("I couldn't generate a reply. Please try again.".into());
                }
                break;
            }
            if pending_calls.is_empty() {
                break;
            }
            let Some(ts) = tool_set.as_ref() else {
                break;
            };

            let calls: Vec<ToolCall> = pending_calls.into_values().collect();
            // A clarification ends the turn before any sibling action can execute.
            if ts.chat.is_some() && let Some(call) = calls.iter().find(|c| c.function.name == crate::questions::TOOL) {
                if let Some(q) = boots_stream::Question::parse(&call.function.arguments) {
                    if !round_text.trim_end().ends_with(&q.question) {
                        let prefix = if round_text.is_empty() { "" } else { "\n\n" };
                        yield TurnEvent::TextDelta(format!("{prefix}{}", q.question));
                    }
                    yield TurnEvent::Question(q);
                } else {
                    messages.push(ChatMessage::assistant_tool_calls(Some(round_text), calls.clone()));
                    for call in calls {
                        messages.push(ChatMessage::tool_result(call.id, "No actions performed. Ask one question with 2–6 distinct short choices and a multiple boolean."));
                    }
                    continue;
                }
                break;
            }
            messages.push(ChatMessage::assistant_tool_calls(Some(round_text), calls.clone()));

            let local = |name: &str| matches!(name, crate::memory::TOOL | crate::routines::TOOL);
            // Never execute the future action as part of scheduling it, even
            // when the model emits both calls in one batch.
            if !external_data && calls.iter().any(|c| local(&c.function.name)) {
                local_turn = true;
            }
            if let Some(defs) = &mut tool_defs {
                defs.retain(|d| d.function.name == crate::questions::TOOL || local(&d.function.name) == local_turn);
            }
            for call in calls {
                let args_val: Value = serde_json::from_str(&call.function.arguments)
                    .unwrap_or_else(|_| Value::Object(serde_json::Map::new()));
                if local(&call.function.name) {
                    let saving = call.function.name == crate::memory::TOOL;
                    let result = if external_data {
                        Err(anyhow::anyhow!("Manage memories and routines separately from connected apps"))
                    } else if saving {
                        crate::memory::save_from_chat(&pool, ts, args_val).await
                    } else {
                        crate::routines::invoke(&pool, ts, args_val).await
                    };
                    let (ok, summary, data) = match result {
                        Ok((summary, value)) => (true, summary, value),
                        Err(error) => (false, if saving { "Memory not saved" } else { "Routine request failed" }.into(), serde_json::json!({"error":error.to_string()})),
                    };
                    yield TurnEvent::ToolCompleted {connector:"Boots".into(), tool:call.function.name, summary, ok};
                    messages.push(ChatMessage::tool_result(call.id, data.to_string()));
                    continue;
                }
                if local_turn {
                    messages.push(ChatMessage::tool_result(
                        call.id,
                        r#"{"error":"Only memory and routine management are available in this turn. No external action was performed."}"#,
                    ));
                    continue;
                }
                external_data = true;
                let summary = summarize_tool_call(&call.function.name, &args_val);
                let Some(bound) = ts.bindings.get(&call.function.name) else {
                    yield TurnEvent::ToolCompleted {
                        connector: "unknown".into(),
                        tool: call.function.name.clone(),
                        summary,
                        ok: false,
                    };
                    messages.push(ChatMessage::tool_result(
                        call.id,
                        format!(r#"{{"error":"unknown tool '{}'"}}"#, call.function.name),
                    ));
                    continue;
                };

                yield TurnEvent::ToolStarted {
                    connector: bound.connector_name.clone(),
                    tool: call.function.name.clone(),
                    summary: summary.clone(),
                };
                let (ok, output) =
                    execute_tool_call(&pool, &config, &tool_http, bound, &call.function.arguments)
                        .await;
                yield TurnEvent::ToolCompleted {
                    connector: bound.connector_name.clone(),
                    tool: call.function.name.clone(),
                    summary,
                    ok,
                };
                messages.push(ChatMessage::tool_result(call.id, output));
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

pub async fn complete_messages(
    client: &Client,
    api_key: &str,
    model: &str,
    messages: &[ChatMessage],
    temperature: Option<f32>,
    max_tokens: Option<u32>,
) -> anyhow::Result<String> {
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(api_key)
        .header("HTTP-Referer", "https://github.com/Klema4/boots")
        .header("X-Title", "Boots")
        .json(&ChatRequest {
            model,
            messages,
            stream: false,
            tools: None,
            temperature,
            max_tokens,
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

pub async fn embedding_vec(
    client: &Client,
    api_key: &str,
    model: &str,
    input: &str,
) -> anyhow::Result<Vec<f32>> {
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
        .into_iter()
        .next()
        .map(|d| d.embedding)
        .unwrap_or_default())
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

pub fn mock_stream(reply: String) -> BoxStream<'static, TurnEvent> {
    async_stream::stream! {
        for word in reply.split_whitespace() {
            yield TurnEvent::TextDelta(format!("{word} "));
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    }
    .boxed()
}

#[test]
fn final_round_keeps_tool_results_but_omits_tools() {
    let mut messages = vec![
        ChatMessage::text("system", "Bot instructions"),
        ChatMessage::text("user", "Question"),
        ChatMessage::tool_result("call", "Result"),
    ];
    assert!(prepare_round(MAX_TOOL_ROUNDS - 1, &mut messages, Some(&[])).is_some());
    assert_eq!(messages.len(), 3);
    assert!(prepare_round(MAX_TOOL_ROUNDS, &mut messages, Some(&[])).is_none());
    assert_eq!(messages[1].role, "system");
    assert_eq!(messages[2].role, "user");
    assert_eq!(messages[3].tool_call_id.as_deref(), Some("call"));
}
