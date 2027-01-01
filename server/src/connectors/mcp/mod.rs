//! A client for MCP servers.

pub mod directory;
pub mod oauth;

use anyhow::Context;
use reqwest::Client;
use reqwest::header::{HeaderName, HeaderValue};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use url::Url;

use crate::connectors::DiscoveredMcpTool;
use crate::connectors::http::{error_text, same_host_client, truncate_chars};

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const MAX_DISCOVERED_TOOLS: usize = 40;
const MAX_LIST_PAGES: usize = 4;
const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const LIST_TIMEOUT: Duration = Duration::from_secs(20);
const CALL_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_CACHED_SESSIONS: usize = 256;

/// Sessions that already completed the handshake, so a tool call takes one request instead of
/// three. `None` means the server is stateless and needs no session id.
static SESSIONS: LazyLock<Mutex<HashMap<u64, Option<String>>>> = LazyLock::new(Mutex::default);

/// One MCP server together with the credentials used to reach it.
#[derive(Clone, Copy)]
pub struct McpServer<'a> {
    pub client: &'a Client,
    pub url: &'a str,
    pub token: Option<&'a str>,
    /// Custom header for the token. Without it the token is sent as `Authorization: Bearer`.
    pub auth_header: Option<&'a str>,
}

/// The HTTP status decides if a cached session may simply be gone.
struct Rejected {
    status: Option<u16>,
    error: anyhow::Error,
}

impl From<anyhow::Error> for Rejected {
    fn from(error: anyhow::Error) -> Self {
        Self { status: None, error }
    }
}

impl McpServer<'_> {
    fn token(&self) -> Option<&str> {
        self.token.map(str::trim).filter(|s| !s.is_empty())
    }

    fn session_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.url, self.token(), self.auth_header).hash(&mut hasher);
        hasher.finish()
    }

    fn request(&self, session: Option<&str>, payload: &Value) -> reqwest::RequestBuilder {
        let custom = self.token().zip(self.auth_header).and_then(|(token, header)| {
            Some((
                HeaderName::from_bytes(header.trim().as_bytes()).ok()?,
                HeaderValue::from_str(token).ok()?,
            ))
        });
        let client = if custom.is_some() { same_host_client() } else { self.client };
        let mut request = client
            .post(self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)
            .json(payload);
        request = match (custom, self.token()) {
            (Some((name, value)), _) => request.header(name, value),
            (None, Some(token)) => request.bearer_auth(token),
            _ => request,
        };
        match session {
            Some(id) => request.header("Mcp-Session-Id", id),
            None => request,
        }
    }

    async fn call(
        &self,
        session: Option<&str>,
        id: u64,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<(Value, Option<String>), Rejected> {
        let payload = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let response = self
            .request(session, &payload)
            .timeout(timeout)
            .send()
            .await
            .map_err(reqwest::Error::without_url)
            .context("reach MCP server")?;
        let status = response.status();
        if !status.is_success() {
            return Err(Rejected {
                status: Some(status.as_u16()),
                error: error_text(response, "MCP server").await,
            });
        }
        let session = response
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let message = read_reply(response, id).await?;
        if let Some(error) = message.get("error") {
            let text = error.get("message").and_then(Value::as_str);
            let text = text.map_or_else(|| error.to_string(), str::to_owned);
            return Err(anyhow::anyhow!("MCP {method} error: {text}").into());
        }
        Ok((message.get("result").cloned().unwrap_or(message), session))
    }

    /// Returns the server name and the session id, which stateless servers leave out.
    async fn initialize(&self) -> Result<(Option<String>, Option<String>), Rejected> {
        let params = json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "boots", "version": env!("CARGO_PKG_VERSION") }
        });
        let (result, session) = self.call(None, 1, "initialize", params, LIST_TIMEOUT).await?;
        // Strict servers wait for this notification. Others reject it, which does no harm.
        let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let _ = self
            .request(session.as_deref(), &ready)
            .timeout(LIST_TIMEOUT)
            .send()
            .await;
        let name = result.pointer("/serverInfo/name").and_then(Value::as_str);
        Ok((name.map(str::to_owned), session))
    }

    pub async fn discover_tools(&self) -> anyhow::Result<(Option<String>, Vec<DiscoveredMcpTool>)> {
        let (name, session) = self.initialize().await.map_err(|r| r.error)?;
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        for page in 0..MAX_LIST_PAGES {
            let params = cursor.map_or_else(|| json!({}), |c| json!({ "cursor": c }));
            let (result, _) = self
                .call(session.as_deref(), 2 + page as u64, "tools/list", params, LIST_TIMEOUT)
                .await
                .map_err(|r| r.error)?;
            let found = result.get("tools").and_then(Value::as_array).into_iter().flatten();
            tools.extend(found.filter_map(|item| {
                Some(DiscoveredMcpTool {
                    name: item.get("name")?.as_str()?.to_owned(),
                    description: item
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    input_schema: item
                        .get("inputSchema")
                        .cloned()
                        .unwrap_or_else(|| json!({ "type": "object", "properties": {} })),
                })
            }));
            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            if cursor.is_none() || tools.len() >= MAX_DISCOVERED_TOOLS {
                break;
            }
        }
        tools.truncate(MAX_DISCOVERED_TOOLS);
        Ok((name, tools))
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> anyhow::Result<Value> {
        let key = self.session_key();
        let params = json!({ "name": name, "arguments": arguments });
        let known = SESSIONS.lock().unwrap().get(&key).cloned();
        if let Some(session) = known {
            let reply = self
                .call(session.as_deref(), 2, "tools/call", params.clone(), CALL_TIMEOUT)
                .await;
            match reply {
                Ok((result, _)) => return tool_result(result),
                // The server refused the session without running the tool, so a retry is safe.
                Err(Rejected { status: Some(400 | 404), .. }) => {
                    SESSIONS.lock().unwrap().remove(&key);
                }
                Err(rejected) => return Err(rejected.error),
            }
        }
        let (_, session) = self.initialize().await.map_err(|r| r.error)?;
        let (result, _) = self
            .call(session.as_deref(), 2, "tools/call", params, CALL_TIMEOUT)
            .await
            .map_err(|r| r.error)?;
        let mut sessions = SESSIONS.lock().unwrap();
        if sessions.len() >= MAX_CACHED_SESSIONS {
            sessions.clear();
        }
        sessions.insert(key, session);
        drop(sessions);
        tool_result(result)
    }
}

