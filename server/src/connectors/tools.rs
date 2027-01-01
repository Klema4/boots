//! Turns connected services into tools of a model and runs them.

use anyhow::Context;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::config::Config;
use crate::connectors::http::truncate_chars;
use crate::connectors::mcp::McpServer;
use crate::connectors::oauth::resolve_fresh_secrets;
use crate::connectors::providers::{
    count_tools_for_provider, execute_provider_tool, tools_for_provider,
};
use crate::connectors::{ConnectorConfig, ConnectorDbRow};
use crate::ids::entity_id_to_string;

const MAX_TOOL_OUTPUT_CHARS: usize = 10_000;
/// Model providers reject requests with more than 128 tools. This leaves room for built-in ones.
const MAX_CONNECTOR_TOOLS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub function: ToolFunctionDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Clone)]
pub struct BoundTool {
    pub connector: Arc<ConnectorDbRow>,
    pub connector_name: String,
    pub remote_name: String,
    pub is_write: bool,
}

impl BoundTool {
    /// MCP servers do not reliably say which tools change something.
    pub fn is_plain_read(&self) -> bool {
        !self.is_write && self.connector.provider != "mcp"
    }
}

pub struct ChatScope {
    pub owner: Vec<u8>,
    pub bot: Vec<u8>,
    pub private_session: Option<uuid::Uuid>,
}

pub struct ActiveToolSet {
    pub computer_images: bool,
    pub computer_env: Option<(i64, Vec<boots_stream::vault::Item>)>,
    pub computer_host: Option<uuid::Uuid>,
    pub chat: Option<ChatScope>,
    pub definitions: Vec<ToolDefinition>,
    pub bindings: HashMap<String, BoundTool>,
    pub system_note: String,
}

pub fn count_tools_for_connector(
    provider: &str,
    allow_write: bool,
    config: &ConnectorConfig,
) -> usize {
    count_tools_for_provider(provider, allow_write, config)
}

pub(crate) fn fn_def(name: &str, description: &str, parameters: Value) -> ToolDefinition {
    ToolDefinition {
        tool_type: "function".into(),
        function: ToolFunctionDef {
            name: name.into(),
            description: description.into(),
            parameters,
        },
    }
}

fn sanitize_tool_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    cleaned.chars().take(64).collect()
}

/// Apply the saved per-routine allowlist on top of current bot permissions.
pub fn routine_tools(
    mut connectors: Vec<ConnectorDbRow>,
    writes: &[String],
) -> anyhow::Result<ActiveToolSet> {
    // Custom MCP servers do not reliably distinguish reads from writes.
    connectors.retain(|c| c.provider != "mcp");
    let tools = build_filtered_tools(&connectors, Some(writes));
    anyhow::ensure!(
        writes
            .iter()
            .all(|n| tools.bindings.get(n).is_some_and(|b| b.is_write)),
        "Required write permission unavailable"
    );
    Ok(tools)
}

pub fn build_tool_set(connectors: &[ConnectorDbRow]) -> ActiveToolSet {
    build_filtered_tools(connectors, None)
}

