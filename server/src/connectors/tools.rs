use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::collections::HashMap;
use url::Url;

use crate::config::Config;
use crate::connectors::providers::{
    NOTION_VERSION, error_text, linear_auth_header, mcp_call_tool, resolve_fresh_secrets,
    truncate_chars,
};
use crate::connectors::{ConnectorConfig, ConnectorDbRow};
use crate::ids::entity_id_to_string;

const MAX_TOOL_OUTPUT_CHARS: usize = 10_000;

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
    pub connector: ConnectorDbRow,
    pub connector_name: String,
    pub remote_name: String,
    pub is_write: bool,
}

pub struct ActiveToolSet {
    pub definitions: Vec<ToolDefinition>,
    pub bindings: HashMap<String, BoundTool>,
    pub system_note: String,
}

pub fn count_tools_for_connector(provider: &str, allow_write: bool, config: &ConnectorConfig) -> usize {
    match provider {
        "github" => 5 + usize::from(allow_write),
        "gmail" => 2 + if allow_write { 2 } else { 0 },
        "outlook" => 2 + if allow_write { 2 } else { 0 },
        "google_calendar" => 1 + usize::from(allow_write),
        "google_drive" => 2,
        "notion" => 2 + usize::from(allow_write),
        "linear" => 1 + usize::from(allow_write),
        "slack" => 2 + usize::from(allow_write),
        "mcp" => config.mcp_tools.len(),
        _ => 0,
    }
}

