use anyhow::Context;
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    error_text, int_arg, opt_token, require_token, send_empty, send_json, str_arg, str_arg_opt,
    truncate_chars, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "outlook".into(),
            name: "Outlook".into(),
            category: "Email".into(),
            description: "Microsoft 365 & Outlook mail: search inbox, read threads, draft, and send.".into(),
            accent_hex: "#0078d4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Microsoft Graph access token".into(),
            token_placeholder: "eyJ0eXAiOiJKV1Qi…".into(),
            setup_hint: "Connect via Microsoft Entra OAuth 2.0 (Mail.Read / Mail.Send) or paste a Graph API access token. Optional tenant ID defaults to 'common'.".into(),
            default_scopes: vec!["offline_access".into(), "User.Read".into(), "Mail.Read".into(), "Mail.ReadWrite".into(), "Mail.Send".into()],
            capabilities: vec!["Search Outlook mail".into(), "Read messages".into()],
            write_capabilities: vec!["Create drafts".into(), "Send emails".into()],
            tags: vec!["microsoft".into(), "email".into(), "m365".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "outlook_calendar".into(),
            name: "Outlook Calendar".into(),
            category: "Productivity".into(),
            description: "View Microsoft 365 / Outlook calendar events and schedule new meetings.".into(),
            accent_hex: "#0078d4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Microsoft Graph access token".into(),
            token_placeholder: "eyJ0eXAiOiJKV1Qi…".into(),
            setup_hint: "Connect via Microsoft Entra OAuth 2.0 (Calendars.Read / Calendars.ReadWrite) or paste a Graph token.".into(),
            default_scopes: vec!["offline_access".into(), "User.Read".into(), "Calendars.Read".into(), "Calendars.ReadWrite".into()],
            capabilities: vec!["List events".into()],
            write_capabilities: vec!["Create events".into()],
            tags: vec!["microsoft".into(), "calendar".into(), "m365".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "onedrive".into(),
            name: "OneDrive".into(),
            category: "Productivity".into(),
            description: "Browse and search files stored in Microsoft OneDrive.".into(),
            accent_hex: "#0364b8".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: false,
            allow_multiple: false,
            requires_token: true,
            token_label: "Microsoft Graph access token".into(),
            token_placeholder: "eyJ0eXAiOiJKV1Qi…".into(),
            setup_hint: "Connect via Microsoft Entra OAuth 2.0 (Files.Read) or paste a Graph token.".into(),
            default_scopes: vec!["offline_access".into(), "User.Read".into(), "Files.Read".into()],
            capabilities: vec!["List root files".into(), "Search OneDrive".into()],
            write_capabilities: vec![],
            tags: vec!["microsoft".into(), "storage".into(), "files".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "microsoft_todo".into(),
            name: "Microsoft To Do".into(),
            category: "Productivity".into(),
            description: "List task lists, view tasks, and add items in Microsoft To Do.".into(),
            accent_hex: "#2564cf".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Microsoft Graph access token".into(),
            token_placeholder: "eyJ0eXAiOiJKV1Qi…".into(),
            setup_hint: "Connect via Microsoft Entra OAuth 2.0 (Tasks.ReadWrite) or paste a Graph token.".into(),
            default_scopes: vec!["offline_access".into(), "User.Read".into(), "Tasks.ReadWrite".into()],
            capabilities: vec!["List task lists".into(), "List tasks".into()],
            write_capabilities: vec!["Create tasks".into()],
            tags: vec!["microsoft".into(), "todo".into(), "tasks".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "outlook" => vec![
            make_tool(
                "outlook_search_messages",
                "List or search Outlook/Microsoft 365 emails.",
                json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Optional search text" },
                        "top": { "type": "integer", "description": "Max messages (1-20, default 10)" }
                    }
                }),
                false,
            ),
            make_tool(
                "outlook_read_message",
                "Read a single Outlook email message by ID.",
                json!({
                    "type": "object",
                    "required": ["message_id"],
                    "properties": { "message_id": { "type": "string" } }
                }),
                false,
            ),
            make_tool(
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
                true,
            ),
            make_tool(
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
                true,
            ),
        ],
        "outlook_calendar" => vec![
            make_tool(
                "outlook_cal_list_events",
                "List upcoming events from Outlook Calendar.",
                json!({
                    "type": "object",
                    "properties": { "top": { "type": "integer", "description": "1-30, default 15" } }
                }),
                false,
            ),
            make_tool(
                "outlook_cal_create_event",
                "Create a calendar event in Outlook Calendar.",
                json!({
                    "type": "object",
                    "required": ["subject", "start", "end"],
                    "properties": {
                        "subject": { "type": "string" },
                        "start": { "type": "string", "description": "ISO8601 UTC start time" },
                        "end": { "type": "string", "description": "ISO8601 UTC end time" },
                        "body": { "type": "string" }
                    }
                }),
                true,
            ),
        ],
        "onedrive" => vec![
            make_tool(
                "onedrive_list_files",
                "List files and folders in OneDrive root.",
                json!({ "type": "object", "properties": { "top": { "type": "integer" } } }),
                false,
            ),
            make_tool(
                "onedrive_search_files",
                "Search OneDrive files by name/text.",
                json!({
                    "type": "object",
                    "required": ["query"],
                    "properties": { "query": { "type": "string" } }
                }),
                false,
            ),
        ],
        "microsoft_todo" => vec![
            make_tool(
                "mstodo_list_lists",
                "List Microsoft To Do task lists.",
                json!({ "type": "object", "properties": {} }),
                false,
            ),
            make_tool(
                "mstodo_list_tasks",
                "List tasks inside a Microsoft To Do list ID.",
                json!({
                    "type": "object",
                    "required": ["list_id"],
                    "properties": { "list_id": { "type": "string" } }
                }),
                false,
            ),
            make_tool(
                "mstodo_create_task",
                "Create a task in a Microsoft To Do list.",
                json!({
                    "type": "object",
                    "required": ["list_id", "title"],
                    "properties": {
                        "list_id": { "type": "string" },
                        "title": { "type": "string" },
                        "body": { "type": "string" }
                    }
                }),
                true,
            ),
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
    if !matches!(provider, "outlook" | "outlook_calendar" | "onedrive" | "microsoft_todo") {
        return None;
    }
    let next_config = config.clone();
    Some(
        async {
            let token = require_token(secrets, provider)?;
            let body = send_json(
                client
                    .get("https://graph.microsoft.com/v1.0/me?$select=displayName,mail,userPrincipalName")
                    .bearer_auth(token),
                "Microsoft Graph",
            )
            .await?;
            let label = body
                .get("mail")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| body.get("userPrincipalName").and_then(|v| v.as_str()))
                .or_else(|| body.get("displayName").and_then(|v| v.as_str()))
                .unwrap_or("Microsoft account");
            Ok(VerificationOutcome {
                account_label: label.to_string(),
                config: next_config,
            })
        }
        .await,
    )
}

