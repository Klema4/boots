use anyhow::Context;
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    encode_path_segment, int_arg, opt_token, require_base_url, require_secondary, require_token,
    require_username, send_empty, send_json, str_arg, str_arg_opt, truncate_chars, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub const NOTION_VERSION: &str = "2022-06-28";

pub fn linear_auth_header(token: &str) -> String {
    let t = token.trim();
    if t.starts_with("lin_api_") || t.starts_with("Bearer ") {
        t.to_string()
    } else {
        format!("Bearer {t}")
    }
}

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "notion".into(), name: "Notion".into(), category: "Productivity".into(),
            description: "Search your workspace, read pages and wikis, and append new notes.".into(),
            accent_hex: "#e5e5e5".into(), auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true, requires_token: true,
            token_label: "Internal integration token".into(), token_placeholder: "ntn_… or secret_…".into(),
            setup_hint: "Create an internal integration at notion.so/profile/integrations, share the pages you want Boots to access, and paste the token.".into(),
            capabilities: vec!["Search pages & databases".into(), "Read page content".into()],
            write_capabilities: vec!["Append blocks to pages".into()],
            tags: vec!["wiki".into(), "notes".into(), "docs".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "linear".into(), name: "Linear".into(), category: "Productivity".into(),
            description: "Query issues, track sprints and roadmaps, and create new tasks.".into(),
            accent_hex: "#5e6ad2".into(), auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true, requires_token: true,
            token_label: "Personal API key".into(), token_placeholder: "lin_api_…".into(),
            setup_hint: "Generate a Personal API key in Linear → Settings → Account → Security & Access → API.".into(),
            default_scopes: vec!["read".into(), "write".into()],
            capabilities: vec!["List & search issues".into()],
            write_capabilities: vec!["Create issues".into()],
            tags: vec!["issues".into(), "sprints".into(), "tasks".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "jira".into(), name: "Jira".into(), category: "Productivity".into(),
            description: "Search Jira issues with JQL, list projects, inspect tickets, and create issues.".into(),
            accent_hex: "#0052cc".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Atlassian API Token".into(), token_placeholder: "ATATT…".into(),
            requires_base_url: true,
            base_url_label: Some("Jira Site URL".into()),
            base_url_placeholder: Some("https://your-org.atlassian.net".into()),
            requires_username: true,
            username_label: Some("Atlassian Email".into()),
            username_placeholder: Some("you@company.com".into()),
            setup_hint: "Enter your Atlassian Cloud URL, account email, and API token from id.atlassian.com/manage-profile/security/api-tokens.".into(),
            capabilities: vec!["List projects".into(), "Search JQL".into(), "Get issue".into()],
            write_capabilities: vec!["Create issues".into(), "Add comments".into()],
            tags: vec!["atlassian".into(), "issues".into(), "tickets".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "confluence".into(), name: "Confluence".into(), category: "Productivity".into(),
            description: "List Confluence spaces, search wiki pages with CQL, and read page content.".into(),
            accent_hex: "#2684ff".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Atlassian API Token".into(), token_placeholder: "ATATT…".into(),
            requires_base_url: true,
            base_url_label: Some("Confluence Site URL".into()),
            base_url_placeholder: Some("https://your-org.atlassian.net".into()),
            requires_username: true,
            username_label: Some("Atlassian Email".into()),
            username_placeholder: Some("you@company.com".into()),
            setup_hint: "Enter your Atlassian site URL, email, and API token.".into(),
            capabilities: vec!["List spaces".into(), "Search pages (CQL)".into(), "Get page body".into()],
            tags: vec!["atlassian".into(), "wiki".into(), "docs".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "asana".into(), name: "Asana".into(), category: "Productivity".into(),
            description: "Browse workspaces, projects, and tasks, and create new Asana tasks.".into(),
            accent_hex: "#f06a6a".into(), auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true, requires_token: true,
            token_label: "Personal Access Token".into(), token_placeholder: "2/…".into(),
            setup_hint: "Create a PAT in Asana Developer Console → Personal Access Tokens.".into(),
            capabilities: vec!["List workspaces".into(), "List projects & tasks".into()],
            write_capabilities: vec!["Create tasks".into()],
            tags: vec!["tasks".into(), "projects".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "trello".into(), name: "Trello".into(), category: "Productivity".into(),
            description: "List Trello boards, lists, and cards, and create new cards.".into(),
            accent_hex: "#0079bf".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Trello API Key".into(), token_placeholder: "32-char API key".into(),
            requires_secondary_secret: true,
            secondary_secret_label: Some("Trello User Token".into()),
            secondary_secret_placeholder: Some("ATTA…".into()),
            setup_hint: "Get your API Key and generate a Token at https://trello.com/power-ups/admin.".into(),
            capabilities: vec!["List boards".into(), "List lists & cards".into()],
            write_capabilities: vec!["Create cards".into()],
            tags: vec!["kanban".into(), "boards".into(), "atlassian".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "clickup".into(), name: "ClickUp".into(), category: "Productivity".into(),
            description: "Browse ClickUp workspaces, spaces, lists, and tasks, and create tasks.".into(),
            accent_hex: "#7b68ee".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Personal API Token".into(), token_placeholder: "pk_…".into(),
            setup_hint: "Generate a token in ClickUp → Settings → Apps → API Token.".into(),
            capabilities: vec!["List teams & spaces".into(), "List tasks".into()],
            write_capabilities: vec!["Create tasks".into()],
            tags: vec!["tasks".into(), "projects".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "todoist".into(), name: "Todoist".into(), category: "Productivity".into(),
            description: "Read projects and tasks, add new to-dos, and close completed tasks in Todoist.".into(),
            accent_hex: "#e44332".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "API Token".into(), token_placeholder: "Todoist API token".into(),
            setup_hint: "Copy your API token from Todoist → Settings → Integrations → Developer.".into(),
            capabilities: vec!["List projects".into(), "List tasks".into()],
            write_capabilities: vec!["Create tasks".into(), "Close tasks".into()],
            tags: vec!["todo".into(), "tasks".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "airtable".into(), name: "Airtable".into(), category: "Productivity".into(),
            description: "Inspect bases and schemas, query table records, and insert new rows.".into(),
            accent_hex: "#18bfff".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Personal Access Token".into(), token_placeholder: "pat…".into(),
            setup_hint: "Create a PAT at airtable.com/create/tokens with data.records:read and schema.bases:read (add data.records:write if needed).".into(),
            capabilities: vec!["List bases & tables".into(), "List records".into()],
            write_capabilities: vec!["Create records".into()],
            tags: vec!["database".into(), "spreadsheet".into(), "crm".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "monday".into(), name: "Monday.com".into(), category: "Productivity".into(),
            description: "Browse Monday.com boards and items, and create new items via GraphQL API v2.".into(),
            accent_hex: "#ff3d57".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Personal API Token".into(), token_placeholder: "eyJ…".into(),
            setup_hint: "Copy your token from Monday.com → Avatar → Developers → My Access Tokens.".into(),
            capabilities: vec!["List boards".into(), "List items".into()],
            write_capabilities: vec!["Create items".into()],
            tags: vec!["boards".into(), "projects".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "shortcut".into(), name: "Shortcut".into(), category: "Productivity".into(),
            description: "Search engineering stories, view workflows, and create stories in Shortcut.".into(),
            accent_hex: "#58a6ff".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "API Token".into(), token_placeholder: "Shortcut API token".into(),
            setup_hint: "Generate an API token in Shortcut → Settings → API Tokens.".into(),
            capabilities: vec!["Search stories".into(), "List workflows".into()],
            write_capabilities: vec!["Create stories".into()],
            tags: vec!["issues".into(), "agile".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "coda".into(), name: "Coda".into(), category: "Productivity".into(),
            description: "Browse Coda docs, pages, tables, and rows.".into(),
            accent_hex: "#f46a54".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Coda API Token".into(), token_placeholder: "Token from Account Settings".into(),
            setup_hint: "Generate an API token in Coda → Account Settings → API settings.".into(),
            capabilities: vec!["List docs".into(), "List tables & rows".into()],
            tags: vec!["docs".into(), "tables".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "notion" => vec![
            make_tool("notion_search", "Search pages and databases shared with the Notion integration.", json!({ "type": "object", "properties": { "query": { "type": "string" } } }), false),
            make_tool("notion_get_page", "Fetch a Notion page's text content from its top blocks.", json!({ "type": "object", "required": ["page_id"], "properties": { "page_id": { "type": "string" } } }), false),
            make_tool("notion_append_block", "Append a paragraph block to a Notion page or block ID.", json!({ "type": "object", "required": ["block_id", "text"], "properties": { "block_id": { "type": "string" }, "text": { "type": "string" } } }), true),
        ],
        "linear" => vec![
            make_tool("linear_list_issues", "List or search Linear issues.", json!({ "type": "object", "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("linear_create_issue", "Create a new Linear issue in a team.", json!({ "type": "object", "required": ["team_id", "title"], "properties": { "team_id": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" } } }), true),
        ],
        "jira" => vec![
            make_tool("jira_list_projects", "List Jira projects visible to the account.", json!({ "type": "object", "properties": {} }), false),
            make_tool("jira_search_issues", "Search Jira issues with a JQL query (e.g. 'project = APP ORDER BY updated DESC').", json!({ "type": "object", "required": ["jql"], "properties": { "jql": { "type": "string" }, "max_results": { "type": "integer" } } }), false),
            make_tool("jira_get_issue", "Get details of a single Jira issue key (e.g. 'APP-123').", json!({ "type": "object", "required": ["issue_key"], "properties": { "issue_key": { "type": "string" } } }), false),
            make_tool("jira_create_issue", "Create a new Jira issue in a project.", json!({ "type": "object", "required": ["project_key", "summary"], "properties": { "project_key": { "type": "string" }, "summary": { "type": "string" }, "issue_type": { "type": "string", "description": "Default 'Task'" }, "description": { "type": "string" } } }), true),
            make_tool("jira_add_comment", "Add a comment to a Jira issue key.", json!({ "type": "object", "required": ["issue_key", "body"], "properties": { "issue_key": { "type": "string" }, "body": { "type": "string" } } }), true),
        ],
        "confluence" => vec![
            make_tool("confluence_list_spaces", "List Confluence spaces.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("confluence_search", "Search Confluence content using CQL (e.g. 'text ~ \"roadmap\"').", json!({ "type": "object", "required": ["cql"], "properties": { "cql": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("confluence_get_page", "Get a Confluence page title and body by page ID.", json!({ "type": "object", "required": ["page_id"], "properties": { "page_id": { "type": "string" } } }), false),
        ],
        "asana" => vec![
            make_tool("asana_list_workspaces", "List Asana workspaces.", json!({ "type": "object", "properties": {} }), false),
            make_tool("asana_list_projects", "List projects in an Asana workspace.", json!({ "type": "object", "required": ["workspace_gid"], "properties": { "workspace_gid": { "type": "string" } } }), false),
            make_tool("asana_list_tasks", "List tasks inside an Asana project.", json!({ "type": "object", "required": ["project_gid"], "properties": { "project_gid": { "type": "string" } } }), false),
            make_tool("asana_create_task", "Create a new task in Asana.", json!({ "type": "object", "required": ["name", "workspace_gid"], "properties": { "name": { "type": "string" }, "workspace_gid": { "type": "string" }, "project_gid": { "type": "string" }, "notes": { "type": "string" } } }), true),
        ],
        "trello" => vec![
            make_tool("trello_list_boards", "List the user's open Trello boards.", json!({ "type": "object", "properties": {} }), false),
            make_tool("trello_list_lists", "List lists on a Trello board ID.", json!({ "type": "object", "required": ["board_id"], "properties": { "board_id": { "type": "string" } } }), false),
            make_tool("trello_list_cards", "List cards on a Trello board ID.", json!({ "type": "object", "required": ["board_id"], "properties": { "board_id": { "type": "string" } } }), false),
            make_tool("trello_create_card", "Create a card in a Trello list ID.", json!({ "type": "object", "required": ["id_list", "name"], "properties": { "id_list": { "type": "string" }, "name": { "type": "string" }, "desc": { "type": "string" } } }), true),
        ],
        "clickup" => vec![
            make_tool("clickup_list_teams", "List ClickUp workspaces/teams.", json!({ "type": "object", "properties": {} }), false),
            make_tool("clickup_list_spaces", "List spaces inside a ClickUp team ID.", json!({ "type": "object", "required": ["team_id"], "properties": { "team_id": { "type": "string" } } }), false),
            make_tool("clickup_list_tasks", "List tasks in a ClickUp list ID.", json!({ "type": "object", "required": ["list_id"], "properties": { "list_id": { "type": "string" } } }), false),
            make_tool("clickup_create_task", "Create a task in a ClickUp list ID.", json!({ "type": "object", "required": ["list_id", "name"], "properties": { "list_id": { "type": "string" }, "name": { "type": "string" }, "description": { "type": "string" } } }), true),
        ],
        "todoist" => vec![
            make_tool("todoist_list_projects", "List Todoist projects.", json!({ "type": "object", "properties": {} }), false),
            make_tool("todoist_list_tasks", "List active Todoist tasks (optionally filtered by project_id).", json!({ "type": "object", "properties": { "project_id": { "type": "string" } } }), false),
            make_tool("todoist_create_task", "Create a new task in Todoist.", json!({ "type": "object", "required": ["content"], "properties": { "content": { "type": "string" }, "project_id": { "type": "string" }, "due_string": { "type": "string" }, "description": { "type": "string" } } }), true),
            make_tool("todoist_close_task", "Mark a Todoist task as completed.", json!({ "type": "object", "required": ["task_id"], "properties": { "task_id": { "type": "string" } } }), true),
        ],
        "airtable" => vec![
            make_tool("airtable_list_bases", "List accessible Airtable bases.", json!({ "type": "object", "properties": {} }), false),
            make_tool("airtable_get_schema", "List tables and fields inside an Airtable base ID.", json!({ "type": "object", "required": ["base_id"], "properties": { "base_id": { "type": "string" } } }), false),
            make_tool("airtable_list_records", "List records from an Airtable table.", json!({ "type": "object", "required": ["base_id", "table"], "properties": { "base_id": { "type": "string" }, "table": { "type": "string" }, "max_records": { "type": "integer" } } }), false),
            make_tool("airtable_create_record", "Create a record in an Airtable table.", json!({ "type": "object", "required": ["base_id", "table", "fields"], "properties": { "base_id": { "type": "string" }, "table": { "type": "string" }, "fields": { "type": "object" } } }), true),
        ],
        "monday" => vec![
            make_tool("monday_list_boards", "List Monday.com boards.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("monday_list_items", "List items inside a Monday.com board ID.", json!({ "type": "object", "required": ["board_id"], "properties": { "board_id": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("monday_create_item", "Create an item on a Monday.com board ID.", json!({ "type": "object", "required": ["board_id", "item_name"], "properties": { "board_id": { "type": "string" }, "item_name": { "type": "string" } } }), true),
        ],
        "shortcut" => vec![
            make_tool("shortcut_search_stories", "Search Shortcut stories.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("shortcut_list_workflows", "List Shortcut workflows and states.", json!({ "type": "object", "properties": {} }), false),
            make_tool("shortcut_create_story", "Create a Shortcut story.", json!({ "type": "object", "required": ["name", "workflow_state_id"], "properties": { "name": { "type": "string" }, "workflow_state_id": { "type": "integer" }, "description": { "type": "string" } } }), true),
        ],
        "coda" => vec![
            make_tool("coda_list_docs", "List Coda docs accessible to the token.", json!({ "type": "object", "properties": { "query": { "type": "string" } } }), false),
            make_tool("coda_list_tables", "List tables inside a Coda doc ID.", json!({ "type": "object", "required": ["doc_id"], "properties": { "doc_id": { "type": "string" } } }), false),
            make_tool("coda_list_rows", "List rows from a Coda table.", json!({ "type": "object", "required": ["doc_id", "table_id"], "properties": { "doc_id": { "type": "string" }, "table_id": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        _ => return None,
    })
}

pub async fn verify(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> Option<anyhow::Result<VerificationOutcome>> {
    let next_config = config.clone();
    let res = match provider {
        "notion" => async {
            let token = require_token(secrets, "Notion")?;
            let body = send_json(client.get("https://api.notion.com/v1/users/me").bearer_auth(token).header("Notion-Version", NOTION_VERSION), "Notion").await?;
            let name = body.pointer("/bot/workspace_name").and_then(|v| v.as_str()).or_else(|| body.get("name").and_then(|v| v.as_str())).unwrap_or("Notion workspace");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "linear" => async {
            let token = require_token(secrets, "Linear")?;
            let body = send_json(client.post("https://api.linear.app/graphql").header("Authorization", linear_auth_header(token)).json(&json!({ "query": "{ viewer { name email } organization { name } }" })), "Linear").await?;
            if let Some(msg) = body.pointer("/errors/0/message").and_then(|v| v.as_str()) { anyhow::bail!("Linear error: {msg}"); }
            let org = body.pointer("/data/organization/name").and_then(|v| v.as_str());
            let viewer = body.pointer("/data/viewer/email").or_else(|| body.pointer("/data/viewer/name")).and_then(|v| v.as_str());
            let label = match (org, viewer) { (Some(o), Some(v)) => format!("{o} · {v}"), (Some(o), None) => o.into(), (None, Some(v)) => v.into(), _ => "Linear workspace".into() };
            Ok(VerificationOutcome { account_label: label, config: next_config })
        }.await,
        "jira" => async {
            let base = require_base_url(config, "Jira site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = require_token(secrets, "Jira")?;
            let body = send_json(client.get(format!("{base}/rest/api/3/myself")).basic_auth(user, Some(token)), "Jira").await?;
            let label = body.get("displayName").or_else(|| body.get("emailAddress")).and_then(|v| v.as_str()).unwrap_or("Jira account");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }.await,
        "confluence" => async {
            let base = require_base_url(config, "Confluence site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = require_token(secrets, "Confluence")?;
            let body = send_json(client.get(format!("{base}/wiki/rest/api/space?limit=1")).basic_auth(user, Some(token)), "Confluence").await?;
            let _ = body.get("results");
            Ok(VerificationOutcome { account_label: format!("{user} · Confluence"), config: next_config })
        }.await,
        "asana" => async {
            let token = require_token(secrets, "Asana")?;
            let body = send_json(client.get("https://app.asana.com/api/1.0/users/me").bearer_auth(token), "Asana").await?;
            let label = body.pointer("/data/email").or_else(|| body.pointer("/data/name")).and_then(|v| v.as_str()).unwrap_or("Asana user");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }.await,
        "trello" => async {
            let key = require_token(secrets, "Trello API key")?;
            let tok = require_secondary(secrets, "Trello user token")?;
            let body = send_json(client.get(format!("https://api.trello.com/1/members/me?key={key}&token={tok}")), "Trello").await?;
            let label = body.get("username").and_then(|v| v.as_str()).unwrap_or("trello");
            Ok(VerificationOutcome { account_label: format!("@{label}"), config: next_config })
        }.await,
        "clickup" => async {
            let token = require_token(secrets, "ClickUp")?;
            let body = send_json(client.get("https://api.clickup.com/api/v2/user").header("Authorization", token), "ClickUp").await?;
            let label = body.pointer("/user/email").or_else(|| body.pointer("/user/username")).and_then(|v| v.as_str()).unwrap_or("ClickUp user");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }.await,
        "todoist" => async {
            let token = require_token(secrets, "Todoist")?;
            let body = send_json(client.get("https://api.todoist.com/rest/v2/projects").bearer_auth(token), "Todoist").await?;
            let count = body.as_array().map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} projects"), config: next_config })
        }.await,
        "airtable" => async {
            let token = require_token(secrets, "Airtable")?;
            let body = send_json(client.get("https://api.airtable.com/v0/meta/whoami").bearer_auth(token), "Airtable").await?;
            let label = body.get("email").or_else(|| body.get("id")).and_then(|v| v.as_str()).unwrap_or("Airtable");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }.await,
        "monday" => async {
            let token = require_token(secrets, "Monday.com")?;
            let body = send_json(client.post("https://api.monday.com/v2").header("Authorization", token).json(&json!({ "query": "{ me { name email } }" })), "Monday.com").await?;
            let label = body.pointer("/data/me/email").or_else(|| body.pointer("/data/me/name")).and_then(|v| v.as_str()).unwrap_or("Monday.com");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }.await,
        "shortcut" => async {
            let token = require_token(secrets, "Shortcut")?;
            let body = send_json(client.get("https://api.app.shortcut.com/api/v3/member").header("Shortcut-Token", token), "Shortcut").await?;
            let label = body.pointer("/profile/mention_name").and_then(|v| v.as_str()).unwrap_or("shortcut");
            Ok(VerificationOutcome { account_label: format!("@{label}"), config: next_config })
        }.await,
        "coda" => async {
            let token = require_token(secrets, "Coda")?;
            let body = send_json(client.get("https://coda.io/apis/v1/whoami").bearer_auth(token), "Coda").await?;
            let label = body.get("loginId").or_else(|| body.get("name")).and_then(|v| v.as_str()).unwrap_or("Coda");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }.await,
        _ => return None,
    };
    Some(res)
}

pub async fn execute(
    client: &Client,
    _provider: &str,
    tool_name: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    args: &Value,
) -> Option<anyhow::Result<Value>> {
    let token = opt_token(secrets);
    let res = match tool_name {
        "notion_search" => async {
            let token = token.context("Notion token missing")?;
            let query = str_arg_opt(args, "query").unwrap_or("");
            let val = send_json(client.post("https://api.notion.com/v1/search").bearer_auth(token).header("Notion-Version", NOTION_VERSION).json(&json!({ "query": query, "page_size": 15 })), "Notion").await?;
            let items: Vec<Value> = val.get("results").and_then(|v| v.as_array()).into_iter().flatten().map(|r| json!({
                "id": r.get("id"), "object": r.get("object"), "title": extract_notion_title(r),
                "url": r.get("url"), "last_edited_time": r.get("last_edited_time"),
            })).collect();
            Ok(json!({ "results": items }))
        }.await,
        "notion_get_page" => async {
            let token = token.context("Notion token missing")?;
            let page_id = validate_path_id(str_arg(args, "page_id")?)?;
            let url = format!("https://api.notion.com/v1/blocks/{page_id}/children?page_size=50");
            let val = send_json(client.get(&url).bearer_auth(token).header("Notion-Version", NOTION_VERSION), "Notion").await?;
            let mut lines = Vec::new();
            for block in val.get("results").and_then(|v| v.as_array()).into_iter().flatten() {
                if let Some(btype) = block.get("type").and_then(|v| v.as_str()) {
                    if let Some(rich) = block.pointer(&format!("/{btype}/rich_text")).and_then(|v| v.as_array()) {
                        let line: String = rich.iter().filter_map(|t| t.get("plain_text").and_then(|v| v.as_str())).collect();
                        if !line.is_empty() { lines.push(line); }
                    }
                }
            }
            Ok(json!({ "page_id": page_id, "text": truncate_chars(&lines.join("\n"), 6000) }))
        }.await,
        "notion_append_block" => async {
            let token = token.context("Notion token missing")?;
            let block_id = validate_path_id(str_arg(args, "block_id")?)?;
            let url = format!("https://api.notion.com/v1/blocks/{block_id}/children");
            send_json(client.patch(&url).bearer_auth(token).header("Notion-Version", NOTION_VERSION).json(&json!({
                "children": [{ "object": "block", "type": "paragraph", "paragraph": { "rich_text": [{ "type": "text", "text": { "content": str_arg(args, "text")? } }] } }]
            })), "Notion append").await?;
            Ok(json!({ "appended": true, "block_id": block_id }))
        }.await,
        "linear_list_issues" => async {
            let token = token.context("Linear token missing")?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let query_str = str_arg_opt(args, "query").unwrap_or("").trim();
            let gql = if query_str.is_empty() {
                json!({ "query": "query($first: Int!) { issues(first: $first, orderBy: updatedAt) { nodes { id identifier title state { name } url team { id name } assignee { name } } } }", "variables": { "first": limit } })
            } else {
                json!({ "query": "query($term: String!, $first: Int!) { searchIssues(term: $term, first: $first) { nodes { id identifier title state { name } url team { id name } assignee { name } } } }", "variables": { "term": query_str, "first": limit } })
            };
            send_json(client.post("https://api.linear.app/graphql").header("Authorization", linear_auth_header(token)).json(&gql), "Linear").await
        }.await,
        "linear_create_issue" => async {
            let token = token.context("Linear token missing")?;
            let gql = json!({
                "query": "mutation($input: IssueCreateInput!) { issueCreate(input: $input) { success issue { id identifier title url } } }",
                "variables": { "input": { "teamId": str_arg(args, "team_id")?, "title": str_arg(args, "title")?, "description": str_arg_opt(args, "description").unwrap_or("") } }
            });
            send_json(client.post("https://api.linear.app/graphql").header("Authorization", linear_auth_header(token)).json(&gql), "Linear").await
        }.await,
        "jira_list_projects" => async {
            let base = require_base_url(config, "Jira site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Jira token missing")?;
            send_json(client.get(format!("{base}/rest/api/3/project/search?maxResults=30")).basic_auth(user, Some(token)), "Jira").await
        }.await,
        "jira_search_issues" => async {
            let base = require_base_url(config, "Jira site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Jira token missing")?;
            let max = int_arg(args, "max_results", 15, 1, 30);
            send_json(
                client.post(format!("{base}/rest/api/3/search/jql")).basic_auth(user, Some(token))
                    .json(&json!({ "jql": str_arg(args, "jql")?, "maxResults": max, "fields": ["summary", "status", "assignee", "priority", "updated"] })),
                "Jira",
            ).await
        }.await,
        "jira_get_issue" => async {
            let base = require_base_url(config, "Jira site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Jira token missing")?;
            let key = validate_path_id(str_arg(args, "issue_key")?)?;
            send_json(client.get(format!("{base}/rest/api/3/issue/{key}")).basic_auth(user, Some(token)), "Jira").await
        }.await,
        "jira_create_issue" => async {
            let base = require_base_url(config, "Jira site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Jira token missing")?;
            let itype = str_arg_opt(args, "issue_type").unwrap_or("Task");
            let desc = str_arg_opt(args, "description").unwrap_or("");
            send_json(
                client.post(format!("{base}/rest/api/3/issue")).basic_auth(user, Some(token)).json(&json!({
                    "fields": {
                        "project": { "key": str_arg(args, "project_key")? },
                        "summary": str_arg(args, "summary")?,
                        "issuetype": { "name": itype },
                        "description": { "type": "doc", "version": 1, "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": desc }] }] }
                    }
                })),
                "Jira",
            ).await
        }.await,
        "jira_add_comment" => async {
            let base = require_base_url(config, "Jira site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Jira token missing")?;
            let key = validate_path_id(str_arg(args, "issue_key")?)?;
            send_json(
                client.post(format!("{base}/rest/api/3/issue/{key}/comment")).basic_auth(user, Some(token)).json(&json!({
                    "body": { "type": "doc", "version": 1, "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": str_arg(args, "body")? }] }] }
                })),
                "Jira",
            ).await
        }.await,
        "confluence_list_spaces" => async {
            let base = require_base_url(config, "Confluence site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Confluence token missing")?;
            let limit = int_arg(args, "limit", 20, 1, 50);
            send_json(client.get(format!("{base}/wiki/rest/api/space?limit={limit}")).basic_auth(user, Some(token)), "Confluence").await
        }.await,
        "confluence_search" => async {
            let base = require_base_url(config, "Confluence site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Confluence token missing")?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut url = Url::parse(&format!("{base}/wiki/rest/api/content/search"))?;
            url.query_pairs_mut().append_pair("cql", str_arg(args, "cql")?).append_pair("limit", &limit.to_string());
            send_json(client.get(url).basic_auth(user, Some(token)), "Confluence").await
        }.await,
        "confluence_get_page" => async {
            let base = require_base_url(config, "Confluence site")?;
            let user = require_username(config, "Atlassian email")?;
            let token = token.context("Confluence token missing")?;
            let id = validate_path_id(str_arg(args, "page_id")?)?;
            let val = send_json(client.get(format!("{base}/wiki/rest/api/content/{id}?expand=body.storage")).basic_auth(user, Some(token)), "Confluence").await?;
            let html = val.pointer("/body/storage/value").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!({ "id": id, "title": val.get("title"), "text": truncate_chars(&crate::connectors::http::strip_html_tags(html), 6000) }))
        }.await,
        "asana_list_workspaces" => async {
            send_json(client.get("https://app.asana.com/api/1.0/workspaces").bearer_auth(token.context("Asana token missing")?), "Asana").await
        }.await,
        "asana_list_projects" => async {
            let ws = validate_path_id(str_arg(args, "workspace_gid")?)?;
            send_json(client.get(format!("https://app.asana.com/api/1.0/projects?workspace={ws}&limit=30")).bearer_auth(token.context("Asana token missing")?), "Asana").await
        }.await,
        "asana_list_tasks" => async {
            let proj = validate_path_id(str_arg(args, "project_gid")?)?;
            send_json(client.get(format!("https://app.asana.com/api/1.0/projects/{proj}/tasks?opt_fields=name,completed,due_on,assignee.name&limit=30")).bearer_auth(token.context("Asana token missing")?), "Asana").await
        }.await,
        "asana_create_task" => async {
            let mut data = json!({ "name": str_arg(args, "name")?, "workspace": str_arg(args, "workspace_gid")? });
            if let Some(p) = str_arg_opt(args, "project_gid").filter(|s| !s.trim().is_empty()) { data["projects"] = json!([p]); }
            if let Some(n) = str_arg_opt(args, "notes").filter(|s| !s.trim().is_empty()) { data["notes"] = json!(n); }
            send_json(client.post("https://app.asana.com/api/1.0/tasks").bearer_auth(token.context("Asana token missing")?).json(&json!({ "data": data })), "Asana").await
        }.await,
        "trello_list_boards" => async {
            let key = require_token(secrets, "Trello API key")?;
            let tok = require_secondary(secrets, "Trello user token")?;
            send_json(client.get(format!("https://api.trello.com/1/members/me/boards?fields=name,url,closed&key={key}&token={tok}")), "Trello").await
        }.await,
        "trello_list_lists" => async {
            let key = require_token(secrets, "Trello API key")?;
            let tok = require_secondary(secrets, "Trello user token")?;
            let id = validate_path_id(str_arg(args, "board_id")?)?;
            send_json(client.get(format!("https://api.trello.com/1/boards/{id}/lists?key={key}&token={tok}")), "Trello").await
        }.await,
        "trello_list_cards" => async {
            let key = require_token(secrets, "Trello API key")?;
            let tok = require_secondary(secrets, "Trello user token")?;
            let id = validate_path_id(str_arg(args, "board_id")?)?;
            send_json(client.get(format!("https://api.trello.com/1/boards/{id}/cards?fields=name,desc,idList,due,shortUrl&key={key}&token={tok}")), "Trello").await
        }.await,
        "trello_create_card" => async {
            let key = require_token(secrets, "Trello API key")?;
            let tok = require_secondary(secrets, "Trello user token")?;
            send_json(client.post("https://api.trello.com/1/cards").query(&[("key", key), ("token", tok), ("idList", str_arg(args, "id_list")?), ("name", str_arg(args, "name")?), ("desc", str_arg_opt(args, "desc").unwrap_or(""))]), "Trello").await
        }.await,
        "clickup_list_teams" => async {
            send_json(client.get("https://api.clickup.com/api/v2/team").header("Authorization", token.context("ClickUp token missing")?), "ClickUp").await
        }.await,
        "clickup_list_spaces" => async {
            let id = validate_path_id(str_arg(args, "team_id")?)?;
            send_json(client.get(format!("https://api.clickup.com/api/v2/team/{id}/space")).header("Authorization", token.context("ClickUp token missing")?), "ClickUp").await
        }.await,
        "clickup_list_tasks" => async {
            let id = validate_path_id(str_arg(args, "list_id")?)?;
            send_json(client.get(format!("https://api.clickup.com/api/v2/list/{id}/task")).header("Authorization", token.context("ClickUp token missing")?), "ClickUp").await
        }.await,
        "clickup_create_task" => async {
            let id = validate_path_id(str_arg(args, "list_id")?)?;
            send_json(client.post(format!("https://api.clickup.com/api/v2/list/{id}/task")).header("Authorization", token.context("ClickUp token missing")?).json(&json!({ "name": str_arg(args, "name")?, "description": str_arg_opt(args, "description").unwrap_or("") })), "ClickUp").await
        }.await,
        "todoist_list_projects" => async {
            send_json(client.get("https://api.todoist.com/rest/v2/projects").bearer_auth(token.context("Todoist token missing")?), "Todoist").await
        }.await,
        "todoist_list_tasks" => async {
            let mut url = Url::parse("https://api.todoist.com/rest/v2/tasks")?;
            if let Some(pid) = str_arg_opt(args, "project_id").filter(|s| !s.trim().is_empty()) {
                url.query_pairs_mut().append_pair("project_id", pid);
            }
            send_json(client.get(url).bearer_auth(token.context("Todoist token missing")?), "Todoist").await
        }.await,
        "todoist_create_task" => async {
            let mut body = json!({ "content": str_arg(args, "content")? });
            if let Some(p) = str_arg_opt(args, "project_id").filter(|s| !s.trim().is_empty()) { body["project_id"] = json!(p); }
            if let Some(d) = str_arg_opt(args, "due_string").filter(|s| !s.trim().is_empty()) { body["due_string"] = json!(d); }
            if let Some(desc) = str_arg_opt(args, "description").filter(|s| !s.trim().is_empty()) { body["description"] = json!(desc); }
            send_json(client.post("https://api.todoist.com/rest/v2/tasks").bearer_auth(token.context("Todoist token missing")?).json(&body), "Todoist").await
        }.await,
        "todoist_close_task" => async {
            let id = validate_path_id(str_arg(args, "task_id")?)?;
            send_empty(client.post(format!("https://api.todoist.com/rest/v2/tasks/{id}/close")).bearer_auth(token.context("Todoist token missing")?), "Todoist").await?;
            Ok(json!({ "closed": true, "task_id": id }))
        }.await,
        "airtable_list_bases" => async {
            send_json(client.get("https://api.airtable.com/v0/meta/bases").bearer_auth(token.context("Airtable token missing")?), "Airtable").await
        }.await,
        "airtable_get_schema" => async {
            let base = validate_path_id(str_arg(args, "base_id")?)?;
            send_json(client.get(format!("https://api.airtable.com/v0/meta/bases/{base}/tables")).bearer_auth(token.context("Airtable token missing")?), "Airtable").await
        }.await,
        "airtable_list_records" => async {
            let base = validate_path_id(str_arg(args, "base_id")?)?;
            let table = encode_path_segment(str_arg(args, "table")?);
            let max = int_arg(args, "max_records", 20, 1, 50);
            send_json(client.get(format!("https://api.airtable.com/v0/{base}/{table}?maxRecords={max}")).bearer_auth(token.context("Airtable token missing")?), "Airtable").await
        }.await,
        "airtable_create_record" => async {
            let base = validate_path_id(str_arg(args, "base_id")?)?;
            let table = encode_path_segment(str_arg(args, "table")?);
            let fields = args.get("fields").cloned().unwrap_or_else(|| json!({}));
            send_json(client.post(format!("https://api.airtable.com/v0/{base}/{table}")).bearer_auth(token.context("Airtable token missing")?).json(&json!({ "fields": fields })), "Airtable").await
        }.await,
        "monday_list_boards" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            send_json(client.post("https://api.monday.com/v2").header("Authorization", token.context("Monday token missing")?).json(&json!({ "query": format!("{{ boards(limit: {limit}) {{ id name state }} }}") })), "Monday.com").await
        }.await,
        "monday_list_items" => async {
            let bid = args.get("board_id").and_then(|v| v.as_str()).filter(|s| s.bytes().all(|b| b.is_ascii_digit())).context("numeric board_id required")?;
            let limit = int_arg(args, "limit", 20, 1, 50);
            send_json(client.post("https://api.monday.com/v2").header("Authorization", token.context("Monday token missing")?).json(&json!({ "query": format!("{{ boards(ids: [{bid}]) {{ items_page(limit: {limit}) {{ items {{ id name state }} }} }} }}") })), "Monday.com").await
        }.await,
        "monday_create_item" => async {
            let bid = args.get("board_id").and_then(|v| v.as_str()).filter(|s| s.bytes().all(|b| b.is_ascii_digit())).context("numeric board_id required")?;
            let name = str_arg(args, "item_name")?;
            send_json(client.post("https://api.monday.com/v2").header("Authorization", token.context("Monday token missing")?).json(&json!({
                "query": "mutation($boardId: ID!, $name: String!) { create_item(board_id: $boardId, item_name: $name) { id name } }",
                "variables": { "boardId": bid, "name": name }
            })), "Monday.com").await
        }.await,
        "shortcut_search_stories" => async {
            let mut url = Url::parse("https://api.app.shortcut.com/api/v3/search/stories")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?).append_pair("page_size", "20");
            send_json(client.get(url).header("Shortcut-Token", token.context("Shortcut token missing")?), "Shortcut").await
        }.await,
        "shortcut_list_workflows" => async {
            send_json(client.get("https://api.app.shortcut.com/api/v3/workflows").header("Shortcut-Token", token.context("Shortcut token missing")?), "Shortcut").await
        }.await,
        "shortcut_create_story" => async {
            let wf = args.get("workflow_state_id").and_then(|v| v.as_i64()).context("workflow_state_id required")?;
            send_json(client.post("https://api.app.shortcut.com/api/v3/stories").header("Shortcut-Token", token.context("Shortcut token missing")?).json(&json!({ "name": str_arg(args, "name")?, "workflow_state_id": wf, "description": str_arg_opt(args, "description").unwrap_or("") })), "Shortcut").await
        }.await,
        "coda_list_docs" => async {
            let mut url = Url::parse("https://coda.io/apis/v1/docs")?;
            if let Some(q) = str_arg_opt(args, "query").filter(|s| !s.trim().is_empty()) { url.query_pairs_mut().append_pair("query", q); }
            send_json(client.get(url).bearer_auth(token.context("Coda token missing")?), "Coda").await
        }.await,
        "coda_list_tables" => async {
            let doc = validate_path_id(str_arg(args, "doc_id")?)?;
            send_json(client.get(format!("https://coda.io/apis/v1/docs/{doc}/tables")).bearer_auth(token.context("Coda token missing")?), "Coda").await
        }.await,
        "coda_list_rows" => async {
            let doc = validate_path_id(str_arg(args, "doc_id")?)?;
            let table = validate_path_id(str_arg(args, "table_id")?)?;
            let limit = int_arg(args, "limit", 25, 1, 50);
            send_json(client.get(format!("https://coda.io/apis/v1/docs/{doc}/tables/{table}/rows?limit={limit}")).bearer_auth(token.context("Coda token missing")?), "Coda").await
        }.await,
        _ => return None,
    };
    Some(res)
}

fn extract_notion_title(item: &Value) -> String {
    if let Some(arr) = item.get("title").and_then(|v| v.as_array()) {
        let t: String = arr.iter().filter_map(|x| x.get("plain_text").and_then(|v| v.as_str())).collect();
        if !t.is_empty() { return t; }
    }
    if let Some(props) = item.get("properties").and_then(|v| v.as_object()) {
        for prop in props.values() {
            if prop.get("type").and_then(|v| v.as_str()) == Some("title") {
                if let Some(arr) = prop.get("title").and_then(|v| v.as_array()) {
                    let t: String = arr.iter().filter_map(|x| x.get("plain_text").and_then(|v| v.as_str())).collect();
                    if !t.is_empty() { return t; }
                }
            }
        }
    }
    "Untitled".into()
}
