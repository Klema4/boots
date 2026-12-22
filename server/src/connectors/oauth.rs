use anyhow::Context;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use url::Url;

use crate::config::Config;
use crate::connectors::crypto::{decrypt_json, encrypt_json};
use crate::connectors::http::{error_text, sanitize_tenant_id};
use crate::connectors::{ConnectorDbRow, ConnectorSecrets, catalog::catalog_entry};
use crate::ids::now_unix;

pub fn is_google_provider(provider: &str) -> bool {
    matches!(
        provider,
        "gmail"
            | "google_calendar"
            | "google_drive"
            | "google_tasks"
            | "google_contacts"
            | "google_docs"
            | "google_sheets"
            | "youtube"
    )
}

pub fn is_microsoft_provider(provider: &str) -> bool {
    matches!(
        provider,
        "outlook" | "outlook_calendar" | "onedrive" | "microsoft_todo"
    )
}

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
    let mut url = if is_google_provider(provider) {
        Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?
    } else if is_microsoft_provider(provider) {
        let tenant = sanitize_tenant_id(tenant_id.unwrap_or("common"));
        Url::parse(&format!(
            "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize"
        ))?
    } else {
        match provider {
            "github" => Url::parse("https://github.com/login/oauth/authorize")?,
            "gitlab" => Url::parse("https://gitlab.com/oauth/authorize")?,
            "notion" => Url::parse("https://api.notion.com/v1/oauth/authorize")?,
            "linear" => Url::parse("https://linear.app/oauth/authorize")?,
            "slack" => Url::parse("https://slack.com/oauth/v2/authorize")?,
            "discord" => Url::parse("https://discord.com/api/oauth2/authorize")?,
            "asana" => Url::parse("https://app.asana.com/-/oauth_authorize")?,
            "dropbox" => Url::parse("https://www.dropbox.com/oauth2/authorize")?,
            "spotify" => Url::parse("https://accounts.spotify.com/authorize")?,
            "hubspot" => Url::parse("https://app.hubspot.com/oauth/authorize")?,
            "reddit" => Url::parse("https://www.reddit.com/api/v1/authorize")?,
            other => anyhow::bail!("OAuth is not supported for '{other}'"),
        }
    };

    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", client_id);
        q.append_pair("redirect_uri", redirect_uri);
        q.append_pair("state", state);
        q.append_pair("response_type", "code");
        if provider == "notion" {
            q.append_pair("owner", "user");
        }
        if !scopes.is_empty() {
            q.append_pair("scope", &scopes.join(" "));
        }
        if is_google_provider(provider) {
            q.append_pair("access_type", "offline");
            q.append_pair("prompt", "consent");
        }
        if provider == "dropbox" {
            q.append_pair("token_access_type", "offline");
        }
        if provider == "reddit" {
            q.append_pair("duration", "permanent");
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
        "google_tasks" => {
            if allow_write {
                vec!["https://www.googleapis.com/auth/tasks".into()]
            } else {
                vec!["https://www.googleapis.com/auth/tasks.readonly".into()]
            }
        }
        "google_contacts" => vec!["https://www.googleapis.com/auth/contacts.readonly".into()],
        "google_docs" => {
            if allow_write {
                vec![
                    "https://www.googleapis.com/auth/documents".into(),
                    "https://www.googleapis.com/auth/drive.file".into(),
                ]
            } else {
                vec!["https://www.googleapis.com/auth/documents.readonly".into()]
            }
        }
        "google_sheets" => {
            if allow_write {
                vec!["https://www.googleapis.com/auth/spreadsheets".into()]
            } else {
                vec!["https://www.googleapis.com/auth/spreadsheets.readonly".into()]
            }
        }
        "youtube" => vec!["https://www.googleapis.com/auth/youtube.readonly".into()],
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
        "outlook_calendar" => {
            let mut s = vec![
                "offline_access".to_string(),
                "User.Read".to_string(),
                "Calendars.Read".to_string(),
            ];
            if allow_write {
                s.push("Calendars.ReadWrite".into());
            }
            s
        }
        "onedrive" => vec![
            "offline_access".into(),
            "User.Read".into(),
            "Files.Read".into(),
        ],
        "microsoft_todo" => {
            let mut s = vec![
                "offline_access".to_string(),
                "User.Read".to_string(),
                "Tasks.Read".to_string(),
            ];
            if allow_write {
                s.push("Tasks.ReadWrite".into());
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
        "gitlab" => {
            if allow_write {
                vec!["api".into()]
            } else {
                vec!["read_api".into()]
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

pub async fn exchange_oauth_code(
    client: &Client,
    provider: &str,
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
    tenant_id: Option<&str>,
) -> anyhow::Result<OAuthTokenResult> {
    let resp = if is_google_provider(provider) {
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
    } else if is_microsoft_provider(provider) {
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
    } else {
        match provider {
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
            "gitlab" => {
                client
                    .post("https://gitlab.com/oauth/token")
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
            "discord" => {
                client
                    .post("https://discord.com/api/oauth2/token")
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
            "asana" => {
                client
                    .post("https://app.asana.com/-/oauth_token")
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
            "dropbox" => {
                client
                    .post("https://api.dropboxapi.com/oauth2/token")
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
            "spotify" => {
                client
                    .post("https://accounts.spotify.com/api/token")
                    .basic_auth(client_id, Some(client_secret))
                    .form(&[
                        ("code", code),
                        ("redirect_uri", redirect_uri),
                        ("grant_type", "authorization_code"),
                    ])
                    .send()
                    .await?
            }
            "hubspot" => {
                client
                    .post("https://api.hubapi.com/oauth/v1/token")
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
            "reddit" => {
                client
                    .post("https://www.reddit.com/api/v1/access_token")
                    .basic_auth(client_id, Some(client_secret))
                    .form(&[
                        ("code", code),
                        ("redirect_uri", redirect_uri),
                        ("grant_type", "authorization_code"),
                    ])
                    .send()
                    .await?
            }
            other => anyhow::bail!("OAuth exchange unsupported for '{other}'"),
        }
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

/// Refreshes expiring OAuth tokens (Google, Microsoft, Dropbox, Spotify, HubSpot, Reddit, GitLab)
/// and persists updated credentials back into SQLite.
pub async fn resolve_fresh_secrets(
    pool: &SqlitePool,
    config: &Config,
    client: &Client,
    row: &ConnectorDbRow,
) -> anyhow::Result<ConnectorSecrets> {
    let mut secrets: ConnectorSecrets = decrypt_json(config, &row.credentials_enc)?;
    let now = now_unix();
    let expired = secrets.token_expires_at.is_some_and(|exp| exp <= now + 60);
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

    let token_url = if is_google_provider(&row.provider) {
        "https://oauth2.googleapis.com/token".to_string()
    } else if is_microsoft_provider(&row.provider) {
        let tenant = sanitize_tenant_id(secrets.tenant_id.as_deref().unwrap_or("common"));
        format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token")
    } else {
        match row.provider.as_str() {
            "dropbox" => "https://api.dropboxapi.com/oauth2/token".to_string(),
            "spotify" => "https://accounts.spotify.com/api/token".to_string(),
            "hubspot" => "https://api.hubapi.com/oauth/v1/token".to_string(),
            "reddit" => "https://www.reddit.com/api/v1/access_token".to_string(),
            "gitlab" => "https://gitlab.com/oauth/token".to_string(),
            _ => return Ok(secrets),
        }
    };

    let use_basic = matches!(row.provider.as_str(), "spotify" | "reddit");
    let mut req = client.post(&token_url);
    if use_basic {
        req = req.basic_auth(&client_id, Some(&client_secret)).form(&[
            ("refresh_token", refresh.as_str()),
            ("grant_type", "refresh_token"),
        ]);
    } else {
        req = req.form(&[
            ("refresh_token", refresh.as_str()),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("grant_type", "refresh_token"),
        ]);
    }

    let resp = req.send().await.context("refresh OAuth token")?;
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