fn build_filtered_tools(connectors: &[ConnectorDbRow], writes: Option<&[String]>) -> ActiveToolSet {
    let mut definitions = Vec::new();
    let mut bindings = HashMap::new();
    let mut summary_lines = Vec::new();

    let mut ranks: Vec<(usize, String)> = Vec::new();

    for conn in connectors {
        let shared = Arc::new(conn.clone());
        let mut rank = 0;
        let allow_write = conn.allow_write != 0;
        let config = conn.parsed_config();
        let mut has_writes = false;
        let acct = conn
            .account_label
            .as_deref()
            .map(|a| format!(" ({a})"))
            .unwrap_or_default();

        let mut register = |def: ToolDefinition, remote: &str, is_write: bool| {
            if is_write && (!allow_write || writes.is_some_and(|w| !w.contains(&def.function.name)))
            {
                return;
            }
            has_writes |= is_write;
            let key = def.function.name.clone();
            // Writes a routine depends on are never dropped by the limit below.
            let needed = is_write && writes.is_some();
            ranks.push((if needed { 0 } else { rank }, key.clone()));
            rank += 1;
            bindings.insert(
                key,
                BoundTool {
                    connector: shared.clone(),
                    connector_name: conn.label.clone(),
                    remote_name: remote.to_string(),
                    is_write,
                },
            );
            definitions.push(def);
        };

        if conn.provider == "mcp" {
            let short_id = entity_id_to_string(&conn.id)
                .unwrap_or_default()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .rev()
                .take(6)
                .collect::<String>();
            for tool in &config.mcp_tools {
                let local_name = sanitize_tool_name(&format!("mcp_{short_id}_{}", tool.name));
                let desc = if tool.description.trim().is_empty() {
                    format!("Remote MCP tool '{}' on {}", tool.name, conn.label)
                } else {
                    format!("[{}] {}", conn.label, tool.description)
                };
                let schema = if tool.input_schema.is_object() {
                    tool.input_schema.clone()
                } else {
                    json!({ "type": "object", "properties": {} })
                };
                register(fn_def(&local_name, &desc, schema), &tool.name, false);
            }
        } else {
            for spec in tools_for_provider(&conn.provider) {
                let remote = spec.def.function.name.clone();
                register(spec.def.clone(), &remote, spec.is_write);
            }
        }

        let mode = if has_writes { "read+write" } else { "read-only" };
        summary_lines.push(format!("- {}{acct} [{}]: {}", conn.label, conn.provider, mode));
    }

    if definitions.len() > MAX_CONNECTOR_TOOLS {
        // Every connector keeps its first tools instead of the last connectors losing all of them.
        ranks.sort_by_key(|(rank, _)| *rank);
        let kept: HashSet<_> = ranks
            .drain(..)
            .take(MAX_CONNECTOR_TOOLS)
            .map(|(_, name)| name)
            .collect();
        definitions.retain(|d: &ToolDefinition| kept.contains(&d.function.name));
        bindings.retain(|name, _| kept.contains(name));
        summary_lines.push(
            "Some less common actions are unavailable because many apps are connected. If one is missing, suggest assigning fewer apps to this bot.".into(),
        );
    }

    let system_note = if summary_lines.is_empty() {
        String::new()
    } else {
        format!(
            "You have access to the following connected external apps via tool calls:\n{}\nUse a connected app only when the current request requires external data or an external action. \
For greetings, conversation, drafting, translation and rewriting, reply directly in chat using the supplied context. \
A request to greet people means write a greeting here. Do not look up members or contact anyone unless explicitly asked. \
If an external destination or recipient is ambiguous, ask one short question before searching or sending. \
Use only relevant apps, stop once you have enough information, and avoid repeated searches. \
Never invent external data or claim an action succeeded without confirmation. Confirm before making changes when intent is ambiguous.",
            summary_lines.join("\n")
        )
    };

    ActiveToolSet {
        computer_env:None,
        computer_host:None,
        computer_images:false,
        chat: None,
        definitions,
        bindings,
        system_note,
    }
}

pub fn summarize_tool_call(name: &str, args: &Value) -> String {
    let hint = args
        .get("repo")
        .or_else(|| args.get("query"))
        .or_else(|| args.get("url"))
        .or_else(|| args.get("subject"))
        .or_else(|| args.get("to"))
        .or_else(|| args.get("title"))
        .or_else(|| args.get("name"))
        .or_else(|| args.get("package"))
        .or_else(|| args.get("ids"))
        .or_else(|| args.get("channel_id"))
        .or_else(|| args.get("message_id"))
        .or_else(|| args.get("page_id"))
        .or_else(|| args.get("file_id"))
        .and_then(|v| v.as_str());
    match hint {
        Some(h) if !h.trim().is_empty() => format!("{name} ({})", truncate_chars(h.trim(), 40)),
        _ => name.to_string(),
    }
}

pub async fn execute_tool_call(
    pool: &SqlitePool,
    config: &Config,
    client: &Client,
    bound: &BoundTool,
    args_json: &str,
) -> (bool, String) {
    let args: Value = if args_json.trim().is_empty() {
        json!({})
    } else {
        match serde_json::from_str(args_json) {
            Ok(v) => v,
            Err(e) => {
                return (
                    false,
                    json!({ "error": format!("invalid tool arguments: {e}") }).to_string(),
                );
            }
        }
    };

    if bound.is_write && bound.connector.allow_write == 0 {
        return (
            false,
            json!({ "error": "Write access is disabled for this connector. Enable 'Allow write actions' in Settings -> Connectors." }).to_string(),
        );
    }

    match run_tool_inner(pool, config, client, bound, &args).await {
        Ok(val) => {
            let text = serde_json::to_string(&val).unwrap_or_else(|_| val.to_string());
            (true, truncate_chars(&text, MAX_TOOL_OUTPUT_CHARS))
        }
        Err(e) => {
            let msg = format!("{e:#}");
            tracing::warn!(
                provider = %bound.connector.provider,
                tool = %bound.remote_name,
                error = %msg,
                "connector tool failed"
            );
            (false, json!({ "error": truncate_chars(&msg, 400) }).to_string())
        }
    }
}