/// Unwraps the text of a tool result. Servers often send the same data again as
/// `structuredContent`, which would only cost tokens.
fn tool_result(result: Value) -> anyhow::Result<Value> {
    let content = result.get("content").and_then(Value::as_array);
    let texts: Option<Vec<&str>> = content.map(|items| {
        items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect()
    });
    let text = texts.map(|t| t.join("\n")).filter(|t| !t.trim().is_empty());
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        anyhow::bail!("{}", text.unwrap_or_else(|| "the MCP tool reported an error".into()));
    }
    let only_text = content.is_some_and(|c| c.iter().all(|i| i.get("text").is_some()));
    Ok(match text {
        Some(text) if only_text => serde_json::from_str(&text).unwrap_or(json!({ "text": text })),
        _ => result,
    })
}

/// Reads until the reply with our id arrives. Some servers keep the event stream open after
/// it, so waiting for the end of the response would run into the timeout.
async fn read_reply(mut response: reqwest::Response, id: u64) -> anyhow::Result<Value> {
    let streamed = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/event-stream"));
    let mut body = Vec::new();
    let mut parsed = 0;
    while let Some(chunk) = response.chunk().await.context("read MCP response")? {
        anyhow::ensure!(
            body.len() + chunk.len() <= MAX_MESSAGE_BYTES,
            "MCP response is too large"
        );
        body.extend_from_slice(&chunk);
        while streamed && let Some(end) = body[parsed..].iter().position(|b| *b == b'\n') {
            let line = &body[parsed..parsed + end];
            parsed += end + 1;
            if let Some(data) = line.strip_prefix(b"data:")
                && let Ok(message) = serde_json::from_slice::<Value>(data)
                && message.get("id").and_then(Value::as_u64) == Some(id)
            {
                return Ok(message);
            }
        }
    }
    parse_json_or_sse_json(&String::from_utf8_lossy(&body))
}

pub fn parse_json_or_sse_json(raw: &str) -> anyhow::Result<Value> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return serde_json::from_str(trimmed).context("decode MCP JSON response");
    }
    trimmed
        .lines()
        .rev()
        .filter_map(|line| line.trim().strip_prefix("data:"))
        .find_map(|data| serde_json::from_str(data.trim()).ok())
        .with_context(|| {
            format!("MCP server returned non-JSON response: {}", truncate_chars(trimmed, 180))
        })
}

pub fn format_mcp_label(server_name: Option<String>, mcp_url: &str, count: usize) -> String {
    let name = server_name
        .filter(|name| !name.trim().is_empty())
        .or_else(|| Url::parse(mcp_url).ok()?.host_str().map(str::to_owned))
        .unwrap_or_else(|| mcp_url.to_owned());
    format!("{name} ({count} tools)")
}

#[cfg(test)]
pub mod tests;
