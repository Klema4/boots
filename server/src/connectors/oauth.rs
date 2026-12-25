use anyhow::Context;
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use url::Url;

use crate::config::Config;
use crate::connectors::crypto::{decrypt_json, encrypt_json};
use crate::connectors::http::{sanitize_tenant_id, send_json};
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

/// How a client identifies itself at the token endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientAuth {
    None,
    #[default]
    Post,
    Basic,
}

impl ClientAuth {
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Post => "client_secret_post",
            Self::Basic => "client_secret_basic",
        }
    }
}

struct Endpoints {
    authorize: String,
    token: String,
    client_auth: ClientAuth,
}

fn endpoints(provider: &str, tenant_id: Option<&str>) -> Option<Endpoints> {
    use ClientAuth::{Basic, Post};
    let (authorize, token, client_auth) = match provider {
        p if is_google_provider(p) => (
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
            Post,
        ),
        p if is_microsoft_provider(p) => {
            let tenant = sanitize_tenant_id(tenant_id.unwrap_or("common"));
            let base = format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0");
            return Some(Endpoints {
                authorize: format!("{base}/authorize"),
                token: format!("{base}/token"),
                client_auth: Post,
            });
        }
        "github" => (
            "https://github.com/login/oauth/authorize",
            "https://github.com/login/oauth/access_token",
            Post,
        ),
        "gitlab" => (
            "https://gitlab.com/oauth/authorize",
            "https://gitlab.com/oauth/token",
            Post,
        ),
        "notion" => (
            "https://api.notion.com/v1/oauth/authorize",
            "https://api.notion.com/v1/oauth/token",
            Basic,
        ),
        "linear" => (
            "https://linear.app/oauth/authorize",
            "https://api.linear.app/oauth/token",
            Post,
        ),
        "slack" => (
            "https://slack.com/oauth/v2/authorize",
            "https://slack.com/api/oauth.v2.access",
            Post,
        ),
        "discord" => (
            "https://discord.com/api/oauth2/authorize",
            "https://discord.com/api/oauth2/token",
            Post,
        ),
        "asana" => (
            "https://app.asana.com/-/oauth_authorize",
            "https://app.asana.com/-/oauth_token",
            Post,
        ),
        "dropbox" => (
            "https://www.dropbox.com/oauth2/authorize",
            "https://api.dropboxapi.com/oauth2/token",
            Post,
        ),
        "spotify" => (
            "https://accounts.spotify.com/authorize",
            "https://accounts.spotify.com/api/token",
            Basic,
        ),
        "hubspot" => (
            "https://app.hubspot.com/oauth/authorize",
            "https://api.hubapi.com/oauth/v1/token",
            Post,
        ),
        "reddit" => (
            "https://www.reddit.com/api/v1/authorize",
            "https://www.reddit.com/api/v1/access_token",
            Basic,
        ),
        _ => return None,
    };
    Some(Endpoints {
        authorize: authorize.into(),
        token: token.into(),
        client_auth,
    })
}

/// Sends a token request and reads the answer. Every provider uses the same format.
pub async fn request_token(
    request: RequestBuilder,
    client_auth: ClientAuth,
    client_id: &str,
    client_secret: Option<&str>,
    form: &[(&str, &str)],
    label: &str,
) -> anyhow::Result<OAuthTokenResult> {
    let mut form = form.to_vec();
    let request = match (client_auth, client_secret) {
        (ClientAuth::Basic, Some(secret)) => {
            // RFC 6749 wants both parts form-encoded before they are joined.
            let encode = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
            request.basic_auth(encode(client_id), Some(encode(secret)))
        }
        (ClientAuth::Post, Some(secret)) => {
            form.extend([("client_id", client_id), ("client_secret", secret)]);
            request
        }
        _ => {
            form.push(("client_id", client_id));
            request
        }
    };
    let request = request.header("Accept", "application/json").form(&form);
    let value = send_json(request, label).await?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        let detail = value.get("error_description").and_then(Value::as_str);
        anyhow::bail!("{label} error: {}", detail.unwrap_or(error));
    }
    serde_json::from_value(value).with_context(|| format!("{label} returned no access token"))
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
    let endpoints = endpoints(provider, tenant_id)
        .with_context(|| format!("OAuth is not supported for '{provider}'"))?;
    let mut url = Url::parse(&endpoints.authorize)?;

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
            .map(|e| e.default_scopes.clone())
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
    let endpoints = endpoints(provider, tenant_id)
        .with_context(|| format!("OAuth is not supported for '{provider}'"))?;
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
    ];
    request_token(
        client.post(&endpoints.token),
        endpoints.client_auth,
        client_id,
        Some(client_secret),
        &form,
        &format!("{provider} OAuth"),
    )
    .await
}