async fn run_tool_inner(
    pool: &SqlitePool,
    config: &Config,
    client: &Client,
    bound: &BoundTool,
    args: &Value,
) -> anyhow::Result<Value> {
    let secrets = resolve_fresh_secrets(pool, config, client, &bound.connector).await?;
    let conn_cfg = bound.connector.parsed_config();

    if bound.connector.provider == "mcp" {
        let url = conn_cfg.mcp_url.as_deref().context("missing MCP URL")?;
        let token = secrets
            .bearer_token
            .as_deref()
            .or(secrets.access_token.as_deref())
            .filter(|s| !s.trim().is_empty());
        let server = McpServer {
            client,
            url,
            token,
            auth_header: conn_cfg.mcp_auth_header.as_deref(),
        };
        return server.call_tool(&bound.remote_name, args.clone()).await;
    }

    execute_provider_tool(
        client,
        &bound.connector.provider,
        &bound.remote_name,
        &secrets,
        &conn_cfg,
        args,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connectors::http::{validate_github_repo, validate_path_id};

    fn sample_row(provider: &str, allow_write: i64) -> ConnectorDbRow {
        ConnectorDbRow {
            id: vec![0x01; 16],
            provider: provider.into(),
            label: provider.into(),
            status: "connected".into(),
            account_label: Some("demo".into()),
            auth_kind: "token".into(),
            credentials_enc: "enc".into(),
            config_json: "{}".into(),
            enabled: 1,
            allow_write,
            last_error: None,
            last_checked_at: None,
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn write_tools_are_gated_by_allow_write() {
        let ro = build_tool_set(&[sample_row("github", 0), sample_row("gmail", 0)]);
        assert!(!ro.bindings.contains_key("github_create_issue"));
        assert!(!ro.bindings.contains_key("gmail_send_message"));
        assert!(ro.bindings.contains_key("github_list_prs"));
        assert!(ro.bindings.contains_key("gmail_search_messages"));

        let rw = build_tool_set(&[sample_row("github", 1), sample_row("gmail", 1)]);
        assert!(rw.bindings.contains_key("github_create_issue"));
        assert!(rw.bindings.contains_key("gmail_send_message"));
    }

    #[test]
    fn routines_only_get_requested_and_currently_enabled_writes() {
        let writes = ["gmail_send_message".to_owned()];
        let tools =
            routine_tools(vec![sample_row("gmail", 1), sample_row("github", 1)], &writes).unwrap();
        assert_eq!(tools.bindings.values().filter(|b| b.is_write).count(), 1);
        assert!(tools.bindings.contains_key("gmail_send_message"));
        assert!(tools.bindings.contains_key("github_list_prs"));
        assert!(
            tools
                .definitions
                .iter()
                .all(|d| tools.bindings.contains_key(&d.function.name))
        );
        assert!(tools.chat.is_none());
        assert!(routine_tools(vec![sample_row("gmail", 0)], &writes).is_err());
        assert!(routine_tools(vec![], &writes).is_err());
    }

    #[test]
    fn validates_github_repo_and_rejects_traversal() {
        assert_eq!(
            validate_github_repo("Klema4/boots").unwrap(),
            "Klema4/boots"
        );
        assert!(validate_github_repo("owner/../secret").is_err());
        assert!(validate_github_repo("a/b/c").is_err());
        assert!(validate_github_repo("no-slash").is_err());
        assert!(validate_path_id("../etc").is_err());
    }

    #[test]
    fn count_tools_matches_build_tool_set() {
        for entry in crate::connectors::provider_catalog() {
            if entry.id == "mcp" {
                continue;
            }
            for allow_write in [false, true] {
                let row = sample_row(&entry.id, i64::from(allow_write));
                let set = build_tool_set(&[row]);
                let count = count_tools_for_connector(&entry.id, allow_write, &ConnectorConfig::default());
                assert_eq!(set.definitions.len(), count, "mismatch for {} (write={allow_write})", entry.id);
            }
        }
    }
}
