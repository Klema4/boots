use anyhow::Context;
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::time::Duration;
use url::Url;

use crate::config::Config;
use crate::connectors::{
    ConnectorConfig, ConnectorDbRow, ConnectorSecrets, DiscoveredMcpTool, catalog_entry,
    decrypt_json, encrypt_json, validate_http_url,
};
use crate::ids::now_unix;

pub const NOTION_VERSION: &str = "2022-06-28";

pub fn http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Boots/0.1 (self-hosted assistant)")
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max).collect();
        out.push('…');
        out
    }
}

pub async fn error_text(resp: Response, label: &str) -> anyhow::Error {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let snippet = truncate_chars(body.trim(), 240);
    if snippet.is_empty() {
        anyhow::anyhow!("{label} returned HTTP {status}")
    } else {
        anyhow::anyhow!("{label} returned HTTP {status}: {snippet}")
    }
}

pub fn linear_auth_header(token: &str) -> String {
    let t = token.trim();
    if t.starts_with("lin_api_") || t.starts_with("Bearer ") {
        t.to_string()
    } else {
        format!("Bearer {t}")
    }
}

#[derive(Debug, Clone)]
pub struct VerificationOutcome {
    pub account_label: String,
    pub config: ConnectorConfig,
}

pub async fn verify_connector(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> anyhow::Result<VerificationOutcome> {
    let mut next_config = config.clone();

    match provider {
        "github" => {
            let token = require_token(secrets, "GitHub")?;
            let resp = client
                .get("https://api.github.com/user")
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
                .context("reach GitHub API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "GitHub").await);
            }
            let body: Value = resp.json().await.context("decode GitHub user")?;
            let login = body
                .get("login")
                .and_then(|v| v.as_str())
                .unwrap_or("github-user");
            Ok(VerificationOutcome {
                account_label: format!("@{login}"),
                config: next_config,
            })
        }
        "gmail" => {
            let token = require_token(secrets, "Gmail")?;
            let resp = client
                .get("https://gmail.googleapis.com/gmail/v1/users/me/profile")
                .bearer_auth(token)
                .send()
                .await
                .context("reach Gmail API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Gmail").await);
            }
            let body: Value = resp.json().await.context("decode Gmail profile")?;
            let email = body
                .get("emailAddress")
                .and_then(|v| v.as_str())
                .unwrap_or("Gmail account");
            Ok(VerificationOutcome {
                account_label: email.to_string(),
                config: next_config,
            })
        }
        "outlook" => {
            let token = require_token(secrets, "Outlook")?;
            let resp = client
                .get("https://graph.microsoft.com/v1.0/me?$select=displayName,mail,userPrincipalName")
                .bearer_auth(token)
                .send()
                .await
                .context("reach Microsoft Graph API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Outlook").await);
            }
            let body: Value = resp.json().await.context("decode Microsoft profile")?;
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
        "google_calendar" => {
            let token = require_token(secrets, "Google Calendar")?;
            let resp = client
                .get("https://www.googleapis.com/calendar/v3/calendars/primary")
                .bearer_auth(token)
                .send()
                .await
                .context("reach Google Calendar API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Google Calendar").await);
            }
            let body: Value = resp.json().await.context("decode calendar")?;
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
        "google_drive" => {
            let token = require_token(secrets, "Google Drive")?;
            let resp = client
                .get("https://www.googleapis.com/drive/v3/about?fields=user(displayName,emailAddress)")
                .bearer_auth(token)
                .send()
                .await
                .context("reach Google Drive API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Google Drive").await);
            }
            let body: Value = resp.json().await.context("decode Drive user")?;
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
        "notion" => {
            let token = require_token(secrets, "Notion")?;
            let resp = client
                .get("https://api.notion.com/v1/users/me")
                .bearer_auth(token)
                .header("Notion-Version", NOTION_VERSION)
                .send()
                .await
                .context("reach Notion API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Notion").await);
            }
            let body: Value = resp.json().await.context("decode Notion user")?;
            let name = body
                .pointer("/bot/workspace_name")
                .and_then(|v| v.as_str())
                .or_else(|| body.get("name").and_then(|v| v.as_str()))
                .unwrap_or("Notion workspace");
            Ok(VerificationOutcome {
                account_label: name.to_string(),
                config: next_config,
            })
        }
        "linear" => {
            let token = require_token(secrets, "Linear")?;
            let resp = client
                .post("https://api.linear.app/graphql")
                .header("Authorization", linear_auth_header(token))
                .json(&json!({ "query": "{ viewer { name email } organization { name } }" }))
                .send()
                .await
                .context("reach Linear API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Linear").await);
            }
            let body: Value = resp.json().await.context("decode Linear response")?;
            if let Some(errs) = body.get("errors").and_then(|v| v.as_array()) {
                if let Some(msg) = errs.first().and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
                    anyhow::bail!("Linear error: {msg}");
                }
            }
            let org = body
                .pointer("/data/organization/name")
                .and_then(|v| v.as_str());
            let viewer = body
                .pointer("/data/viewer/email")
                .and_then(|v| v.as_str())
                .or_else(|| body.pointer("/data/viewer/name").and_then(|v| v.as_str()));
            let label = match (org, viewer) {
                (Some(o), Some(v)) => format!("{o} · {v}"),
                (Some(o), None) => o.to_string(),
                (None, Some(v)) => v.to_string(),
                _ => "Linear workspace".to_string(),
            };
            Ok(VerificationOutcome {
                account_label: label,
                config: next_config,
            })
        }
        "slack" => {
            let token = require_token(secrets, "Slack")?;
            let resp = client
                .post("https://slack.com/api/auth.test")
                .bearer_auth(token)
                .send()
                .await
                .context("reach Slack API")?;
            if !resp.status().is_success() {
                return Err(error_text(resp, "Slack").await);
            }
            let body: Value = resp.json().await.context("decode Slack auth.test")?;
            if body.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                let err = body
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown_error");
                anyhow::bail!("Slack auth failed: {err}");
            }
            let team = body.get("team").and_then(|v| v.as_str());
            let user = body.get("user").and_then(|v| v.as_str());
            let label = match (team, user) {
                (Some(t), Some(u)) => format!("{t} · @{u}"),
                (Some(t), None) => t.to_string(),
                (None, Some(u)) => format!("@{u}"),
                _ => "Slack workspace".to_string(),
            };
            Ok(VerificationOutcome {
                account_label: label,
                config: next_config,
            })
        }
        "mcp" => {
            let raw_url = config
                .mcp_url
                .as_deref()
                .context("MCP server URL is required")?;
            let mcp_url = validate_http_url(raw_url)?;
            let bearer = secrets
                .bearer_token
                .as_deref()
                .or(secrets.access_token.as_deref())
                .filter(|s| !s.trim().is_empty());

            let (server_name, discovered) = mcp_discover_tools(client, &mcp_url, bearer).await?;
            let host = Url::parse(&mcp_url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_else(|| mcp_url.clone());
            let count = discovered.len();
            next_config.mcp_url = Some(mcp_url);
            next_config.mcp_tools = discovered;

            let label = match server_name {
                Some(name) if !name.trim().is_empty() => format!("{name} ({count} tools)"),
                _ => format!("{host} ({count} tools)"),
            };
            Ok(VerificationOutcome {
                account_label: label,
                config: next_config,
            })
        }
        other => anyhow::bail!("unsupported connector provider: {other}"),
    }
}