pub async fn execute(
    client: &Client,
    _provider: &str,
    tool_name: &str,
    secrets: &ConnectorSecrets,
    _config: &ConnectorConfig,
    args: &Value,
) -> Option<anyhow::Result<Value>> {
    let token = opt_token(secrets);
    let res = match tool_name {
        "outlook_search_messages" => async {
            let token = token.context("Outlook token missing")?;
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
            let val = send_json(client.get(url).bearer_auth(token), "Outlook").await?;
            Ok(json!({ "messages": val.get("value").cloned().unwrap_or_else(|| json!([])) }))
        }
        .await,
        "outlook_read_message" => async {
            let token = token.context("Outlook token missing")?;
            let id = validate_path_id(str_arg(args, "message_id")?)?;
            let url = format!(
                "https://graph.microsoft.com/v1.0/me/messages/{id}?$select=id,subject,from,toRecipients,receivedDateTime,body"
            );
            let msg = send_json(client.get(&url).bearer_auth(token), "Outlook").await?;
            Ok(json!({
                "id": msg.get("id"),
                "subject": msg.get("subject"),
                "from": msg.pointer("/from/emailAddress"),
                "receivedDateTime": msg.get("receivedDateTime"),
                "body": msg.pointer("/body/content").and_then(|v| v.as_str()).map(|s| truncate_chars(s, 6000)),
            }))
        }
        .await,
        "outlook_create_draft" => async {
            let token = token.context("Outlook token missing")?;
            let msg = send_json(
                client
                    .post("https://graph.microsoft.com/v1.0/me/messages")
                    .bearer_auth(token)
                    .json(&json!({
                        "subject": str_arg(args, "subject")?,
                        "body": { "contentType": "Text", "content": str_arg(args, "body")? },
                        "toRecipients": [{ "emailAddress": { "address": str_arg(args, "to")? } }]
                    })),
                "Outlook draft",
            )
            .await?;
            Ok(json!({ "id": msg.get("id"), "subject": msg.get("subject") }))
        }
        .await,
        "outlook_send_message" => async {
            let token = token.context("Outlook token missing")?;
            send_empty(
                client
                    .post("https://graph.microsoft.com/v1.0/me/sendMail")
                    .bearer_auth(token)
                    .json(&json!({
                        "message": {
                            "subject": str_arg(args, "subject")?,
                            "body": { "contentType": "Text", "content": str_arg(args, "body")? },
                            "toRecipients": [{ "emailAddress": { "address": str_arg(args, "to")? } }]
                        },
                        "saveToSentItems": true
                    })),
                "Outlook send",
            )
            .await?;
            Ok(json!({ "sent": true }))
        }
        .await,
        "outlook_cal_list_events" => async {
            let token = token.context("Outlook Calendar token missing")?;
            let top = int_arg(args, "top", 15, 1, 30);
            let url = format!(
                "https://graph.microsoft.com/v1.0/me/events?$top={top}&$select=id,subject,start,end,location,webLink&$orderby=start/dateTime desc"
            );
            send_json(client.get(&url).bearer_auth(token), "Outlook Calendar").await
        }
        .await,
        "outlook_cal_create_event" => async {
            let token = token.context("Outlook Calendar token missing")?;
            send_json(
                client
                    .post("https://graph.microsoft.com/v1.0/me/events")
                    .bearer_auth(token)
                    .json(&json!({
                        "subject": str_arg(args, "subject")?,
                        "body": { "contentType": "Text", "content": str_arg_opt(args, "body").unwrap_or("") },
                        "start": { "dateTime": str_arg(args, "start")?, "timeZone": "UTC" },
                        "end": { "dateTime": str_arg(args, "end")?, "timeZone": "UTC" }
                    })),
                "Outlook Calendar",
            )
            .await
        }
        .await,
        "onedrive_list_files" => async {
            let token = token.context("OneDrive token missing")?;
            let top = int_arg(args, "top", 20, 1, 50);
            let url = format!(
                "https://graph.microsoft.com/v1.0/me/drive/root/children?$top={top}&$select=id,name,size,lastModifiedDateTime,webUrl,folder,file"
            );
            send_json(client.get(&url).bearer_auth(token), "OneDrive").await
        }
        .await,
        "onedrive_search_files" => async {
            let token = token.context("OneDrive token missing")?;
            let q = str_arg(args, "query")?.replace('\'', "''");
            let url = format!(
                "https://graph.microsoft.com/v1.0/me/drive/root/search(q='{q}')?$select=id,name,size,lastModifiedDateTime,webUrl"
            );
            let resp = client.get(&url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "OneDrive").await);
            }
            Ok(resp.json().await?)
        }
        .await,
        "mstodo_list_lists" => async {
            let token = token.context("Microsoft To Do token missing")?;
            send_json(
                client.get("https://graph.microsoft.com/v1.0/me/todo/lists").bearer_auth(token),
                "Microsoft To Do",
            )
            .await
        }
        .await,
        "mstodo_list_tasks" => async {
            let token = token.context("Microsoft To Do token missing")?;
            let list_id = validate_path_id(str_arg(args, "list_id")?)?;
            let url = format!("https://graph.microsoft.com/v1.0/me/todo/lists/{list_id}/tasks");
            send_json(client.get(&url).bearer_auth(token), "Microsoft To Do").await
        }
        .await,
        "mstodo_create_task" => async {
            let token = token.context("Microsoft To Do token missing")?;
            let list_id = validate_path_id(str_arg(args, "list_id")?)?;
            let url = format!("https://graph.microsoft.com/v1.0/me/todo/lists/{list_id}/tasks");
            send_json(
                client.post(&url).bearer_auth(token).json(&json!({
                    "title": str_arg(args, "title")?,
                    "body": { "contentType": "text", "content": str_arg_opt(args, "body").unwrap_or("") }
                })),
                "Microsoft To Do",
            )
            .await
        }
        .await,
        _ => return None,
    };
    Some(res)
}
