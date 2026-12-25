use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    encode_path_segment, encode_rfc822_base64url, error_text, int_arg, opt_token, require_token,
    send_json, str_arg, str_arg_opt, truncate_chars, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "gmail".into(),
            name: "Gmail".into(),
            category: "Email".into(),
            description: "Search inbox, read email threads, create drafts, and send replies.".into(),
            accent_hex: "#ea4335".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Connect via shared Google OAuth 2.0 (Gmail scopes) or paste a Google OAuth access token.".into(),
            default_scopes: vec![
                "https://www.googleapis.com/auth/gmail.readonly".into(),
                "https://www.googleapis.com/auth/gmail.compose".into(),
                "https://www.googleapis.com/auth/gmail.send".into(),
            ],
            capabilities: vec!["Search inbox".into(), "Read full messages".into()],
            write_capabilities: vec!["Create drafts".into(), "Send emails".into()],
            tags: vec!["google".into(), "email".into(), "mail".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "google_calendar".into(),
            name: "Google Calendar".into(),
            category: "Productivity".into(),
            description: "View upcoming events, check your schedule, and create calendar invites.".into(),
            accent_hex: "#4285f4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Connect via shared Google OAuth 2.0 (Calendar API enabled) or paste a Calendar access token.".into(),
            default_scopes: vec![
                "https://www.googleapis.com/auth/calendar.readonly".into(),
                "https://www.googleapis.com/auth/calendar.events".into(),
            ],
            capabilities: vec!["List & search events".into()],
            write_capabilities: vec!["Create calendar events".into()],
            tags: vec!["google".into(), "calendar".into(), "schedule".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "google_drive".into(),
            name: "Google Drive".into(),
            category: "Productivity".into(),
            description: "Search files and read content from Google Docs, Sheets, and Drive files.".into(),
            accent_hex: "#34a853".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: false,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Connect via shared Google OAuth 2.0 (Drive API enabled, drive.readonly) or paste a Drive access token.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/drive.readonly".into()],
            capabilities: vec!["Search Drive files".into(), "Read Docs, Sheets & text".into()],
            write_capabilities: vec![],
            tags: vec!["google".into(), "drive".into(), "files".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "google_tasks".into(),
            name: "Google Tasks".into(),
            category: "Productivity".into(),
            description: "List task lists, inspect tasks, create new to-dos, and mark items complete.".into(),
            accent_hex: "#4285f4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Enable Google Tasks API on your Google Cloud project and connect with shared Google OAuth or paste a token.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/tasks".into()],
            capabilities: vec!["List task lists".into(), "List tasks".into()],
            write_capabilities: vec!["Create tasks".into(), "Complete tasks".into()],
            tags: vec!["google".into(), "tasks".into(), "todo".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "google_contacts".into(),
            name: "Google Contacts".into(),
            category: "Productivity".into(),
            description: "Search and look up people, emails, and phone numbers in Google Contacts.".into(),
            accent_hex: "#1a73e8".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: false,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Enable the People API in Google Cloud and connect via shared Google OAuth or paste a token.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/contacts.readonly".into()],
            capabilities: vec!["Search contacts".into(), "List contacts".into()],
            write_capabilities: vec![],
            tags: vec!["google".into(), "contacts".into(), "people".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "google_docs".into(),
            name: "Google Docs".into(),
            category: "Productivity".into(),
            description: "Read Google Docs text, create new documents, and append notes.".into(),
            accent_hex: "#4285f4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Enable Google Docs API in Google Cloud and connect via shared Google OAuth or token.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/documents".into()],
            capabilities: vec!["Read document text".into()],
            write_capabilities: vec!["Create documents".into(), "Append text".into()],
            tags: vec!["google".into(), "docs".into(), "documents".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "google_sheets".into(),
            name: "Google Sheets".into(),
            category: "Productivity".into(),
            description: "Inspect spreadsheet tabs, read cell ranges, and append rows.".into(),
            accent_hex: "#0f9d58".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Enable Google Sheets API in Google Cloud and connect via shared Google OAuth or token.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/spreadsheets".into()],
            capabilities: vec!["Get spreadsheet metadata".into(), "Read ranges".into()],
            write_capabilities: vec!["Append rows".into()],
            tags: vec!["google".into(), "sheets".into(), "spreadsheets".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "youtube".into(),
            name: "YouTube".into(),
            category: "Social & Media".into(),
            description: "Search YouTube videos, inspect video stats/descriptions, and look up channels.".into(),
            accent_hex: "#ff0000".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: false,
            allow_multiple: false,
            requires_token: true,
            token_label: "YouTube Data API key or OAuth token".into(),
            token_placeholder: "AIza… or ya29.…".into(),
            setup_hint: "Paste a YouTube Data API v3 key (AIza…) or sign in via shared Google OAuth.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/youtube.readonly".into()],
            capabilities: vec!["Search videos".into(), "Video details & stats".into(), "Channel info".into()],
            write_capabilities: vec![],
            tags: vec!["google".into(), "video".into(), "youtube".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "gmail" => vec![
            make_tool(
                "gmail_search_messages",
                "Search Gmail messages using Gmail query syntax (e.g. 'is:unread', 'from:alice@example.com').",
                json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Gmail search query (empty for latest)" },
                        "max_results": { "type": "integer", "description": "Max results (1-20, default 10)" }
                    }
                }),
                false,
            ),
            make_tool(
                "gmail_read_message",
                "Read headers and text body of a Gmail message by its message ID.",
                json!({
                    "type": "object",
                    "required": ["message_id"],
                    "properties": { "message_id": { "type": "string" } }
                }),
                false,
            ),
            make_tool(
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
                true,
            ),
            make_tool(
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
                true,
            ),
        ],
        "google_calendar" => vec![
            make_tool(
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
                false,
            ),
            make_tool(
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
                true,
            ),
        ],
        "google_drive" => vec![
            make_tool(
                "gdrive_search_files",
                "Search files in Google Drive by name/text.",
                json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Text to match in file name" },
                        "page_size": { "type": "integer", "description": "Max files (1-25, default 10)" }
                    }
                }),
                false,
            ),
            make_tool(
                "gdrive_read_file_text",
                "Read text content of a Google Doc, Sheet (as CSV), or plain-text Drive file by ID.",
                json!({
                    "type": "object",
                    "required": ["file_id"],
                    "properties": { "file_id": { "type": "string" } }
                }),
                false,
            ),
        ],
        "google_tasks" => vec![
            make_tool(
                "gtasks_list_lists",
                "List the user's Google Tasks task lists.",
                json!({ "type": "object", "properties": {} }),
                false,
            ),
            make_tool(
                "gtasks_list_tasks",
                "List tasks inside a Google Tasks list (default '@default').",
                json!({
                    "type": "object",
                    "properties": {
                        "tasklist_id": { "type": "string" },
                        "show_completed": { "type": "boolean" },
                        "max_results": { "type": "integer" }
                    }
                }),
                false,
            ),
            make_tool(
                "gtasks_create_task",
                "Create a new task in Google Tasks.",
                json!({
                    "type": "object",
                    "required": ["title"],
                    "properties": {
                        "tasklist_id": { "type": "string" },
                        "title": { "type": "string" },
                        "notes": { "type": "string" },
                        "due": { "type": "string", "description": "Optional RFC3339 due date" }
                    }
                }),
                true,
            ),
            make_tool(
                "gtasks_complete_task",
                "Mark a Google Task as completed.",
                json!({
                    "type": "object",
                    "required": ["task_id"],
                    "properties": {
                        "tasklist_id": { "type": "string" },
                        "task_id": { "type": "string" }
                    }
                }),
                true,
            ),
        ],
        "google_contacts" => vec![
            make_tool(
                "gcontacts_search",
                "Search Google Contacts by name or email.",
                json!({
                    "type": "object",
                    "required": ["query"],
                    "properties": {
                        "query": { "type": "string" },
                        "page_size": { "type": "integer" }
                    }
                }),
                false,
            ),
            make_tool(
                "gcontacts_list",
                "List contacts from Google Contacts.",
                json!({
                    "type": "object",
                    "properties": { "page_size": { "type": "integer" } }
                }),
                false,
            ),
        ],
        "google_docs" => vec![
            make_tool(
                "gdocs_get_document",
                "Read plain text content and title from a Google Doc by document ID.",
                json!({
                    "type": "object",
                    "required": ["document_id"],
                    "properties": { "document_id": { "type": "string" } }
                }),
                false,
            ),
            make_tool(
                "gdocs_create_document",
                "Create a new Google Doc with a title.",
                json!({
                    "type": "object",
                    "required": ["title"],
                    "properties": { "title": { "type": "string" } }
                }),
                true,
            ),
            make_tool(
                "gdocs_append_text",
                "Append text to the end of a Google Doc.",
                json!({
                    "type": "object",
                    "required": ["document_id", "text"],
                    "properties": {
                        "document_id": { "type": "string" },
                        "text": { "type": "string" }
                    }
                }),
                true,
            ),
        ],
        "google_sheets" => vec![
            make_tool(
                "gsheets_get_metadata",
                "Get spreadsheet title and sheet tab names.",
                json!({
                    "type": "object",
                    "required": ["spreadsheet_id"],
                    "properties": { "spreadsheet_id": { "type": "string" } }
                }),
                false,
            ),
            make_tool(
                "gsheets_read_range",
                "Read cell values from a Google Sheet range (e.g. 'Sheet1!A1:D20').",
                json!({
                    "type": "object",
                    "required": ["spreadsheet_id", "range"],
                    "properties": {
                        "spreadsheet_id": { "type": "string" },
                        "range": { "type": "string" }
                    }
                }),
                false,
            ),
            make_tool(
                "gsheets_append_row",
                "Append a single row of cell values to a Google Sheet range.",
                json!({
                    "type": "object",
                    "required": ["spreadsheet_id", "range", "values"],
                    "properties": {
                        "spreadsheet_id": { "type": "string" },
                        "range": { "type": "string" },
                        "values": { "type": "array", "items": { "type": "string" } }
                    }
                }),
                true,
            ),
        ],
        "youtube" => vec![
            make_tool(
                "youtube_search_videos",
                "Search YouTube videos by keyword.",
                json!({
                    "type": "object",
                    "required": ["query"],
                    "properties": {
                        "query": { "type": "string" },
                        "max_results": { "type": "integer", "description": "1-20, default 10" }
                    }
                }),
                false,
            ),
            make_tool(
                "youtube_get_video",
                "Get YouTube video title, channel, description, and view/like statistics by video ID.",
                json!({
                    "type": "object",
                    "required": ["video_id"],
                    "properties": { "video_id": { "type": "string" } }
                }),
                false,
            ),
            make_tool(
                "youtube_get_channel",
                "Get YouTube channel summary and subscriber stats by channel ID or @handle.",
                json!({
                    "type": "object",
                    "required": ["channel"],
                    "properties": { "channel": { "type": "string" } }
                }),
                false,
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
    let next_config = config.clone();
    let res = match provider {
        "gmail" => async {
            let token = require_token(secrets, "Gmail")?;
            let body = send_json(
                client
                    .get("https://gmail.googleapis.com/gmail/v1/users/me/profile")
                    .bearer_auth(token),
                "Gmail",
            )
            .await?;
            let email = body
                .get("emailAddress")
                .and_then(|v| v.as_str())
                .unwrap_or("Gmail account");
            Ok(VerificationOutcome {
                account_label: email.to_string(),
                config: next_config,
            })
        }
        .await,
        "google_calendar" => async {
            let token = require_token(secrets, "Google Calendar")?;
            let body = send_json(
                client
                    .get("https://www.googleapis.com/calendar/v3/calendars/primary")
                    .bearer_auth(token),
                "Google Calendar",
            )
            .await?;
            let label = body
                .get("summary")
                .and_then(|v| v.as_str())
                .or_else(|| body.get("id").and_then(|v| v.as_str()))
                .unwrap_or("Primary calendar");
            Ok(VerificationOutcome {
                account_label: label.to_string(),
                config: next_config,
            })
        }
        .await,
        "google_drive" => async {
            let token = require_token(secrets, "Google Drive")?;
            let body = send_json(
                client
                    .get("https://www.googleapis.com/drive/v3/about?fields=user(displayName,emailAddress)")
                    .bearer_auth(token),
                "Google Drive",
            )
            .await?;
            let label = body
                .pointer("/user/emailAddress")
                .and_then(|v| v.as_str())
                .or_else(|| body.pointer("/user/displayName").and_then(|v| v.as_str()))
                .unwrap_or("Google Drive");
            Ok(VerificationOutcome {
                account_label: label.to_string(),
                config: next_config,
            })
        }
        .await,
        "google_tasks" => async {
            let token = require_token(secrets, "Google Tasks")?;
            let body = send_json(
                client
                    .get("https://tasks.googleapis.com/tasks/v1/users/@me/lists?maxResults=5")
                    .bearer_auth(token),
                "Google Tasks",
            )
            .await?;
            let count = body
                .get("items")
                .and_then(|v| v.as_array())
                .map_or(0, Vec::len);
            Ok(VerificationOutcome {
                account_label: format!("{count} task list(s)"),
                config: next_config,
            })
        }
        .await,
        "google_contacts" => async {
            let token = require_token(secrets, "Google Contacts")?;
            let body = send_json(
                client
                    .get("https://people.googleapis.com/v1/people/me/connections?personFields=names&pageSize=1")
                    .bearer_auth(token),
                "Google Contacts",
            )
            .await?;
            let total = body
                .get("totalPeople")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            Ok(VerificationOutcome {
                account_label: format!("{total} contacts"),
                config: next_config,
            })
        }
        .await,
        "google_docs" => async {
            let token = require_token(secrets, "Google Docs")?;
            let _ = send_json(
                client
                    .get("https://www.googleapis.com/drive/v3/files?pageSize=1&q=mimeType%3D'application%2Fvnd.google-apps.document'")
                    .bearer_auth(token),
                "Google Docs",
            )
            .await?;
            Ok(VerificationOutcome {
                account_label: "Google Docs".into(),
                config: next_config,
            })
        }
        .await,
        "google_sheets" => async {
            let token = require_token(secrets, "Google Sheets")?;
            let _ = send_json(
                client
                    .get("https://www.googleapis.com/drive/v3/files?pageSize=1&q=mimeType%3D'application%2Fvnd.google-apps.spreadsheet'")
                    .bearer_auth(token),
                "Google Sheets",
            )
            .await?;
            Ok(VerificationOutcome {
                account_label: "Google Sheets".into(),
                config: next_config,
            })
        }
        .await,
        "youtube" => async {
            let token = require_token(secrets, "YouTube")?;
            let req = youtube_auth(
                client.get("https://www.googleapis.com/youtube/v3/videos?part=id&chart=mostPopular&maxResults=1"),
                token,
            );
            let _ = send_json(req, "YouTube").await?;
            Ok(VerificationOutcome {
                account_label: if token.starts_with("AIza") {
                    "YouTube API Key".into()
                } else {
                    "YouTube OAuth".into()
                },
                config: next_config,
            })
        }
        .await,
        _ => return None,
    };
    Some(res)
}

fn youtube_auth(req: reqwest::RequestBuilder, token: &str) -> reqwest::RequestBuilder {
    if token.starts_with("AIza") {
        req.query(&[("key", token)])
    } else {
        req.bearer_auth(token)
    }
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
        "gmail_search_messages" => async {
            let token = token.context("Gmail token missing")?;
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
            let list = send_json(client.get(url).bearer_auth(token), "Gmail").await?;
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
                    if let Ok(msg) = send_json(client.get(&meta_url).bearer_auth(token), "Gmail").await {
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
            Ok(json!({ "messages": summaries }))
        }
        .await,
        "gmail_read_message" => async {
            let token = token.context("Gmail token missing")?;
            let id = validate_path_id(str_arg(args, "message_id")?)?;
            let url = format!("https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}?format=full");
            let msg = send_json(client.get(&url).bearer_auth(token), "Gmail").await?;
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
        .await,
        "gmail_create_draft" => async {
            let token = token.context("Gmail token missing")?;
            let raw = encode_rfc822_base64url(str_arg(args, "to")?, str_arg(args, "subject")?, str_arg(args, "body")?)?;
            send_json(
                client
                    .post("https://gmail.googleapis.com/gmail/v1/users/me/drafts")
                    .bearer_auth(token)
                    .json(&json!({ "message": { "raw": raw } })),
                "Gmail draft",
            )
            .await
        }
        .await,
        "gmail_send_message" => async {
            let token = token.context("Gmail token missing")?;
            let raw = encode_rfc822_base64url(str_arg(args, "to")?, str_arg(args, "subject")?, str_arg(args, "body")?)?;
            send_json(
                client
                    .post("https://gmail.googleapis.com/gmail/v1/users/me/messages/send")
                    .bearer_auth(token)
                    .json(&json!({ "raw": raw })),
                "Gmail send",
            )
            .await
        }
        .await,
        "gcal_list_events" => async {
            let token = token.context("Google Calendar token missing")?;
            let max = int_arg(args, "max_results", 15, 1, 30);
            let time_min = str_arg_opt(args, "time_min")
                .map(str::to_string)
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
            let mut url = Url::parse("https://www.googleapis.com/calendar/v3/calendars/primary/events")?;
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
            let val = send_json(client.get(url).bearer_auth(token), "Google Calendar").await?;
            let items: Vec<Value> = val
                .get("items")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|ev| json!({
                    "id": ev.get("id"),
                    "summary": ev.get("summary"),
                    "start": ev.get("start"),
                    "end": ev.get("end"),
                    "location": ev.get("location"),
                    "htmlLink": ev.get("htmlLink"),
                }))
                .collect();
            Ok(json!({ "events": items }))
        }
        .await,
        "gcal_create_event" => async {
            let token = token.context("Google Calendar token missing")?;
            let payload = json!({
                "summary": str_arg(args, "summary")?,
                "description": str_arg_opt(args, "description").unwrap_or(""),
                "start": { "dateTime": str_arg(args, "start")? },
                "end": { "dateTime": str_arg(args, "end")? }
            });
            let ev = send_json(
                client
                    .post("https://www.googleapis.com/calendar/v3/calendars/primary/events")
                    .bearer_auth(token)
                    .json(&payload),
                "Google Calendar",
            )
            .await?;
            Ok(json!({ "id": ev.get("id"), "summary": ev.get("summary"), "htmlLink": ev.get("htmlLink") }))
        }
        .await,
        "gdrive_search_files" => async {
            let token = token.context("Google Drive token missing")?;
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
            send_json(client.get(url).bearer_auth(token), "Google Drive").await
        }
        .await,
        "gdrive_read_file_text" => async {
            let token = token.context("Google Drive token missing")?;
            let file_id = validate_path_id(str_arg(args, "file_id")?)?;
            let meta_url = format!("https://www.googleapis.com/drive/v3/files/{file_id}?fields=id,name,mimeType");
            let meta = send_json(client.get(&meta_url).bearer_auth(token), "Google Drive").await?;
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
            let resp = client.get(&content_url).bearer_auth(token).send().await?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Google Drive read").await);
            }
            let text = resp.text().await.unwrap_or_default();
            Ok(json!({ "id": file_id, "name": meta.get("name"), "mimeType": mime, "content": truncate_chars(&text, 6000) }))
        }
        .await,
        "gtasks_list_lists" => async {
            let token = token.context("Google Tasks token missing")?;
            send_json(
                client.get("https://tasks.googleapis.com/tasks/v1/users/@me/lists").bearer_auth(token),
                "Google Tasks",
            )
            .await
        }
        .await,
        "gtasks_list_tasks" => async {
            let token = token.context("Google Tasks token missing")?;
            let list_id = validate_path_id(str_arg_opt(args, "tasklist_id").unwrap_or("@default"))?;
            let show_completed = args.get("show_completed").and_then(|v| v.as_bool()).unwrap_or(false);
            let max = int_arg(args, "max_results", 25, 1, 100);
            let url = format!(
                "https://tasks.googleapis.com/tasks/v1/lists/{list_id}/tasks?maxResults={max}&showCompleted={show_completed}"
            );
            send_json(client.get(&url).bearer_auth(token), "Google Tasks").await
        }
        .await,
        "gtasks_create_task" => async {
            let token = token.context("Google Tasks token missing")?;
            let list_id = validate_path_id(str_arg_opt(args, "tasklist_id").unwrap_or("@default"))?;
            let mut body = json!({ "title": str_arg(args, "title")? });
            if let Some(n) = str_arg_opt(args, "notes").filter(|s| !s.trim().is_empty()) {
                body["notes"] = json!(n);
            }
            if let Some(d) = str_arg_opt(args, "due").filter(|s| !s.trim().is_empty()) {
                body["due"] = json!(d);
            }
            let url = format!("https://tasks.googleapis.com/tasks/v1/lists/{list_id}/tasks");
            send_json(client.post(&url).bearer_auth(token).json(&body), "Google Tasks").await
        }
        .await,
        "gtasks_complete_task" => async {
            let token = token.context("Google Tasks token missing")?;
            let list_id = validate_path_id(str_arg_opt(args, "tasklist_id").unwrap_or("@default"))?;
            let task_id = validate_path_id(str_arg(args, "task_id")?)?;
            let url = format!("https://tasks.googleapis.com/tasks/v1/lists/{list_id}/tasks/{task_id}");
            send_json(
                client.patch(&url).bearer_auth(token).json(&json!({ "status": "completed" })),
                "Google Tasks",
            )
            .await
        }
        .await,
        "gcontacts_search" => async {
            let token = token.context("Google Contacts token missing")?;
            let page_size = int_arg(args, "page_size", 15, 1, 30);
            let mut url = Url::parse("https://people.googleapis.com/v1/people:searchContacts")?;
            url.query_pairs_mut()
                .append_pair("query", str_arg(args, "query")?)
                .append_pair("pageSize", &page_size.to_string())
                .append_pair("readMask", "names,emailAddresses,phoneNumbers,organizations");
            send_json(client.get(url).bearer_auth(token), "Google Contacts").await
        }
        .await,
        "gcontacts_list" => async {
            let token = token.context("Google Contacts token missing")?;
            let page_size = int_arg(args, "page_size", 20, 1, 50);
            let url = format!(
                "https://people.googleapis.com/v1/people/me/connections?personFields=names,emailAddresses,phoneNumbers&pageSize={page_size}"
            );
            send_json(client.get(&url).bearer_auth(token), "Google Contacts").await
        }
        .await,
        "gdocs_get_document" => async {
            let token = token.context("Google Docs token missing")?;
            let id = validate_path_id(str_arg(args, "document_id")?)?;
            let url = format!("https://docs.googleapis.com/v1/documents/{id}");
            let doc = send_json(client.get(&url).bearer_auth(token), "Google Docs").await?;
            let text = extract_gdoc_text(&doc);
            Ok(json!({ "document_id": id, "title": doc.get("title"), "text": truncate_chars(&text, 7000) }))
        }
        .await,
        "gdocs_create_document" => async {
            let token = token.context("Google Docs token missing")?;
            let doc = send_json(
                client
                    .post("https://docs.googleapis.com/v1/documents")
                    .bearer_auth(token)
                    .json(&json!({ "title": str_arg(args, "title")? })),
                "Google Docs",
            )
            .await?;
            Ok(json!({ "document_id": doc.get("documentId"), "title": doc.get("title") }))
        }
        .await,
        "gdocs_append_text" => async {
            let token = token.context("Google Docs token missing")?;
            let id = validate_path_id(str_arg(args, "document_id")?)?;
            let text = str_arg(args, "text")?;
            let url = format!("https://docs.googleapis.com/v1/documents/{id}:batchUpdate");
            send_json(
                client
                    .post(&url)
                    .bearer_auth(token)
                    .json(&json!({
                        "requests": [{
                            "insertText": {
                                "endOfSegmentLocation": {},
                                "text": format!("\n{text}")
                            }
                        }]
                    })),
                "Google Docs",
            )
            .await
        }
        .await,
        "gsheets_get_metadata" => async {
            let token = token.context("Google Sheets token missing")?;
            let id = validate_path_id(str_arg(args, "spreadsheet_id")?)?;
            let url = format!(
                "https://sheets.googleapis.com/v4/spreadsheets/{id}?fields=properties.title,sheets.properties(sheetId,title,gridProperties)"
            );
            send_json(client.get(&url).bearer_auth(token), "Google Sheets").await
        }
        .await,
        "gsheets_read_range" => async {
            let token = token.context("Google Sheets token missing")?;
            let id = validate_path_id(str_arg(args, "spreadsheet_id")?)?;
            let range = encode_path_segment(str_arg(args, "range")?);
            let url = format!("https://sheets.googleapis.com/v4/spreadsheets/{id}/values/{range}");
            send_json(client.get(&url).bearer_auth(token), "Google Sheets").await
        }
        .await,
        "gsheets_append_row" => async {
            let token = token.context("Google Sheets token missing")?;
            let id = validate_path_id(str_arg(args, "spreadsheet_id")?)?;
            let range = encode_path_segment(str_arg(args, "range")?);
            let values = args.get("values").cloned().unwrap_or_else(|| json!([]));
            let url = format!(
                "https://sheets.googleapis.com/v4/spreadsheets/{id}/values/{range}:append?valueInputOption=USER_ENTERED"
            );
            send_json(
                client.post(&url).bearer_auth(token).json(&json!({ "values": [values] })),
                "Google Sheets",
            )
            .await
        }
        .await,
        "youtube_search_videos" => async {
            let token = token.context("YouTube key/token missing")?;
            let max = int_arg(args, "max_results", 10, 1, 20);
            let mut url = Url::parse("https://www.googleapis.com/youtube/v3/search")?;
            url.query_pairs_mut()
                .append_pair("part", "snippet")
                .append_pair("type", "video")
                .append_pair("maxResults", &max.to_string())
                .append_pair("q", str_arg(args, "query")?);
            let val = send_json(youtube_auth(client.get(url), token), "YouTube").await?;
            let items: Vec<Value> = val
                .get("items")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|i| json!({
                    "video_id": i.pointer("/id/videoId"),
                    "title": i.pointer("/snippet/title"),
                    "channel": i.pointer("/snippet/channelTitle"),
                    "published_at": i.pointer("/snippet/publishedAt"),
                    "description": i.pointer("/snippet/description"),
                }))
                .collect();
            Ok(json!({ "videos": items }))
        }
        .await,
        "youtube_get_video" => async {
            let token = token.context("YouTube key/token missing")?;
            let vid = validate_path_id(str_arg(args, "video_id")?)?;
            let mut url = Url::parse("https://www.googleapis.com/youtube/v3/videos")?;
            url.query_pairs_mut()
                .append_pair("part", "snippet,statistics,contentDetails")
                .append_pair("id", &vid);
            send_json(youtube_auth(client.get(url), token), "YouTube").await
        }
        .await,
        "youtube_get_channel" => async {
            let token = token.context("YouTube key/token missing")?;
            let ch = str_arg(args, "channel")?;
            let mut url = Url::parse("https://www.googleapis.com/youtube/v3/channels")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("part", "snippet,statistics");
                if ch.starts_with('@') {
                    q.append_pair("forHandle", ch);
                } else {
                    q.append_pair("id", ch);
                }
            }
            send_json(youtube_auth(client.get(url), token), "YouTube").await
        }
        .await,
        _ => return None,
    };
    Some(res)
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

fn extract_gdoc_text(doc: &Value) -> String {
    let mut out = String::new();
    for el in doc
        .pointer("/body/content")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        for pe in el
            .pointer("/paragraph/elements")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(t) = pe.pointer("/textRun/content").and_then(|v| v.as_str()) {
                out.push_str(t);
            }
        }
    }
    out
}