fn require_token<'a>(secrets: &'a ConnectorSecrets, name: &str) -> anyhow::Result<&'a str> {
    secrets
        .access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{name} access token is required"))
}

// ---------------------------------------------------------------------------
// MCP HTTP JSON-RPC helpers
// ---------------------------------------------------------------------------

pub async fn mcp_discover_tools(
    client: &Client,
    url: &str,
    bearer: Option<&str>,
) -> anyhow::Result<(Option<String>, Vec<DiscoveredMcpTool>)> {
    let init_payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "boots", "version": "0.1.0" }
        }
    });
    let (init_val, session_id) = mcp_rpc_call(client, url, bearer, None, &init_payload).await?;
    let server_name = init_val
        .pointer("/result/serverInfo/name")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    // Best-effort initialized notification.
    let notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let _ = mcp_rpc_notify(client, url, bearer, session_id.as_deref(), &notif).await;

    let list_payload = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    });
    let (list_val, _) =
        mcp_rpc_call(client, url, bearer, session_id.as_deref(), &list_payload).await?;

    let mut tools = Vec::new();
    if let Some(arr) = list_val.pointer("/result/tools").and_then(|v| v.as_array()) {
        for item in arr.iter().take(40) {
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
    Ok((server_name, tools))
}

pub async fn mcp_call_tool(
    client: &Client,
    url: &str,
    bearer: Option<&str>,
    tool_name: &str,
    arguments: Value,
) -> anyhow::Result<Value> {
    let init_payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "boots", "version": "0.1.0" }
        }
    });
    let (_, session_id) = mcp_rpc_call(client, url, bearer, None, &init_payload).await?;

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
        mcp_rpc_call(client, url, bearer, session_id.as_deref(), &call_payload).await?;
    if let Some(err) = val.get("error") {
        anyhow::bail!("MCP tool error: {err}");
    }
    Ok(val.get("result").cloned().unwrap_or(val))
}