/// One lock per connector. Many services invalidate a refresh token as soon as it is used, so
/// two refreshes at the same time would sign the user out.
fn refresh_lock(id: &[u8]) -> Arc<tokio::sync::Mutex<()>> {
    type Locks = Mutex<HashMap<Vec<u8>, Arc<tokio::sync::Mutex<()>>>>;
    static LOCKS: LazyLock<Locks> = LazyLock::new(Mutex::default);
    let mut locks = LOCKS.lock().unwrap();
    locks.retain(|_, lock| Arc::strong_count(lock) > 1);
    locks.entry(id.to_vec()).or_default().clone()
}

fn is_expiring(secrets: &ConnectorSecrets) -> bool {
    secrets.token_expires_at.is_some_and(|at| at <= now_unix() + 60)
}

/// Returns the connector's credentials and renews an OAuth token that is about to expire.
pub async fn resolve_fresh_secrets(
    pool: &SqlitePool,
    config: &Config,
    client: &Client,
    row: &ConnectorDbRow,
) -> anyhow::Result<ConnectorSecrets> {
    let secrets: ConnectorSecrets = decrypt_json(config, &row.credentials_enc)?;
    if !is_expiring(&secrets) || secrets.refresh_token.is_none() {
        return Ok(secrets);
    }

    let lock = refresh_lock(&row.id);
    let _guard = lock.lock().await;
    // Another request may have renewed the token while this one waited.
    let stored: Option<String> =
        sqlx::query_scalar("SELECT credentials_enc FROM connectors WHERE id = ?")
            .bind(&row.id)
            .fetch_optional(pool)
            .await?;
    let mut secrets: ConnectorSecrets = match stored {
        Some(stored) => decrypt_json(config, &stored)?,
        None => secrets,
    };
    let (true, Some(refresh), Some(client_id)) = (
        is_expiring(&secrets),
        secrets.refresh_token.clone(),
        secrets.client_id.clone(),
    ) else {
        return Ok(secrets);
    };

    let secret = secrets.client_secret.as_deref();
    let renewed = if let Some(oauth) = &secrets.mcp_oauth {
        let mcp_url = row.parsed_config().mcp_url.unwrap_or_default();
        oauth.refresh(client, &mcp_url, (&client_id, secret), &refresh).await
    } else {
        let Some(endpoints) = endpoints(&row.provider, secrets.tenant_id.as_deref()) else {
            return Ok(secrets);
        };
        request_token(
            client.post(&endpoints.token),
            endpoints.client_auth,
            &client_id,
            secret,
            &[("grant_type", "refresh_token"), ("refresh_token", &refresh)],
            &format!("{} OAuth", row.provider),
        )
        .await
    }
    .context("the sign-in could not be renewed. Connect this app again if it keeps failing")?;

    secrets.apply(renewed);
    let encrypted = encrypt_json(config, &secrets)?;
    sqlx::query("UPDATE connectors SET credentials_enc = ?, updated_at = ? WHERE id = ?")
        .bind(&encrypted)
        .bind(now_unix())
        .bind(&row.id)
        .execute(pool)
        .await
        .context("save the renewed sign-in")?;
    Ok(secrets)
}

impl ConnectorSecrets {
    pub fn apply(&mut self, token: OAuthTokenResult) {
        self.access_token = Some(token.access_token);
        // Without a new refresh token, the old one stays valid.
        if token.refresh_token.is_some() {
            self.refresh_token = token.refresh_token;
        }
        self.token_expires_at = token.expires_in.map(|secs| now_unix() + secs);
    }
}