fn fn_def(name: &str, description: &str, parameters: Value) -> ToolDefinition {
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

pub fn build_tool_set(connectors: &[ConnectorDbRow]) -> ActiveToolSet {
    let mut definitions = Vec::new();
    let mut bindings = HashMap::new();
    let mut summary_lines = Vec::new();

    for conn in connectors {
        let allow_write = conn.allow_write != 0;
        let config = conn.parsed_config();
        let mode = if allow_write { "read+write" } else { "read-only" };
        let acct = conn
            .account_label
            .as_deref()
            .map(|a| format!(" ({a})"))
            .unwrap_or_default();
        summary_lines.push(format!("- {}{acct} [{}]: {}", conn.label, conn.provider, mode));

        let mut register = |def: ToolDefinition, remote: &str, is_write: bool| {
            if is_write && !allow_write {
                return;
            }
            let key = def.function.name.clone();
            bindings.insert(
                key,
                BoundTool {
                    connector: conn.clone(),
                    connector_name: conn.label.clone(),
                    remote_name: remote.to_string(),
                    is_write,
                },
            );
            definitions.push(def);
        };

        match conn.provider.as_str() {
            "github" => {
                register(
                    fn_def(
                        "github_list_repos",
                        "List the authenticated GitHub user's repositories sorted by recent updates.",
                        json!({
                            "type": "object",
                            "properties": {
                                "limit": { "type": "integer", "description": "Max repos (1-30, default 15)" }
                            }
                        }),
                    ),
                    "github_list_repos",
                    false,
                );
                register(
                    fn_def(
                        "github_list_issues",
                        "List issues in a GitHub repository (owner/repo). Excludes pull requests.",
                        json!({
                            "type": "object",
                            "required": ["repo"],
                            "properties": {
                                "repo": { "type": "string", "description": "Repository in owner/name format" },
                                "state": { "type": "string", "enum": ["open", "closed", "all"] },
                                "limit": { "type": "integer", "description": "Max issues (1-30, default 15)" }
                            }
                        }),
                    ),
                    "github_list_issues",
                    false,
                );
                register(
                    fn_def(
                        "github_list_prs",
                        "List pull requests in a GitHub repository (owner/repo).",
                        json!({
                            "type": "object",
                            "required": ["repo"],
                            "properties": {
                                "repo": { "type": "string", "description": "Repository in owner/name format" },
                                "state": { "type": "string", "enum": ["open", "closed", "all"] },
                                "limit": { "type": "integer", "description": "Max PRs (1-30, default 15)" }
                            }
                        }),
                    ),
                    "github_list_prs",
                    false,
                );
                register(
                    fn_def(
                        "github_get_issue_or_pr",
                        "Fetch details (title, state, author, body) for a specific GitHub issue or pull request number.",
                        json!({
                            "type": "object",
                            "required": ["repo", "number"],
                            "properties": {
                                "repo": { "type": "string", "description": "Repository in owner/name format" },
                                "number": { "type": "integer", "description": "Issue or PR number" }
                            }
                        }),
                    ),
                    "github_get_issue_or_pr",
                    false,
                );
                register(
                    fn_def(
                        "github_search_code",
                        "Search code on GitHub using standard GitHub code search syntax (e.g. 'repo:owner/name fn main').",
                        json!({
                            "type": "object",
                            "required": ["query"],
                            "properties": {
                                "query": { "type": "string" },
                                "limit": { "type": "integer", "description": "Max results (1-15, default 10)" }
                            }
                        }),
                    ),
                    "github_search_code",
                    false,
                );
                register(
                    fn_def(
                        "github_create_issue",
                        "Create a new issue in a GitHub repository (owner/repo). Requires write permission.",
                        json!({
                            "type": "object",
                            "required": ["repo", "title"],
                            "properties": {
                                "repo": { "type": "string", "description": "Repository in owner/name format" },
                                "title": { "type": "string" },
                                "body": { "type": "string" }
                            }
                        }),
                    ),
                    "github_create_issue",
                    true,
                );
            }
            "gmail" => {
                register(
                    fn_def(
                        "gmail_search_messages",
                        "Search Gmail messages using Gmail query syntax (e.g. 'is:unread', 'from:alice@example.com').",
                        json!({
                            "type": "object",
                            "properties": {
                                "query": { "type": "string", "description": "Gmail search query (empty for latest)" },
                                "max_results": { "type": "integer", "description": "Max results (1-20, default 10)" }
                            }
                        }),
                    ),
                    "gmail_search_messages",
                    false,
                );
                register(
                    fn_def(
                        "gmail_read_message",
                        "Read headers and text body of a Gmail message by its message ID.",
                        json!({
                            "type": "object",
                            "required": ["message_id"],
                            "properties": {
                                "message_id": { "type": "string" }
                            }
                        }),
                    ),
                    "gmail_read_message",
                    false,
                );
                register(
                    fn_def(
                        "gmail_create_draft",
                        "Create a draft email in Gmail.",
                        json!({
                            "type": "object",
                            "required": ["to", "subject", "body"],
                            "properties": {
                                "to": { "type": "string" },
                                "subject": { "type": "string" },
                                "body": { "type": "string" }
                            }
                        }),
                    ),
                    "gmail_create_draft",
                    true,
                );
                register(
                    fn_def(
                        "gmail_send_message",
                        "Send an email via Gmail. Requires write permission.",
                        json!({
                            "type": "object",
                            "required": ["to", "subject", "body"],
                            "properties": {
                                "to": { "type": "string" },
                                "subject": { "type": "string" },
                                "body": { "type": "string" }
                            }
                        }),
                    ),
                    "gmail_send_message",
                    true,
                );
            }
            "outlook" => {
                register(
                    fn_def(
                        "outlook_search_messages",
                        "List or search Outlook/Microsoft 365 emails.",
                        json!({
                            "type": "object",
                            "properties": {
                                "query": { "type": "string", "description": "Optional search text" },
                                "top": { "type": "integer", "description": "Max messages (1-20, default 10)" }
                            }
                        }),
                    ),
                    "outlook_search_messages",
                    false,
                );
                register(
                    fn_def(
                        "outlook_read_message",
                        "Read a single Outlook email message by ID.",
                        json!({
                            "type": "object",
                            "required": ["message_id"],
                            "properties": {
                                "message_id": { "type": "string" }
                            }
                        }),
                    ),
                    "outlook_read_message",
                    false,
                );
                register(
                    fn_def(
                        "outlook_create_draft",
                        "Create a draft email in Outlook.",
                        json!({
                            "type": "object",
                            "required": ["to", "subject", "body"],
                            "properties": {
                                "to": { "type": "string" },
                                "subject": { "type": "string" },
                                "body": { "type": "string" }
                            }
                        }),
                    ),
                    "outlook_create_draft",
                    true,
                );
                register(
                    fn_def(
                        "outlook_send_message",
                        "Send an email via Outlook / Microsoft Graph. Requires write permission.",
                        json!({
                            "type": "object",
                            "required": ["to", "subject", "body"],
                            "properties": {
                                "to": { "type": "string" },
                                "subject": { "type": "string" },
                                "body": { "type": "string" }
                            }
                        }),
                    ),
                    "outlook_send_message",
                    true,
                );
            }
            "google_calendar" => {
                register(
                    fn_def(
                        "gcal_list_events",
                        "List upcoming events from the user's primary Google Calendar.",
                        json!({
                            "type": "object",
                            "properties": {
                                "time_min": { "type": "string", "description": "RFC3339 start timestamp (defaults to now)" },
                                "time_max": { "type": "string", "description": "Optional RFC3339 end timestamp" },
                                "query": { "type": "string", "description": "Optional free-text filter" },
                                "max_results": { "type": "integer", "description": "Max events (1-30, default 15)" }
                            }
                        }),
                    ),
                    "gcal_list_events",
                    false,
                );
                register(
                    fn_def(
                        "gcal_create_event",
                        "Create an event on the user's primary Google Calendar.",
                        json!({
                            "type": "object",
                            "required": ["summary", "start", "end"],
                            "properties": {
                                "summary": { "type": "string" },
                                "start": { "type": "string", "description": "RFC3339 start time" },
                                "end": { "type": "string", "description": "RFC3339 end time" },
                                "description": { "type": "string" }
                            }
                        }),
                    ),
                    "gcal_create_event",
                    true,
                );
            }
            "google_drive" => {
                register(
                    fn_def(
                        "gdrive_search_files",
                        "Search files in Google Drive by name/text.",
                        json!({
                            "type": "object",
                            "properties": {
                                "query": { "type": "string", "description": "Text to match in file name" },
                                "page_size": { "type": "integer", "description": "Max files (1-25, default 10)" }
                            }
                        }),
                    ),
                    "gdrive_search_files",
                    false,
                );
                register(
                    fn_def(
                        "gdrive_read_file_text",
                        "Read text content of a Google Doc, Sheet (as CSV), or plain-text Drive file by ID.",
                        json!({
                            "type": "object",
                            "required": ["file_id"],
                            "properties": {
                                "file_id": { "type": "string" }
                            }
                        }),
                    ),
                    "gdrive_read_file_text",
                    false,
                );
            }
            "notion" => {
                register(
                    fn_def(
                        "notion_search",
                        "Search pages and databases shared with the Notion integration.",
                        json!({
                            "type": "object",
                            "properties": {
                                "query": { "type": "string" }
                            }
                        }),
                    ),
                    "notion_search",
                    false,
                );
                register(
                    fn_def(
                        "notion_get_page",
                        "Fetch a Notion page's title and text content from its top blocks.",
                        json!({
                            "type": "object",
                            "required": ["page_id"],
                            "properties": {
                                "page_id": { "type": "string" }
                            }
                        }),
                    ),
                    "notion_get_page",
                    false,
                );
                register(
                    fn_def(
                        "notion_append_block",
                        "Append a paragraph block to a Notion page or block ID.",
                        json!({
                            "type": "object",
                            "required": ["block_id", "text"],
                            "properties": {
                                "block_id": { "type": "string" },
                                "text": { "type": "string" }
                            }
                        }),
                    ),
                    "notion_append_block",
                    true,
                );
            }
            "linear" => {
                register(
                    fn_def(
                        "linear_list_issues",
                        "List or search Linear issues.",
                        json!({
                            "type": "object",
                            "properties": {
                                "query": { "type": "string", "description": "Optional text filter" },
                                "limit": { "type": "integer", "description": "Max issues (1-30, default 15)" }
                            }
                        }),
                    ),
                    "linear_list_issues",
                    false,
                );
                register(
                    fn_def(
                        "linear_create_issue",
                        "Create a new Linear issue in a team (requires team_id and write permission).",
                        json!({
                            "type": "object",
                            "required": ["team_id", "title"],
                            "properties": {
                                "team_id": { "type": "string" },
                                "title": { "type": "string" },
                                "description": { "type": "string" }
                            }
                        }),
                    ),
                    "linear_create_issue",
                    true,
                );
            }
            "slack" => {
                register(
                    fn_def(
                        "slack_list_channels",
                        "List public Slack channels visible to the connected token.",
                        json!({
                            "type": "object",
                            "properties": {
                                "limit": { "type": "integer", "description": "Max channels (1-50, default 20)" }
                            }
                        }),
                    ),
                    "slack_list_channels",
                    false,
                );
                register(
                    fn_def(
                        "slack_read_history",
                        "Read recent messages from a Slack channel ID.",
                        json!({
                            "type": "object",
                            "required": ["channel_id"],
                            "properties": {
                                "channel_id": { "type": "string" },
                                "limit": { "type": "integer", "description": "Max messages (1-30, default 15)" }
                            }
                        }),
                    ),
                    "slack_read_history",
                    false,
                );
                register(
                    fn_def(
                        "slack_post_message",
                        "Post a message to a Slack channel ID.",
                        json!({
                            "type": "object",
                            "required": ["channel_id", "text"],
                            "properties": {
                                "channel_id": { "type": "string" },
                                "text": { "type": "string" }
                            }
                        }),
                    ),
                    "slack_post_message",
                    true,
                );
            }
            "mcp" => {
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
            }
            _ => {}
        }
    }

    let system_note = if summary_lines.is_empty() {
        String::new()
    } else {
        format!(
            "You have access to the following connected external apps via tool calls:\n{}\nUse these tools whenever the user asks about their emails, GitHub repos/issues/PRs, calendar, docs, tasks, or connected apps. Never invent data that you haven't fetched from a tool. Confirm clearly before sending emails, posting messages, or mutating external systems when intent is ambiguous.",
            summary_lines.join("\n")
        )
    };

    ActiveToolSet {
        definitions,
        bindings,
        system_note,
    }
}

pub fn summarize_tool_call(name: &str, args: &Value) -> String {
    let hint = args
        .get("repo")
        .or_else(|| args.get("query"))
        .or_else(|| args.get("subject"))
        .or_else(|| args.get("to"))
        .or_else(|| args.get("title"))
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
            Err(e) => return (false, json!({ "error": format!("invalid tool arguments: {e}") }).to_string()),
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
            tracing::warn!(provider = %bound.connector.provider, tool = %bound.remote_name, error = %msg, "connector tool failed");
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
        let bearer = secrets
            .bearer_token
            .as_deref()
            .or(secrets.access_token.as_deref())
            .filter(|s| !s.trim().is_empty());
        return mcp_call_tool(client, url, bearer, &bound.remote_name, args.clone()).await;
    }

    let token = secrets
        .access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("connector token missing")?;

    match bound.remote_name.as_str() {
        // ---- GitHub ----
        "github_list_repos" => {
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://api.github.com/user/repos?sort=updated&per_page={limit}");
            let resp = client
                .get(&url)
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub").await);
            }
            let arr: Vec<Value> = resp.json().await?;
            let items: Vec<Value> = arr
                .into_iter()
                .map(|r| {
                    json!({
                        "full_name": r.get("full_name"),
                        "description": r.get("description"),
                        "private": r.get("private"),
                        "language": r.get("language"),
                        "updated_at": r.get("updated_at"),
                        "html_url": r.get("html_url"),
                        "open_issues_count": r.get("open_issues_count"),
                    })
                })
                .collect();
            Ok(json!({ "repositories": items }))
        }
        "github_list_issues" => {
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("open");
            let state = if matches!(state, "open" | "closed" | "all") { state } else { "open" };
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://api.github.com/repos/{repo}/issues?state={state}&per_page={limit}");
            let resp = client
                .get(&url)
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub").await);
            }
            let arr: Vec<Value> = resp.json().await?;
            let items: Vec<Value> = arr
                .into_iter()
                .filter(|i| i.get("pull_request").is_none())
                .map(|i| {
                    json!({
                        "number": i.get("number"),
                        "title": i.get("title"),
                        "state": i.get("state"),
                        "author": i.pointer("/user/login"),
                        "created_at": i.get("created_at"),
                        "html_url": i.get("html_url"),
                    })
                })
                .collect();
            Ok(json!({ "repo": repo, "issues": items }))
        }
        "github_list_prs" => {
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("open");
            let state = if matches!(state, "open" | "closed" | "all") { state } else { "open" };
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://api.github.com/repos/{repo}/pulls?state={state}&per_page={limit}");
            let resp = client
                .get(&url)
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub").await);
            }
            let arr: Vec<Value> = resp.json().await?;
            let items: Vec<Value> = arr
                .into_iter()
                .map(|pr| {
                    json!({
                        "number": pr.get("number"),
                        "title": pr.get("title"),
                        "state": pr.get("state"),
                        "draft": pr.get("draft"),
                        "author": pr.pointer("/user/login"),
                        "head": pr.pointer("/head/ref"),
                        "base": pr.pointer("/base/ref"),
                        "updated_at": pr.get("updated_at"),
                        "html_url": pr.get("html_url"),
                    })
                })
                .collect();
            Ok(json!({ "repo": repo, "pull_requests": items }))
        }
        "github_get_issue_or_pr" => {
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let number = args
                .get("number")
                .and_then(|v| v.as_i64())
                .filter(|&n| n > 0)
                .context("positive 'number' is required")?;
            let url = format!("https://api.github.com/repos/{repo}/issues/{number}");
            let resp = client
                .get(&url)
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub").await);
            }
            let i: Value = resp.json().await?;
            let body = i
                .get("body")
                .and_then(|v| v.as_str())
                .map(|b| truncate_chars(b, 4000));
            Ok(json!({
                "number": i.get("number"),
                "title": i.get("title"),
                "state": i.get("state"),
                "is_pr": i.get("pull_request").is_some(),
                "author": i.pointer("/user/login"),
                "body": body,
                "html_url": i.get("html_url"),
                "comments": i.get("comments"),
            }))
        }
        "github_search_code" => {
            let query = str_arg(args, "query")?;
            let limit = int_arg(args, "limit", 10, 1, 15);
            let mut url = Url::parse("https://api.github.com/search/code")?;
            url.query_pairs_mut()
                .append_pair("q", query)
                .append_pair("per_page", &limit.to_string());
            let resp = client
                .get(url)
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub search").await);
            }
            let val: Value = resp.json().await?;
            let items: Vec<Value> = val
                .get("items")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|item| {
                    json!({
                        "repo": item.pointer("/repository/full_name"),
                        "path": item.get("path"),
                        "html_url": item.get("html_url"),
                    })
                })
                .collect();
            Ok(json!({ "total_count": val.get("total_count"), "items": items }))
        }
        "github_create_issue" => {
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let title = str_arg(args, "title")?;
            let body = str_arg_opt(args, "body").unwrap_or("");
            let url = format!("https://api.github.com/repos/{repo}/issues");
            let resp = client
                .post(&url)
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .json(&json!({ "title": title, "body": body }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub").await);
            }
            let i: Value = resp.json().await?;
            Ok(json!({
                "number": i.get("number"),
                "title": i.get("title"),
                "html_url": i.get("html_url"),
            }))
        }

        // ---- Gmail ----
        "gmail_search_messages" => {
            let query = str_arg_opt(args, "query").unwrap_or("");
            let max = int_arg(args, "max_results", 10, 1, 20);
            let mut url = Url::parse("https://gmail.googleapis.com/gmail/v1/users/me/messages")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("maxResults", &max.to_string());
                if !query.trim().is_empty() {
                    q.append_pair("q", query);
                }
            }
            let resp = client.get(url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Gmail").await);
            }
            let list: Value = resp.json().await?;
            let ids: Vec<String> = list
                .get("messages")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|m| m.get("id").and_then(|v| v.as_str()).map(str::to_string))
                .take(10)
                .collect();

            let mut summaries = Vec::new();
            for id in ids {
                if let Ok(safe_id) = validate_path_id(&id) {
                    let meta_url = format!(
                        "https://gmail.googleapis.com/gmail/v1/users/me/messages/{safe_id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject&metadataHeaders=Date"
                    );
                    if let Ok(r) = client.get(&meta_url).bearer_auth(token).send().await {
                        if r.status().is_success() {
                            if let Ok(msg) = r.json::<Value>().await {
                                summaries.push(json!({
                                    "id": id,
                                    "from": gmail_header(&msg, "From"),
                                    "subject": gmail_header(&msg, "Subject"),
                                    "date": gmail_header(&msg, "Date"),
                                    "snippet": msg.get("snippet"),
                                }));
                            }
                        }
                    }
                }
            }
            Ok(json!({ "messages": summaries }))
        }
        "gmail_read_message" => {
            let id = validate_path_id(str_arg(args, "message_id")?)?;
            let url = format!(
                "https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}?format=full"
            );
            let resp = client.get(&url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Gmail").await);
            }
            let msg: Value = resp.json().await?;
            let body = extract_gmail_body(msg.get("payload").unwrap_or(&Value::Null));
            Ok(json!({
                "id": id,
                "from": gmail_header(&msg, "From"),
                "to": gmail_header(&msg, "To"),
                "subject": gmail_header(&msg, "Subject"),
                "date": gmail_header(&msg, "Date"),
                "body": truncate_chars(&body, 6000),
            }))
        }
        "gmail_create_draft" => {
            let raw = encode_rfc822_base64url(
                str_arg(args, "to")?,
                str_arg(args, "subject")?,
                str_arg(args, "body")?,
            )?;
            let resp = client
                .post("https://gmail.googleapis.com/gmail/v1/users/me/drafts")
                .bearer_auth(token)
                .json(&json!({ "message": { "raw": raw } }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Gmail draft").await);
            }
            Ok(resp.json().await?)
        }
        "gmail_send_message" => {
            let raw = encode_rfc822_base64url(
                str_arg(args, "to")?,
                str_arg(args, "subject")?,
                str_arg(args, "body")?,
            )?;
            let resp = client
                .post("https://gmail.googleapis.com/gmail/v1/users/me/messages/send")
                .bearer_auth(token)
                .json(&json!({ "raw": raw }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Gmail send").await);
            }
            Ok(resp.json().await?)
        }

        // ---- Outlook ----
        "outlook_search_messages" => {
            let top = int_arg(args, "top", 10, 1, 20);
            let mut url = Url::parse("https://graph.microsoft.com/v1.0/me/messages")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("$top", &top.to_string());
                q.append_pair("$select", "id,subject,from,receivedDateTime,bodyPreview");
                if let Some(search) = str_arg_opt(args, "query").filter(|s| !s.trim().is_empty()) {
                    q.append_pair("$search", &format!("\"{}\"", search.replace('"', "")));
                } else {
                    q.append_pair("$orderby", "receivedDateTime desc");
                }
            }
            let resp = client.get(url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Outlook").await);
            }
            let val: Value = resp.json().await?;
            Ok(json!({ "messages": val.get("value").cloned().unwrap_or_else(|| json!([])) }))
        }
        "outlook_read_message" => {
            let id = validate_path_id(str_arg(args, "message_id")?)?;
            let url = format!(
                "https://graph.microsoft.com/v1.0/me/messages/{id}?$select=id,subject,from,toRecipients,receivedDateTime,body"
            );
            let resp = client.get(&url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Outlook").await);
            }
            let msg: Value = resp.json().await?;
            Ok(json!({
                "id": msg.get("id"),
                "subject": msg.get("subject"),
                "from": msg.pointer("/from/emailAddress"),
                "receivedDateTime": msg.get("receivedDateTime"),
                "body": msg.pointer("/body/content").and_then(|v| v.as_str()).map(|s| truncate_chars(s, 6000)),
            }))
        }
        "outlook_create_draft" => {
            let resp = client
                .post("https://graph.microsoft.com/v1.0/me/messages")
                .bearer_auth(token)
                .json(&json!({
                    "subject": str_arg(args, "subject")?,
                    "body": { "contentType": "Text", "content": str_arg(args, "body")? },
                    "toRecipients": [{ "emailAddress": { "address": str_arg(args, "to")? } }]
                }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Outlook draft").await);
            }
            let msg: Value = resp.json().await?;
            Ok(json!({ "id": msg.get("id"), "subject": msg.get("subject") }))
        }
        "outlook_send_message" => {
            let resp = client
                .post("https://graph.microsoft.com/v1.0/me/sendMail")
                .bearer_auth(token)
                .json(&json!({
                    "message": {
                        "subject": str_arg(args, "subject")?,
                        "body": { "contentType": "Text", "content": str_arg(args, "body")? },
                        "toRecipients": [{ "emailAddress": { "address": str_arg(args, "to")? } }]
                    },
                    "saveToSentItems": true
                }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Outlook send").await);
            }
            Ok(json!({ "sent": true }))
        }

        // ---- Google Calendar ----
        "gcal_list_events" => {
            let max = int_arg(args, "max_results", 15, 1, 30);
            let time_min = str_arg_opt(args, "time_min")
                .map(str::to_string)
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
            let mut url = Url::parse(
                "https://www.googleapis.com/calendar/v3/calendars/primary/events",
            )?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("singleEvents", "true");
                q.append_pair("orderBy", "startTime");
                q.append_pair("timeMin", &time_min);
                q.append_pair("maxResults", &max.to_string());
                if let Some(tmax) = str_arg_opt(args, "time_max").filter(|s| !s.trim().is_empty()) {
                    q.append_pair("timeMax", tmax);
                }
                if let Some(search) = str_arg_opt(args, "query").filter(|s| !s.trim().is_empty()) {
                    q.append_pair("q", search);
                }
            }
            let resp = client.get(url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Google Calendar").await);
            }
            let val: Value = resp.json().await?;
            let items: Vec<Value> = val
                .get("items")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|ev| {
                    json!({
                        "id": ev.get("id"),
                        "summary": ev.get("summary"),
                        "start": ev.get("start"),
                        "end": ev.get("end"),
                        "location": ev.get("location"),
                        "htmlLink": ev.get("htmlLink"),
                    })
                })
                .collect();
            Ok(json!({ "events": items }))
        }
        "gcal_create_event" => {
            let payload = json!({
                "summary": str_arg(args, "summary")?,
                "description": str_arg_opt(args, "description").unwrap_or(""),
                "start": { "dateTime": str_arg(args, "start")? },
                "end": { "dateTime": str_arg(args, "end")? }
            });
            let resp = client
                .post("https://www.googleapis.com/calendar/v3/calendars/primary/events")
                .bearer_auth(token)
                .json(&payload)
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Google Calendar").await);
            }
            let ev: Value = resp.json().await?;
            Ok(json!({
                "id": ev.get("id"),
                "summary": ev.get("summary"),
                "htmlLink": ev.get("htmlLink"),
            }))
        }

        // ---- Google Drive ----
        "gdrive_search_files" => {
            let page_size = int_arg(args, "page_size", 10, 1, 25);
            let mut url = Url::parse("https://www.googleapis.com/drive/v3/files")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("pageSize", &page_size.to_string());
                q.append_pair("fields", "files(id,name,mimeType,modifiedTime,webViewLink)");
                if let Some(search) = str_arg_opt(args, "query").filter(|s| !s.trim().is_empty()) {
                    let escaped = search.replace('\\', "\\\\").replace('\'', "\\'");
                    q.append_pair("q", &format!("name contains '{escaped}' and trashed = false"));
                } else {
                    q.append_pair("q", "trashed = false");
                }
            }
            let resp = client.get(url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Google Drive").await);
            }
            Ok(resp.json().await?)
        }
        "gdrive_read_file_text" => {
            let file_id = validate_path_id(str_arg(args, "file_id")?)?;
            let meta_url = format!(
                "https://www.googleapis.com/drive/v3/files/{file_id}?fields=id,name,mimeType"
            );
            let meta_resp = client.get(&meta_url).bearer_auth(token).send().await?;
            if !meta_resp.status().is_success() {
                return Err(error_text(meta_resp, "Google Drive").await);
            }
            let meta: Value = meta_resp.json().await?;
            let mime = meta.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
            let content_url = match mime {
                "application/vnd.google-apps.document" => {
                    format!("https://www.googleapis.com/drive/v3/files/{file_id}/export?mimeType=text/plain")
                }
                "application/vnd.google-apps.spreadsheet" => {
                    format!("https://www.googleapis.com/drive/v3/files/{file_id}/export?mimeType=text/csv")
                }
                _ => format!("https://www.googleapis.com/drive/v3/files/{file_id}?alt=media"),
            };
            let content_resp = client.get(&content_url).bearer_auth(token).send().await?;
            if !content_resp.status().is_success() {
                return Err(error_text(content_resp, "Google Drive read").await);
            }
            let text = content_resp.text().await.unwrap_or_default();
            Ok(json!({
                "id": file_id,
                "name": meta.get("name"),
                "mimeType": mime,
                "content": truncate_chars(&text, 6000),
            }))
        }

        // ---- Notion ----
        "notion_search" => {
            let query = str_arg_opt(args, "query").unwrap_or("");
            let resp = client
                .post("https://api.notion.com/v1/search")
                .bearer_auth(token)
                .header("Notion-Version", NOTION_VERSION)
                .json(&json!({ "query": query, "page_size": 15 }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Notion").await);
            }
            let val: Value = resp.json().await?;
            let items: Vec<Value> = val
                .get("results")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|r| {
                    json!({
                        "id": r.get("id"),
                        "object": r.get("object"),
                        "title": extract_notion_title(r),
                        "url": r.get("url"),
                        "last_edited_time": r.get("last_edited_time"),
                    })
                })
                .collect();
            Ok(json!({ "results": items }))
        }
        "notion_get_page" => {
            let page_id = validate_path_id(str_arg(args, "page_id")?)?;
            let blocks_url = format!("https://api.notion.com/v1/blocks/{page_id}/children?page_size=50");
            let resp = client
                .get(&blocks_url)
                .bearer_auth(token)
                .header("Notion-Version", NOTION_VERSION)
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Notion").await);
            }
            let val: Value = resp.json().await?;
            let mut lines = Vec::new();
            for block in val.get("results").and_then(|v| v.as_array()).into_iter().flatten() {
                if let Some(btype) = block.get("type").and_then(|v| v.as_str()) {
                    if let Some(rich) = block.pointer(&format!("/{btype}/rich_text")).and_then(|v| v.as_array()) {
                        let line: String = rich
                            .iter()
                            .filter_map(|t| t.get("plain_text").and_then(|v| v.as_str()))
                            .collect();
                        if !line.is_empty() {
                            lines.push(line);
                        }
                    }
                }
            }
            Ok(json!({
                "page_id": page_id,
                "text": truncate_chars(&lines.join("\n"), 6000),
            }))
        }
        "notion_append_block" => {
            let block_id = validate_path_id(str_arg(args, "block_id")?)?;
            let text = str_arg(args, "text")?;
            let url = format!("https://api.notion.com/v1/blocks/{block_id}/children");
            let resp = client
                .patch(&url)
                .bearer_auth(token)
                .header("Notion-Version", NOTION_VERSION)
                .json(&json!({
                    "children": [{
                        "object": "block",
                        "type": "paragraph",
                        "paragraph": {
                            "rich_text": [{ "type": "text", "text": { "content": text } }]
                        }
                    }]
                }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Notion append").await);
            }
            Ok(json!({ "appended": true, "block_id": block_id }))
        }

        // ---- Linear ----
        "linear_list_issues" => {
            let limit = int_arg(args, "limit", 15, 1, 30);
            let query_str = str_arg_opt(args, "query").unwrap_or("").trim();
            let gql = if query_str.is_empty() {
                json!({
                    "query": "query($first: Int!) { issues(first: $first, orderBy: updatedAt) { nodes { id identifier title state { name } url team { id name } assignee { name } } } }",
                    "variables": { "first": limit }
                })
            } else {
                json!({
                    "query": "query($term: String!, $first: Int!) { searchIssues(term: $term, first: $first) { nodes { id identifier title state { name } url team { id name } assignee { name } } } }",
                    "variables": { "term": query_str, "first": limit }
                })
            };
            let resp = client
                .post("https://api.linear.app/graphql")
                .header("Authorization", linear_auth_header(token))
                .json(&gql)
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Linear").await);
            }
            Ok(resp.json().await?)
        }
        "linear_create_issue" => {
            let gql = json!({
                "query": "mutation($input: IssueCreateInput!) { issueCreate(input: $input) { success issue { id identifier title url } } }",
                "variables": {
                    "input": {
                        "teamId": str_arg(args, "team_id")?,
                        "title": str_arg(args, "title")?,
                        "description": str_arg_opt(args, "description").unwrap_or("")
                    }
                }
            });
            let resp = client
                .post("https://api.linear.app/graphql")
                .header("Authorization", linear_auth_header(token))
                .json(&gql)
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Linear").await);
            }
            Ok(resp.json().await?)
        }

        // ---- Slack ----
        "slack_list_channels" => {
            let limit = int_arg(args, "limit", 20, 1, 50);
            let url = format!("https://slack.com/api/conversations.list?limit={limit}&types=public_channel,private_channel");
            let resp = client.get(&url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Slack").await);
            }
            let val: Value = resp.json().await?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                anyhow::bail!("Slack error: {}", val.get("error").and_then(|v| v.as_str()).unwrap_or("unknown"));
            }
            let channels: Vec<Value> = val
                .get("channels")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|c| {
                    json!({
                        "id": c.get("id"),
                        "name": c.get("name"),
                        "is_private": c.get("is_private"),
                        "topic": c.pointer("/topic/value"),
                    })
                })
                .collect();
            Ok(json!({ "channels": channels }))
        }
        "slack_read_history" => {
            let channel_id = validate_path_id(str_arg(args, "channel_id")?)?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut url = Url::parse("https://slack.com/api/conversations.history")?;
            url.query_pairs_mut()
                .append_pair("channel", &channel_id)
                .append_pair("limit", &limit.to_string());
            let resp = client.get(url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Slack").await);
            }
            let val: Value = resp.json().await?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                anyhow::bail!("Slack error: {}", val.get("error").and_then(|v| v.as_str()).unwrap_or("unknown"));
            }
            let messages: Vec<Value> = val
                .get("messages")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|m| json!({ "user": m.get("user"), "text": m.get("text"), "ts": m.get("ts") }))
                .collect();
            Ok(json!({ "channel_id": channel_id, "messages": messages }))
        }
        "slack_post_message" => {
            let channel = str_arg(args, "channel_id")?;
            let text = str_arg(args, "text")?;
            let resp = client
                .post("https://slack.com/api/chat.postMessage")
                .bearer_auth(token)
                .json(&json!({ "channel": channel, "text": text }))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Slack").await);
            }
            let val: Value = resp.json().await?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                anyhow::bail!("Slack error: {}", val.get("error").and_then(|v| v.as_str()).unwrap_or("unknown"));
            }
            Ok(json!({ "ok": true, "channel": val.get("channel"), "ts": val.get("ts") }))
        }

        other => anyhow::bail!("unknown tool '{other}'"),
    }
}