async fn mcp_rpc_notify(
    client: &Client,
    url: &str,
    bearer: Option<&str>,
    session_id: Option<&str>,
    payload: &Value,
) -> anyhow::Result<()> {
    let mut req = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .json(payload);
    if let Some(tok) = bearer {
        req = req.bearer_auth(tok);
    }
    if let Some(sid) = session_id {
        req = req.header("Mcp-Session-Id", sid);
    }
    let _ = req.send().await?;
    Ok(())
}

async fn mcp_rpc_call(
    client: &Client,
    url: &str,
    bearer: Option<&str>,
    session_id: Option<&str>,
    payload: &Value,
) -> anyhow::Result<(Value, Option<String>)> {
    let mut req = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .json(payload);
    if let Some(tok) = bearer {
        req = req.bearer_auth(tok);
    }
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
    anyhow::bail!("MCP server returned non-JSON response: {}", truncate_chars(trimmed, 180))
}

// ---------------------------------------------------------------------------
// OAuth 2.0 Authorization URL, Code Exchange & Refresh
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OAuthTokenResult {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in: Option<i64>,
    #[serde(default)]
    pub scope: Option<String>,
}

pub fn build_oauth_authorize_url(
    provider: &str,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    tenant_id: Option<&str>,
    allow_write: bool,
) -> anyhow::Result<String> {
    let scopes = oauth_scopes(provider, allow_write);
    let mut url = match provider {
        "gmail" | "google_calendar" | "google_drive" => {
            Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?
        }
        "outlook" => {
            let tenant = sanitize_tenant_id(tenant_id.unwrap_or("common"));
            Url::parse(&format!(
                "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize"
            ))?
        }
        "github" => Url::parse("https://github.com/login/oauth/authorize")?,
        "notion" => Url::parse("https://api.notion.com/v1/oauth/authorize")?,
        "linear" => Url::parse("https://linear.app/oauth/authorize")?,
        "slack" => Url::parse("https://slack.com/oauth/v2/authorize")?,
        other => anyhow::bail!("OAuth is not supported for '{other}'"),
    };

    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", client_id);
        q.append_pair("redirect_uri", redirect_uri);
        q.append_pair("state", state);
        if provider != "notion" {
            q.append_pair("response_type", "code");
        } else {
            q.append_pair("response_type", "code");
            q.append_pair("owner", "user");
        }
        if !scopes.is_empty() {
            q.append_pair("scope", &scopes.join(" "));
        }
        if matches!(provider, "gmail" | "google_calendar" | "google_drive") {
            q.append_pair("access_type", "offline");
            q.append_pair("prompt", "consent");
        }
    }
    Ok(url.to_string())
}

