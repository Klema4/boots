pub mod directory;

use anyhow::Context;
use reqwest::Client;
use reqwest::header::{HeaderName, HeaderValue};
use serde_json::{Value, json};
use url::Url;

use crate::connectors::DiscoveredMcpTool;
use crate::connectors::http::{error_text, truncate_chars};

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const MAX_DISCOVERED_TOOLS: usize = 40;
const MAX_LIST_PAGES: usize = 4;

fn apply_auth(
    mut req: reqwest::RequestBuilder,
    token: Option<&str>,
    auth_header: Option<&str>,
) -> reqwest::RequestBuilder {
    let Some(tok) = token.map(str::trim).filter(|s| !s.is_empty()) else {
        return req;
    };
    if let Some(hdr) = auth_header.map(str::trim).filter(|s| !s.is_empty()) {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(hdr.as_bytes()),
            HeaderValue::from_str(tok),
        ) {
            req = req.header(name, val);
            return req;
        }
    }
    req.bearer_auth(tok)
}

pub async fn mcp_discover_tools_with_header(
    client: &Client,
    url: &str,
    token: Option<&str>,
    auth_header: Option<&str>,
) -> anyhow::Result<(Option<String>, Vec<DiscoveredMcpTool>)> {
    let init_payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "boots", "version": "0.1.0" }
        }
    });
    let (init_val, session_id) =
        mcp_rpc_call(client, url, token, auth_header, None, &init_payload).await?;
    if let Some(err) = init_val.get("error") {
        anyhow::bail!("MCP initialize error: {err}");
    }
    let server_name = init_val
        .pointer("/result/serverInfo/name")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    // Best-effort initialized notification (required by strict Streamable HTTP servers).
    let notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let _ = mcp_rpc_notify(client, url, token, auth_header, session_id.as_deref(), &notif).await;

    let mut tools = Vec::new();
    let mut cursor: Option<String> = None;
    for page in 0..MAX_LIST_PAGES {
        let params = match &cursor {
            Some(c) => json!({ "cursor": c }),
            None => json!({}),
        };
        let list_payload = json!({
            "jsonrpc": "2.0",
            "id": 2 + page,
            "method": "tools/list",
            "params": params
        });
        let (list_val, _) =
            mcp_rpc_call(client, url, token, auth_header, session_id.as_deref(), &list_payload)
                .await?;
        if let Some(err) = list_val.get("error") {
            anyhow::bail!("MCP tools/list error: {err}");
        }

        if let Some(arr) = list_val.pointer("/result/tools").and_then(|v| v.as_array()) {
            for item in arr {
                if tools.len() >= MAX_DISCOVERED_TOOLS {
                    break;
                }
                let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let description = item
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let input_schema = item
                    .get("inputSchema")
                    .cloned()
                    .unwrap_or_else(|| json!({ "type": "object", "properties": {} }));
                tools.push(DiscoveredMcpTool {
                    name: name.to_string(),
                    description,
                    input_schema,
                });
            }
        }
        if tools.len() >= MAX_DISCOVERED_TOOLS {
            break;
        }
        cursor = list_val
            .pointer("/result/nextCursor")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }

    Ok((server_name, tools))
}

pub async fn mcp_call_tool_with_header(
    client: &Client,
    url: &str,
    token: Option<&str>,
    auth_header: Option<&str>,
    tool_name: &str,
    arguments: Value,
) -> anyhow::Result<Value> {
    let init_payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "boots", "version": "0.1.0" }
        }
    });
    let (_, session_id) =
        mcp_rpc_call(client, url, token, auth_header, None, &init_payload).await?;

    let notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let _ = mcp_rpc_notify(client, url, token, auth_header, session_id.as_deref(), &notif).await;

    let call_payload = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": tool_name,
            "arguments": arguments
        }
    });
    let (val, _) =
        mcp_rpc_call(client, url, token, auth_header, session_id.as_deref(), &call_payload)
            .await?;
    if let Some(err) = val.get("error") {
        anyhow::bail!("MCP tool error: {err}");
    }
    Ok(val.get("result").cloned().unwrap_or(val))
}

async fn mcp_rpc_notify(
    client: &Client,
    url: &str,
    token: Option<&str>,
    auth_header: Option<&str>,
    session_id: Option<&str>,
    payload: &Value,
) -> anyhow::Result<()> {
    let mut req = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)
        .json(payload);
    req = apply_auth(req, token, auth_header);
    if let Some(sid) = session_id {
        req = req.header("Mcp-Session-Id", sid);
    }
    let _ = req.send().await?;
    Ok(())
}

async fn mcp_rpc_call(
    client: &Client,
    url: &str,
    token: Option<&str>,
    auth_header: Option<&str>,
    session_id: Option<&str>,
    payload: &Value,
) -> anyhow::Result<(Value, Option<String>)> {
    let mut req = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)
        .json(payload);
    req = apply_auth(req, token, auth_header);
    if let Some(sid) = session_id {
        req = req.header("Mcp-Session-Id", sid);
    }
    let resp = req.send().await.context("reach MCP server")?;
    let next_sid = resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    if !resp.status().is_success() {
        return Err(error_text(resp, "MCP server").await);
    }
    let text = resp.text().await.context("read MCP response")?;
    let val = parse_json_or_sse_json(&text)?;
    Ok((val, next_sid))
}

pub fn parse_json_or_sse_json(raw: &str) -> anyhow::Result<Value> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return serde_json::from_str(trimmed).context("decode MCP JSON response");
    }
    for line in trimmed.lines().rev() {
        let line = line.trim();
        if let Some(data) = line.strip_prefix("data:") {
            let data = data.trim();
            if !data.is_empty() && data != "[DONE]" {
                if let Ok(val) = serde_json::from_str::<Value>(data) {
                    return Ok(val);
                }
            }
        }
    }
    anyhow::bail!(
        "MCP server returned non-JSON response: {}",
        truncate_chars(trimmed, 180)
    )
}

pub fn format_mcp_label(server_name: Option<String>, mcp_url: &str, count: usize) -> String {
    let host = Url::parse(mcp_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| mcp_url.to_string());
    match server_name {
        Some(name) if !name.trim().is_empty() => format!("{name} ({count} tools)"),
        _ => format!("{host} ({count} tools)"),
    }
}