// ---------------------------------------------------------------------------
// Argument & payload helpers
// ---------------------------------------------------------------------------

fn str_arg<'a>(args: &'a Value, key: &str) -> anyhow::Result<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("missing required string argument '{key}'"))
}

fn str_arg_opt<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

fn int_arg(args: &Value, key: &str, default: i64, min: i64, max: i64) -> i64 {
    args.get(key)
        .and_then(|v| v.as_i64())
        .unwrap_or(default)
        .clamp(min, max)
}

pub fn validate_github_repo(repo: &str) -> anyhow::Result<String> {
    let trimmed = repo.trim();
    let Some((owner, name)) = trimmed.split_once('/') else {
        anyhow::bail!("repo must be in 'owner/name' format");
    };
    if owner.is_empty()
        || name.is_empty()
        || name.contains('/')
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || owner == ".."
        || name == ".."
    {
        anyhow::bail!("invalid GitHub repository identifier '{trimmed}'");
    }
    Ok(format!("{owner}/{name}"))
}

pub fn validate_path_id(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains("..")
        || trimmed.chars().any(char::is_control)
    {
        anyhow::bail!("invalid resource identifier");
    }
    Ok(trimmed.to_string())
}

fn gmail_header(msg: &Value, name: &str) -> Option<String> {
    msg.pointer("/payload/headers")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .find(|h| {
            h.get("name")
                .and_then(|v| v.as_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .and_then(|h| h.get("value").and_then(|v| v.as_str()))
        .map(str::to_string)
}

fn extract_gmail_body(payload: &Value) -> String {
    if let Some(data) = payload.pointer("/body/data").and_then(|v| v.as_str()) {
        if let Ok(bytes) = URL_SAFE_NO_PAD.decode(data.trim().as_bytes()) {
            let text = String::from_utf8_lossy(&bytes).to_string();
            if !text.trim().is_empty() {
                return text;
            }
        }
    }
    if let Some(parts) = payload.get("parts").and_then(|v| v.as_array()) {
        for preferred in ["text/plain", "text/html"] {
            for part in parts {
                if part.get("mimeType").and_then(|v| v.as_str()) == Some(preferred) {
                    let text = extract_gmail_body(part);
                    if !text.trim().is_empty() {
                        return text;
                    }
                }
            }
        }
        for part in parts {
            let text = extract_gmail_body(part);
            if !text.trim().is_empty() {
                return text;
            }
        }
    }
    String::new()
}

fn encode_rfc822_base64url(to: &str, subject: &str, body: &str) -> anyhow::Result<String> {
    if to.contains(['\r', '\n']) || subject.contains(['\r', '\n']) {
        anyhow::bail!("email headers must not contain newlines");
    }
    let msg = format!(
        "To: {to}\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}"
    );
    Ok(URL_SAFE_NO_PAD.encode(msg.as_bytes()))
}

fn extract_notion_title(item: &Value) -> String {
    if let Some(arr) = item.get("title").and_then(|v| v.as_array()) {
        let t: String = arr
            .iter()
            .filter_map(|x| x.get("plain_text").and_then(|v| v.as_str()))
            .collect();
        if !t.is_empty() {
            return t;
        }
    }
    if let Some(props) = item.get("properties").and_then(|v| v.as_object()) {
        for prop in props.values() {
            if prop.get("type").and_then(|v| v.as_str()) == Some("title") {
                if let Some(arr) = prop.get("title").and_then(|v| v.as_array()) {
                    let t: String = arr
                        .iter()
                        .filter_map(|x| x.get("plain_text").and_then(|v| v.as_str()))
                        .collect();
                    if !t.is_empty() {
                        return t;
                    }
                }
            }
        }
    }
    "Untitled".into()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn validates_github_repo_and_rejects_traversal() {
        assert_eq!(validate_github_repo("Klema4/boots").unwrap(), "Klema4/boots");
        assert!(validate_github_repo("owner/../secret").is_err());
        assert!(validate_github_repo("a/b/c").is_err());
        assert!(validate_github_repo("no-slash").is_err());
        assert!(validate_path_id("../etc").is_err());
    }
}