fn oauth_scopes(provider: &str, allow_write: bool) -> Vec<String> {
    match provider {
        "gmail" => {
            let mut s = vec!["https://www.googleapis.com/auth/gmail.readonly".to_string()];
            if allow_write {
                s.push("https://www.googleapis.com/auth/gmail.compose".into());
                s.push("https://www.googleapis.com/auth/gmail.send".into());
            }
            s
        }
        "google_calendar" => {
            let mut s = vec!["https://www.googleapis.com/auth/calendar.readonly".to_string()];
            if allow_write {
                s.push("https://www.googleapis.com/auth/calendar.events".into());
            }
            s
        }
        "google_drive" => vec!["https://www.googleapis.com/auth/drive.readonly".into()],
        "outlook" => {
            let mut s = vec![
                "offline_access".to_string(),
                "User.Read".to_string(),
                "Mail.Read".to_string(),
            ];
            if allow_write {
                s.push("Mail.ReadWrite".into());
                s.push("Mail.Send".into());
            }
            s
        }
        "github" => {
            if allow_write {
                vec!["repo".into(), "read:user".into()]
            } else {
                vec!["public_repo".into(), "read:user".into()]
            }
        }
        "linear" => {
            if allow_write {
                vec!["read".into(), "write".into()]
            } else {
                vec!["read".into()]
            }
        }
        "slack" => {
            let mut s = vec!["channels:read".to_string(), "channels:history".to_string()];
            if allow_write {
                s.push("chat:write".into());
            }
            s
        }
        _ => catalog_entry(provider)
            .map(|e| e.default_scopes)
            .unwrap_or_default(),
    }
}

pub fn sanitize_tenant_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if !trimmed.is_empty()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        trimmed.to_string()
    } else {
        "common".to_string()
    }
}

pub async fn exchange_oauth_code(
    client: &Client,
    provider: &str,
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
    tenant_id: Option<&str>,
) -> anyhow::Result<OAuthTokenResult> {
    let resp = match provider {
        "gmail" | "google_calendar" | "google_drive" => {
            client
                .post("https://oauth2.googleapis.com/token")
                .form(&[
                    ("code", code),
                    ("client_id", client_id),
                    ("client_secret", client_secret),
                    ("redirect_uri", redirect_uri),
                    ("grant_type", "authorization_code"),
                ])
                .send()
                .await?
        }
        "outlook" => {
            let tenant = sanitize_tenant_id(tenant_id.unwrap_or("common"));
            client
                .post(format!(
                    "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token"
                ))
                .form(&[
                    ("code", code),
                    ("client_id", client_id),
                    ("client_secret", client_secret),
                    ("redirect_uri", redirect_uri),
                    ("grant_type", "authorization_code"),
                ])
                .send()
                .await?
        }
        "github" => {
            client
                .post("https://github.com/login/oauth/access_token")
                .header("Accept", "application/json")
                .form(&[
                    ("code", code),
                    ("client_id", client_id),
                    ("client_secret", client_secret),
                    ("redirect_uri", redirect_uri),
                ])
                .send()
                .await?
        }
        "notion" => {
            client
                .post("https://api.notion.com/v1/oauth/token")
                .basic_auth(client_id, Some(client_secret))
                .json(&json!({
                    "grant_type": "authorization_code",
                    "code": code,
                    "redirect_uri": redirect_uri
                }))
                .send()
                .await?
        }
        "linear" => {
            client
                .post("https://api.linear.app/oauth/token")
                .form(&[
                    ("code", code),
                    ("client_id", client_id),
                    ("client_secret", client_secret),
                    ("redirect_uri", redirect_uri),
                    ("grant_type", "authorization_code"),
                ])
                .send()
                .await?
        }
        "slack" => {
            client
                .post("https://slack.com/api/oauth.v2.access")
                .form(&[
                    ("code", code),
                    ("client_id", client_id),
                    ("client_secret", client_secret),
                    ("redirect_uri", redirect_uri),
                ])
                .send()
                .await?
        }
        other => anyhow::bail!("OAuth exchange unsupported for '{other}'"),
    };

    if !resp.status().is_success() {
        return Err(error_text(resp, &format!("{provider} OAuth")).await);
    }
    let val: Value = resp.json().await.context("decode OAuth token response")?;
    if let Some(err) = val.get("error").and_then(|v| v.as_str()) {
        let desc = val
            .get("error_description")
            .and_then(|v| v.as_str())
            .unwrap_or(err);
        anyhow::bail!("{provider} OAuth error: {desc}");
    }
    let access_token = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .context("OAuth response missing access_token")?
        .to_string();
    Ok(OAuthTokenResult {
        access_token,
        refresh_token: val
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        expires_in: val.get("expires_in").and_then(|v| v.as_i64()),
        scope: val.get("scope").and_then(|v| v.as_str()).map(str::to_string),
    })
}

/// Refreshes Google/Microsoft OAuth tokens when near expiry and persists the updated secret.
pub async fn resolve_fresh_secrets(
    pool: &SqlitePool,
    config: &Config,
    client: &Client,
    row: &ConnectorDbRow,
) -> anyhow::Result<ConnectorSecrets> {
    let mut secrets: ConnectorSecrets = decrypt_json(config, &row.credentials_enc)?;
    let now = now_unix();
    let expired = secrets
        .token_expires_at
        .is_some_and(|exp| exp <= now + 60);
    if !expired {
        return Ok(secrets);
    }

    let (Some(refresh), Some(client_id), Some(client_secret)) = (
        secrets.refresh_token.clone(),
        secrets.client_id.clone(),
        secrets.client_secret.clone(),
    ) else {
        return Ok(secrets);
    };

    let token_url = match row.provider.as_str() {
        "gmail" | "google_calendar" | "google_drive" => {
            "https://oauth2.googleapis.com/token".to_string()
        }
        "outlook" => {
            let tenant = sanitize_tenant_id(secrets.tenant_id.as_deref().unwrap_or("common"));
            format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token")
        }
        _ => return Ok(secrets),
    };

    let resp = client
        .post(&token_url)
        .form(&[
            ("refresh_token", refresh.as_str()),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .context("refresh OAuth token")?;

    if !resp.status().is_success() {
        return Err(error_text(resp, "OAuth token refresh").await);
    }
    let val: Value = resp.json().await.context("decode refreshed token")?;
    if let Some(tok) = val.get("access_token").and_then(|v| v.as_str()) {
        secrets.access_token = Some(tok.to_string());
    }
    if let Some(new_ref) = val.get("refresh_token").and_then(|v| v.as_str()) {
        secrets.refresh_token = Some(new_ref.to_string());
    }
    if let Some(exp_in) = val.get("expires_in").and_then(|v| v.as_i64()) {
        secrets.token_expires_at = Some(now + exp_in);
    }

    if let Ok(enc) = encrypt_json(config, &secrets) {
        let _ = sqlx::query(
            "UPDATE connectors SET credentials_enc = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&enc)
        .bind(now)
        .bind(&row.id)
        .execute(pool)
        .await;
    }

    Ok(secrets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_json_and_sse_payloads() {
        let direct = parse_json_or_sse_json(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#).unwrap();
        assert_eq!(direct.pointer("/result/ok").and_then(|v| v.as_bool()), Some(true));

        let sse = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[]}}\n\n";
        let parsed = parse_json_or_sse_json(sse).unwrap();
        assert!(parsed.pointer("/result/tools").is_some());
    }

    #[test]
    fn oauth_url_includes_expected_params() {
        let url = build_oauth_authorize_url(
            "gmail",
            "cid-123",
            "https://bot.example.com/v1/connectors/oauth/callback",
            "state-xyz",
            None,
            false,
        )
        .unwrap();
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("client_id=cid-123"));
        assert!(url.contains("state=state-xyz"));
        assert!(url.contains("gmail.readonly"));
        assert!(!url.contains("gmail.send"));
    }

    #[test]
    fn linear_header_preserves_personal_key() {
        assert_eq!(linear_auth_header("lin_api_abc"), "lin_api_abc");
        assert_eq!(linear_auth_header("oauth_tok"), "Bearer oauth_tok");
    }
}
