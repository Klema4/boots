//! Connectors: accounts, sign-in and which bot uses what.

use anyhow::Context;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

use crate::auth::AuthPrincipal;
use crate::connectors::{
    ConnectorCatalogEntry, ConnectorConfig, ConnectorDbRow, ConnectorSecrets, ConnectorView,
    McpPresetEntry, catalog_entry, decrypt_json, encrypt_json, is_valid_provider,
    load_bot_overrides,
    mcp::oauth::{self as mcp_oauth, PendingSignIn},
    mcp_presets,
    oauth::is_google_provider,
    provider_catalog,
    providers::{
        build_oauth_authorize_url, exchange_oauth_code, http_client, resolve_fresh_secrets,
        sanitize_tenant_id, verify_connector,
    },
    validate_http_url,
};
use crate::ids::{entity_id_bytes, new_entity_id, new_opaque_token, now_unix, parse_entity_id};
use crate::state::AppState;

const OAUTH_STATE_TTL_SECS: i64 = 15 * 60;
const GOOGLE_OAUTH_SETTING_KEY: &str = "google_oauth_app";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredGoogleOAuth {
    client_id: String,
    client_secret_enc: String,
}

#[derive(Debug, Clone, Serialize)]
struct GoogleOAuthStatus {
    configured: bool,
    source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_id_preview: Option<String>,
}

fn mask_client_id(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 20 {
        return trimmed.to_string();
    }
    let head: String = chars.iter().take(10).collect();
    let tail: String = chars.iter().skip(chars.len() - 18).collect();
    format!("{head}…{tail}")
}

async fn load_shared_google_oauth(state: &AppState) -> Option<(String, String, &'static str)> {
    let stored_json: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM server_settings WHERE key = ?")
            .bind(GOOGLE_OAUTH_SETTING_KEY)
            .fetch_optional(&state.pool)
            .await
            .ok()
            .flatten();

    if let Some(raw) = stored_json {
        if let Ok(entry) = serde_json::from_str::<StoredGoogleOAuth>(&raw) {
            if let Ok(secret) = decrypt_json::<String>(&state.config, &entry.client_secret_enc) {
                let cid = entry.client_id.trim();
                let sec = secret.trim();
                if !cid.is_empty() && !sec.is_empty() {
                    return Some((cid.to_string(), sec.to_string(), "saved"));
                }
            }
        }
    }

    if let (Some(cid), Some(sec)) = (
        state.config.google_oauth_client_id.as_deref(),
        state.config.google_oauth_client_secret.as_deref(),
    ) {
        if !cid.is_empty() && !sec.is_empty() {
            return Some((cid.to_string(), sec.to_string(), "env"));
        }
    }
    None
}

async fn google_oauth_status(state: &AppState) -> GoogleOAuthStatus {
    match load_shared_google_oauth(state).await {
        Some((cid, _, source)) => GoogleOAuthStatus {
            configured: true,
            source,
            client_id_preview: Some(mask_client_id(&cid)),
        },
        None => GoogleOAuthStatus {
            configured: false,
            source: "none",
            client_id_preview: None,
        },
    }
}

async fn save_shared_google_oauth(
    state: &AppState,
    client_id: &str,
    client_secret: &str,
) -> anyhow::Result<()> {
    let secret_enc = encrypt_json(&state.config, &client_secret.trim().to_string())?;
    let payload = StoredGoogleOAuth {
        client_id: client_id.trim().to_string(),
        client_secret_enc: secret_enc,
    };
    let json_val = serde_json::to_string(&payload)?;
    sqlx::query(
        r#"
        INSERT INTO server_settings (key, value_json, updated_at)
        VALUES (?, ?, ?)
        ON CONFLICT(key) DO UPDATE SET
            value_json = excluded.value_json,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(GOOGLE_OAUTH_SETTING_KEY)
    .bind(&json_val)
    .bind(now_unix())
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/connectors/catalog", get(get_catalog))
        .route(
            "/v1/connectors/google-oauth",
            get(get_google_oauth)
                .put(put_google_oauth)
                .delete(delete_google_oauth),
        )
        .route("/v1/connectors", get(list_connectors).post(create_connector))
        .route(
            "/v1/connectors/{connector_id}",
            axum::routing::patch(update_connector).delete(delete_connector),
        )
        .route("/v1/connectors/{connector_id}/test", post(test_connector))
        .route("/v1/connectors/{provider}/oauth/start", post(start_oauth))
        .route("/v1/connectors/oauth/callback", get(oauth_callback))
        .route("/v1/connectors/oauth/complete", post(complete_oauth))
        .route(
            "/v1/bots/{bot_id}/connectors/{connector_id}",
            put(set_bot_connector),
        )
}

fn api_err(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "error": msg.into() }))).into_response()
}

fn db_err(error: sqlx::Error) -> Response {
    api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {error}"))
}

fn resolve_base_url(state: &AppState, headers: &HeaderMap) -> String {
    if let Some(pub_url) = state
        .config
        .public_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return pub_url.trim_end_matches('/').to_string();
    }
    let host = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(&state.config.listen);
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .filter(|s| matches!(*s, "http" | "https"))
        .unwrap_or("http");
    format!("{scheme}://{host}")
}

#[derive(Serialize)]
struct CatalogResponse {
    providers: &'static [ConnectorCatalogEntry],
    mcp_presets: &'static [McpPresetEntry],
    oauth_redirect_uri: String,
    google_oauth: GoogleOAuthStatus,
}

async fn get_catalog(
    State(state): State<AppState>,
    _auth: AuthPrincipal,
    headers: HeaderMap,
) -> Json<CatalogResponse> {
    let base = resolve_base_url(&state, &headers);
    let google_oauth = google_oauth_status(&state).await;
    Json(CatalogResponse {
        providers: provider_catalog(),
        mcp_presets: mcp_presets(),
        oauth_redirect_uri: format!("{base}/v1/connectors/oauth/callback"),
        google_oauth,
    })
}

async fn get_google_oauth(
    State(state): State<AppState>,
    _auth: AuthPrincipal,
) -> Json<GoogleOAuthStatus> {
    Json(google_oauth_status(&state).await)
}

#[derive(Deserialize)]
struct SaveGoogleOAuthBody {
    client_id: String,
    client_secret: String,
}

async fn put_google_oauth(
    State(state): State<AppState>,
    _auth: AuthPrincipal,
    Json(body): Json<SaveGoogleOAuthBody>,
) -> Response {
    if let Err(status) = super::members::admin(&state.pool, &_auth).await {
        return status.into_response();
    }
    let cid = body.client_id.trim();
    let sec = body.client_secret.trim();
    if cid.is_empty() || sec.is_empty() {
        return api_err(
            StatusCode::BAD_REQUEST,
            "Client ID and Client Secret are required",
        );
    }
    if let Err(e) = save_shared_google_oauth(&state, cid, sec).await {
        return api_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to save Google OAuth config: {e:#}"),
        );
    }
    Json(google_oauth_status(&state).await).into_response()
}

async fn delete_google_oauth(State(state): State<AppState>, _auth: AuthPrincipal) -> Response {
    if let Err(status) = super::members::admin(&state.pool, &_auth).await {
        return status.into_response();
    }
    if let Err(e) = sqlx::query("DELETE FROM server_settings WHERE key = ?")
        .bind(GOOGLE_OAUTH_SETTING_KEY)
        .execute(&state.pool)
        .await
    {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}"));
    }
    Json(google_oauth_status(&state).await).into_response()
}

#[derive(Deserialize)]
struct ListConnectorsQuery {
    #[serde(default)]
    bot_id: Option<String>,
}

async fn list_connectors(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Query(query): Query<ListConnectorsQuery>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };

    let bot_overrides = if let Some(bid) = query.bot_id.as_deref().filter(|s| !s.trim().is_empty())
    {
        let Ok(bot_uuid) = parse_entity_id(bid) else {
            return api_err(StatusCode::BAD_REQUEST, "invalid bot id");
        };
        load_bot_overrides(&state.pool, entity_id_bytes(&bot_uuid).as_slice())
            .await
            .unwrap_or_default()
    } else {
        HashMap::new()
    };

    let rows: Vec<ConnectorDbRow> = match sqlx::query_as(
        r#"
        SELECT id, provider, label, status, account_label,
               auth_kind, credentials_enc, config_json, enabled, allow_write,
               last_error, last_checked_at, created_at, updated_at
        FROM connectors
        WHERE owner_principal_id = ?
        ORDER BY created_at ASC
        "#,
    )
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_all(&state.pool)
    .await
    {
        Ok(r) => r,
        Err(e) => return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}")),
    };

    let views: Vec<ConnectorView> = rows
        .into_iter()
        .filter_map(|r| r.into_view(&bot_overrides).ok())
        .collect();
    Json(views).into_response()
}

fn opt_trimmed(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[derive(Deserialize)]
struct CreateConnectorBody {
    provider: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    secondary_secret: Option<String>,
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    client_secret: Option<String>,
    #[serde(default)]
    tenant_id: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    mcp_url: Option<String>,
    #[serde(default)]
    mcp_auth_header: Option<String>,
    #[serde(default)]
    mcp_preset_id: Option<String>,
    #[serde(default)]
    bearer_token: Option<String>,
    #[serde(default)]
    allow_write: bool,
}

async fn create_connector(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<CreateConnectorBody>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let provider = body.provider.trim().to_ascii_lowercase();
    if !is_valid_provider(&provider) {
        return api_err(StatusCode::BAD_REQUEST, format!("unknown provider '{provider}'"));
    }
    let entry = catalog_entry(&provider).expect("valid provider in catalog");

    let label = body
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&entry.name)
        .chars()
        .take(128)
        .collect::<String>();

    let allow_write = body.allow_write && entry.supports_write;

    let (auth_kind, secrets, mut conn_cfg) = if provider == "mcp" {
        let Some(raw_url) = body
            .mcp_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return api_err(StatusCode::BAD_REQUEST, "MCP server URL is required");
        };
        let valid_url = match validate_http_url(raw_url) {
            Ok(u) => u,
            Err(e) => return api_err(StatusCode::BAD_REQUEST, format!("{e:#}")),
        };
        let bearer = opt_trimmed(body.bearer_token).or_else(|| opt_trimmed(body.access_token));
        (
            "mcp_http".to_string(),
            ConnectorSecrets {
                bearer_token: bearer,
                ..Default::default()
            },
            ConnectorConfig {
                mcp_url: Some(valid_url),
                mcp_auth_header: opt_trimmed(body.mcp_auth_header),
                mcp_preset_id: opt_trimmed(body.mcp_preset_id),
                ..Default::default()
            },
        )
    } else {
        let tok = opt_trimmed(body.access_token);
        if entry.requires_token && tok.is_none() {
            return api_err(
                StatusCode::BAD_REQUEST,
                format!("{} is required", entry.token_label),
            );
        }
        let secondary = opt_trimmed(body.secondary_secret);
        if entry.requires_secondary_secret && secondary.is_none() {
            return api_err(
                StatusCode::BAD_REQUEST,
                format!(
                    "{} is required",
                    entry
                        .secondary_secret_label
                        .as_deref()
                        .unwrap_or("Secondary key")
                ),
            );
        }
        let username = opt_trimmed(body.username);
        if entry.requires_username && username.is_none() {
            return api_err(
                StatusCode::BAD_REQUEST,
                format!(
                    "{} is required",
                    entry.username_label.as_deref().unwrap_or("Username")
                ),
            );
        }
        let raw_base = opt_trimmed(body.base_url).or_else(|| entry.default_base_url.clone());
        let base_url = if let Some(raw) = raw_base {
            match validate_http_url(&raw) {
                Ok(u) => Some(u.trim_end_matches('/').to_string()),
                Err(e) => {
                    return api_err(StatusCode::BAD_REQUEST, format!("Invalid URL: {e:#}"));
                }
            }
        } else if entry.requires_base_url {
            return api_err(
                StatusCode::BAD_REQUEST,
                format!(
                    "{} is required",
                    entry.base_url_label.as_deref().unwrap_or("Base URL")
                ),
            );
        } else {
            None
        };

        let tenant = body
            .tenant_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(sanitize_tenant_id);
        let client_id = opt_trimmed(body.client_id);
        let client_secret = opt_trimmed(body.client_secret);
        let refresh = opt_trimmed(body.refresh_token);
        let kind = if tok.is_some() {
            if username.is_some() && entry.requires_username {
                "basic"
            } else {
                "token"
            }
        } else {
            "none"
        };
        (
            kind.to_string(),
            ConnectorSecrets {
                access_token: tok,
                refresh_token: refresh,
                client_id: client_id.clone(),
                client_secret,
                tenant_id: tenant.clone(),
                secondary_secret: secondary,
                ..Default::default()
            },
            ConnectorConfig {
                tenant_id: tenant,
                client_id,
                base_url,
                username,
                ..Default::default()
            },
        )
    };

    let client = http_client();
    let outcome = match verify_connector(&client, &provider, &secrets, &conn_cfg).await {
        Ok(o) => o,
        Err(e) => {
            return api_err(
                StatusCode::BAD_GATEWAY,
                format!("Verification failed: {e:#}"),
            );
        }
    };
    conn_cfg = outcome.config;

    let owner = entity_id_bytes(&principal);
    let connection = Connection {
        owner: &owner,
        provider: &provider,
        label: &label,
        account_label: &outcome.account_label,
        auth_kind: &auth_kind,
        secrets: &secrets,
        config: &conn_cfg,
        allow_write,
    };
    // Each app is connected once, but any number of MCP servers can be added.
    match connection.save(&state, provider != "mcp").await {
        Ok(id) => fetch_connector_view(&state, &principal, &id).await,
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("save error: {e:#}")),
    }
}

/// A verified connection, ready to be stored.
struct Connection<'a> {
    owner: &'a [u8],
    provider: &'a str,
    label: &'a str,
    account_label: &'a str,
    auth_kind: &'a str,
    secrets: &'a ConnectorSecrets,
    config: &'a ConnectorConfig,
    allow_write: bool,
}

impl Connection<'_> {
    /// Connecting again keeps the id, and with it the settings of each bot. MCP servers are
    /// matched by their URL.
    async fn save(&self, state: &AppState, replace: bool) -> anyhow::Result<Vec<u8>> {
        let credentials = encrypt_json(&state.config, self.secrets)?;
        let config = serde_json::to_string(self.config)?;
        let now = now_unix();
        // It reads first. Without the write lock SQLite refuses it when another user saves meanwhile.
        let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
        let existing: Option<Vec<u8>> = if replace {
            sqlx::query_scalar(
                "SELECT id FROM connectors WHERE owner_principal_id = ? AND provider = ? \
                 AND (provider <> 'mcp' OR json_extract(config_json, '$.mcp_url') = ?)",
            )
            .bind(self.owner)
            .bind(self.provider)
            .bind(self.config.mcp_url.as_deref())
            .fetch_optional(&mut *tx)
            .await?
        } else {
            None
        };
        let id = existing.unwrap_or_else(|| entity_id_bytes(&new_entity_id()).to_vec());
        sqlx::query(
            r#"
            INSERT INTO connectors (
                id, owner_principal_id, provider, label, status, account_label,
                auth_kind, credentials_enc, config_json, enabled, allow_write,
                last_error, last_checked_at, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, 'connected', ?5, ?6, ?7, ?8, 1, ?9, NULL, ?10, ?10, ?10)
            ON CONFLICT(id) DO UPDATE SET
                label = excluded.label, status = excluded.status,
                account_label = excluded.account_label, auth_kind = excluded.auth_kind,
                credentials_enc = excluded.credentials_enc, config_json = excluded.config_json,
                enabled = 1, allow_write = excluded.allow_write, last_error = NULL,
                last_checked_at = excluded.last_checked_at, updated_at = excluded.updated_at
            "#,
        )
        .bind(&id)
        .bind(self.owner)
        .bind(self.provider)
        .bind(self.label)
        .bind(self.account_label)
        .bind(self.auth_kind)
        .bind(credentials)
        .bind(config)
        .bind(self.allow_write)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        state.discord.changed();
        Ok(id)
    }
}

#[derive(Deserialize)]
struct UpdateConnectorBody {
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    allow_write: Option<bool>,
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    secondary_secret: Option<String>,
    #[serde(default)]
    bearer_token: Option<String>,
    #[serde(default)]
    mcp_url: Option<String>,
    #[serde(default)]
    mcp_auth_header: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    username: Option<String>,
}

async fn update_connector(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(connector_id): Path<String>,
    Json(body): Json<UpdateConnectorBody>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let Ok(conn_uuid) = parse_entity_id(&connector_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid connector id");
    };
    let conn_bytes = entity_id_bytes(&conn_uuid);

    let row = match load_connector(&state, &principal, &conn_bytes).await {
        Ok(row) => row,
        Err(response) => return response,
    };

    let now = now_unix();
    let supports_write = catalog_entry(&row.provider).is_some_and(|e| e.supports_write);
    let next_label = body
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(128).collect::<String>())
        .unwrap_or_else(|| row.label.clone());
    let next_enabled = body.enabled.unwrap_or(row.enabled != 0);
    let next_allow_write = if supports_write {
        body.allow_write.unwrap_or(row.allow_write != 0)
    } else {
        false
    };

    let has_non_empty = |v: &Option<String>| v.as_deref().is_some_and(|s| !s.trim().is_empty());
    let creds_changed = has_non_empty(&body.access_token)
        || has_non_empty(&body.secondary_secret)
        || has_non_empty(&body.bearer_token)
        || has_non_empty(&body.mcp_url)
        || has_non_empty(&body.mcp_auth_header)
        || has_non_empty(&body.base_url)
        || has_non_empty(&body.username);

    if creds_changed {
        let mut secrets: ConnectorSecrets =
            decrypt_json(&state.config, &row.credentials_enc).unwrap_or_default();
        let mut cfg = row.parsed_config();
        if let Some(tok) = opt_trimmed(body.access_token) {
            secrets.access_token = Some(tok);
        }
        if let Some(sec) = opt_trimmed(body.secondary_secret) {
            secrets.secondary_secret = Some(sec);
        }
        if let Some(tok) = opt_trimmed(body.bearer_token) {
            secrets.bearer_token = Some(tok);
        }
        if let Some(hdr) = opt_trimmed(body.mcp_auth_header) {
            cfg.mcp_auth_header = Some(hdr);
        }
        if let Some(u) = opt_trimmed(body.username) {
            cfg.username = Some(u);
        }
        if let Some(raw_url) = opt_trimmed(body.mcp_url) {
            match validate_http_url(&raw_url) {
                Ok(u) => cfg.mcp_url = Some(u),
                Err(e) => return api_err(StatusCode::BAD_REQUEST, format!("{e:#}")),
            }
        }
        if let Some(raw_base) = opt_trimmed(body.base_url) {
            match validate_http_url(&raw_base) {
                Ok(u) => cfg.base_url = Some(u.trim_end_matches('/').to_string()),
                Err(e) => return api_err(StatusCode::BAD_REQUEST, format!("Invalid URL: {e:#}")),
            }
        }
        let client = http_client();
        let outcome = match verify_connector(&client, &row.provider, &secrets, &cfg).await {
            Ok(o) => o,
            Err(e) => {
                return api_err(
                    StatusCode::BAD_GATEWAY,
                    format!("Verification failed: {e:#}"),
                );
            }
        };
        let enc = match encrypt_json(&state.config, &secrets) {
            Ok(e) => e,
            Err(e) => return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("encrypt error: {e}")),
        };
        let cfg_json = serde_json::to_string(&outcome.config).unwrap_or_else(|_| "{}".into());
        if let Err(e) = sqlx::query(
            r#"
            UPDATE connectors
            SET label = ?, status = 'connected', account_label = ?, credentials_enc = ?,
                config_json = ?, enabled = ?, allow_write = ?, last_error = NULL,
                last_checked_at = ?, updated_at = ?
            WHERE id = ? AND owner_principal_id = ?
            "#,
        )
        .bind(&next_label)
        .bind(&outcome.account_label)
        .bind(&enc)
        .bind(&cfg_json)
        .bind(i64::from(next_enabled))
        .bind(i64::from(next_allow_write))
        .bind(now)
        .bind(now)
        .bind(conn_bytes.as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .execute(&state.pool)
        .await
        {
            return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}"));
        }
    } else if let Err(e) = sqlx::query(
        r#"
        UPDATE connectors
        SET label = ?, enabled = ?, allow_write = ?, updated_at = ?
        WHERE id = ? AND owner_principal_id = ?
        "#,
    )
    .bind(&next_label)
    .bind(i64::from(next_enabled))
    .bind(i64::from(next_allow_write))
    .bind(now)
    .bind(conn_bytes.as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .execute(&state.pool)
    .await
    {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}"));
    }

    state.discord.changed();
    fetch_connector_view(&state, &principal, &conn_bytes).await
}

async fn delete_connector(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(connector_id): Path<String>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let Ok(conn_uuid) = parse_entity_id(&connector_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid connector id");
    };

    match sqlx::query("DELETE FROM connectors WHERE id = ? AND owner_principal_id = ?")
        .bind(entity_id_bytes(&conn_uuid).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .execute(&state.pool)
        .await
    {
        Ok(res) if res.rows_affected() > 0 => {
            state.discord.changed();
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(_) => api_err(StatusCode::NOT_FOUND, "connector not found"),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}")),
    }
}

async fn test_connector(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(connector_id): Path<String>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let Ok(conn_uuid) = parse_entity_id(&connector_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid connector id");
    };
    let conn_bytes = entity_id_bytes(&conn_uuid);

    let row = match load_connector(&state, &principal, &conn_bytes).await {
        Ok(row) => row,
        Err(response) => return response,
    };

    let client = http_client();
    let config = row.parsed_config();
    let checked = async {
        let secrets = resolve_fresh_secrets(&state.pool, &state.config, &client, &row).await?;
        verify_connector(&client, &row.provider, &secrets, &config).await
    }
    .await;
    let now = now_unix();
    let update = match checked {
        Ok(outcome) => sqlx::query(
            "UPDATE connectors SET status = 'connected', account_label = ?, config_json = ?, \
             last_error = NULL, last_checked_at = ?, updated_at = ? WHERE id = ?",
        )
        .bind(outcome.account_label)
        .bind(serde_json::to_string(&outcome.config).unwrap_or(row.config_json)),
        Err(e) => sqlx::query(
            "UPDATE connectors SET status = 'error', last_error = ?, last_checked_at = ?, \
             updated_at = ? WHERE id = ?",
        )
        .bind(format!("{e:#}")),
    };
    let saved = update
        .bind(now)
        .bind(now)
        .bind(conn_bytes.as_slice())
        .execute(&state.pool)
        .await;
    if let Err(e) = saved {
        return db_err(e);
    }
    fetch_connector_view(&state, &principal, &conn_bytes).await
}

#[derive(Deserialize)]
struct SetBotConnectorBody {
    enabled: bool,
}

async fn set_bot_connector(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path((bot_id, connector_id)): Path<(String, String)>,
    Json(body): Json<SetBotConnectorBody>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let Ok(bot_uuid) = parse_entity_id(&bot_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid bot id");
    };
    let Ok(conn_uuid) = parse_entity_id(&connector_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid connector id");
    };

    let bot_ok: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM bots WHERE id = ? AND owner_principal_id = ? AND archived_at IS NULL",
    )
    .bind(entity_id_bytes(&bot_uuid).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None);
    if bot_ok.is_none() {
        return api_err(StatusCode::NOT_FOUND, "bot not found");
    }

    let conn_ok: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM connectors WHERE id = ? AND owner_principal_id = ?",
    )
    .bind(entity_id_bytes(&conn_uuid).as_slice())
    .bind(entity_id_bytes(&principal).as_slice())
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None);
    if conn_ok.is_none() {
        return api_err(StatusCode::NOT_FOUND, "connector not found");
    }

    if let Err(e) = sqlx::query(
        r#"
        INSERT INTO bot_connectors (bot_id, connector_id, enabled)
        VALUES (?, ?, ?)
        ON CONFLICT(bot_id, connector_id) DO UPDATE SET enabled = excluded.enabled
        "#,
    )
    .bind(entity_id_bytes(&bot_uuid).as_slice())
    .bind(entity_id_bytes(&conn_uuid).as_slice())
    .bind(i64::from(body.enabled))
    .execute(&state.pool)
    .await
    {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("db error: {e}"));
    }

    Json(json!({ "bot_id": bot_id, "connector_id": connector_id, "enabled": body.enabled }))
        .into_response()
}

// ---------------------------------------------------------------------------
// OAuth 2.0 Start & Callback
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct StartOAuthBody {
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    client_secret: Option<String>,
    #[serde(default)]
    redirect_uri: Option<String>,
    #[serde(default)]
    tenant_id: Option<String>,
    #[serde(default)]
    allow_write: bool,
    #[serde(default = "default_true")]
    save_shared: bool,
    // Only for remote MCP servers:
    #[serde(default)]
    mcp_url: Option<String>,
    #[serde(default)]
    mcp_preset_id: Option<String>,
    #[serde(default)]
    label: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
struct StartOAuthResponse {
    authorization_url: String,
    state: String,
    redirect_uri: String,
    /// The browser will end on an address that does not open. The app must ask for that
    /// address and send it to `/v1/connectors/oauth/complete`.
    manual_callback: bool,
}

async fn start_oauth(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    headers: HeaderMap,
    Path(provider): Path<String>,
    Json(body): Json<StartOAuthBody>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let provider = provider.trim().to_ascii_lowercase();
    if provider == "mcp" {
        return start_mcp_oauth(&state, &principal, &headers, body).await;
    }
    if !is_valid_provider(&provider) {
        return api_err(StatusCode::BAD_REQUEST, "OAuth is not supported for this provider");
    }

    let provided_id = body
        .client_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let provided_secret = body
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (client_id, client_secret) = match (provided_id, provided_secret) {
        (Some(cid), Some(sec)) => {
            if is_google_provider(&provider) && body.save_shared {
                if let Err(status) = super::members::admin(&state.pool, &auth).await {
                    return status.into_response();
                }
                if let Err(e) = save_shared_google_oauth(&state, cid, sec).await {
                    tracing::warn!(%e, "failed to persist shared Google OAuth credentials");
                }
            }
            (cid.to_string(), sec.to_string())
        }
        (None, None) if is_google_provider(&provider) => {
            let Some((cid, sec, _)) = load_shared_google_oauth(&state).await else {
                return api_err(
                    StatusCode::BAD_REQUEST,
                    "Google OAuth app is not configured yet. Enter Client ID and Client Secret once (or set GOOGLE_OAUTH_CLIENT_ID / GOOGLE_OAUTH_CLIENT_SECRET).",
                );
            };
            (cid, sec)
        }
        _ => {
            return api_err(
                StatusCode::BAD_REQUEST,
                "Client ID and Client Secret are required",
            );
        }
    };
    let client_id = client_id.as_str();
    let client_secret = client_secret.as_str();

    let redirect_uri = body
        .redirect_uri
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{}/v1/connectors/oauth/callback",
                resolve_base_url(&state, &headers)
            )
        });
    if let Err(e) = validate_http_url(&redirect_uri) {
        return api_err(StatusCode::BAD_REQUEST, format!("invalid redirect URI: {e:#}"));
    }

    let tenant = body
        .tenant_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(sanitize_tenant_id);
    let supports_write = catalog_entry(&provider).is_some_and(|e| e.supports_write);
    let allow_write = body.allow_write && supports_write;

    let oauth_state = new_opaque_token().to_string();
    let auth_url = match build_oauth_authorize_url(
        &provider,
        client_id,
        &redirect_uri,
        &oauth_state,
        tenant.as_deref(),
        allow_write,
    ) {
        Ok(u) => u,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, format!("{e:#}")),
    };

    let pending = OAuthState {
        token: &oauth_state,
        owner: &principal,
        provider: &provider,
        client_id,
        redirect_uri: &redirect_uri,
        config: ConnectorConfig {
            tenant_id: tenant,
            client_id: Some(client_id.to_string()),
            ..Default::default()
        },
        allow_write,
    };
    if let Err(e) = pending.save(&state, &client_secret).await {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("save error: {e:#}"));
    }

    Json(StartOAuthResponse {
        authorization_url: auth_url,
        state: oauth_state,
        redirect_uri,
        manual_callback: false,
    })
    .into_response()
}

async fn start_mcp_oauth(
    state: &AppState,
    principal: &uuid::Uuid,
    headers: &HeaderMap,
    body: StartOAuthBody,
) -> Response {
    let url = body.mcp_url.as_deref().unwrap_or_default();
    let mcp_url = match validate_http_url(url) {
        Ok(url) => url,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, format!("invalid MCP URL: {e:#}")),
    };
    let base = resolve_base_url(state, headers);
    let (redirect_uri, manual_callback) = mcp_redirect_uri(&base, &state.config.listen);
    let token = new_opaque_token().to_string();
    let started = mcp_oauth::start(&http_client(), &mcp_url, &redirect_uri, &token).await;
    let (authorization_url, sign_in) = match started {
        Ok(started) => started,
        Err(e) => return api_err(StatusCode::BAD_GATEWAY, format!("Sign-in failed: {e:#}")),
    };
    let pending = OAuthState {
        token: &token,
        owner: principal,
        provider: "mcp",
        client_id: &sign_in.client_id,
        redirect_uri: &redirect_uri,
        config: ConnectorConfig {
            mcp_url: Some(mcp_url),
            mcp_preset_id: opt_trimmed(body.mcp_preset_id),
            // Holds the chosen name until the connection is saved.
            username: opt_trimmed(body.label),
            ..Default::default()
        },
        allow_write: true,
    };
    if let Err(e) = pending.save(state, &sign_in).await {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("save error: {e:#}"));
    }
    Json(StartOAuthResponse {
        authorization_url,
        state: token,
        redirect_uri,
        manual_callback,
    })
    .into_response()
}

/// Sign-in servers only return to HTTPS or to the computer with the browser. For a server on
/// a home network, the browser is sent to a loopback address and the user copies it back.
fn mcp_redirect_uri(base: &str, listen: &str) -> (String, bool) {
    let path = "v1/connectors/oauth/callback";
    let usable = url::Url::parse(base)
        .is_ok_and(|url| url.scheme() == "https" || mcp_oauth::is_loopback(&url));
    if usable {
        return (format!("{base}/{path}"), false);
    }
    let port = listen.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(8080u16);
    (format!("http://localhost:{port}/{path}"), true)
}

struct OAuthState<'a> {
    token: &'a str,
    owner: &'a uuid::Uuid,
    provider: &'a str,
    client_id: &'a str,
    redirect_uri: &'a str,
    config: ConnectorConfig,
    allow_write: bool,
}

impl OAuthState<'_> {
    async fn save(&self, state: &AppState, secret: &impl Serialize) -> anyhow::Result<()> {
        let now = now_unix();
        sqlx::query("DELETE FROM oauth_states WHERE expires_at < ?")
            .bind(now)
            .execute(&state.pool)
            .await?;
        sqlx::query(
            r#"
            INSERT INTO oauth_states (
                state, owner_principal_id, provider, client_id, client_secret_enc,
                redirect_uri, config_json, allow_write, expires_at, created_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(self.token)
        .bind(entity_id_bytes(self.owner).as_slice())
        .bind(self.provider)
        .bind(self.client_id)
        .bind(encrypt_json(&state.config, secret)?)
        .bind(self.redirect_uri)
        .bind(serde_json::to_string(&self.config)?)
        .bind(self.allow_write)
        .bind(now + OAUTH_STATE_TTL_SECS)
        .bind(now)
        .execute(&state.pool)
        .await?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct OAuthCallbackQuery {
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

async fn oauth_callback(
    State(state): State<AppState>,
    Query(query): Query<OAuthCallbackQuery>,
) -> Html<String> {
    match finish_oauth(&state, query, None).await {
        Ok(done) => html_page(
            &format!("{} connected", done.name),
            &format!(
                "Signed in as {}. You can close this browser tab and return to Boots.",
                done.account_label
            ),
            true,
        ),
        Err(e) => html_page("Connection failed", &format!("{e:#}"), false),
    }
}

#[derive(Deserialize)]
struct CompleteOAuthBody {
    /// The full address the browser ended on.
    url: String,
}

async fn complete_oauth(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<CompleteOAuthBody>,
) -> Response {
    let Ok(principal) = parse_entity_id(&auth.principal_id) else {
        return api_err(StatusCode::BAD_REQUEST, "invalid principal id");
    };
    let query = url::Url::parse(body.url.trim())
        .ok()
        .and_then(|url| Query::try_from_uri(&url.as_str().parse().ok()?).ok());
    let Some(Query(query)) = query else {
        return api_err(StatusCode::BAD_REQUEST, "paste the full address from the browser");
    };
    match finish_oauth(&state, query, Some(&principal)).await {
        Ok(done) => fetch_connector_view(&state, &principal, &done.id).await,
        Err(e) => api_err(StatusCode::BAD_REQUEST, format!("{e:#}")),
    }
}

struct Connected {
    id: Vec<u8>,
    name: String,
    account_label: String,
}

/// Exchanges the code from a sign-in, checks the account and stores the connection.
async fn finish_oauth(
    state: &AppState,
    query: OAuthCallbackQuery,
    owner: Option<&uuid::Uuid>,
) -> anyhow::Result<Connected> {
    #[derive(sqlx::FromRow)]
    struct StateRow {
        owner_principal_id: Vec<u8>,
        provider: String,
        client_id: String,
        client_secret_enc: String,
        redirect_uri: String,
        config_json: String,
        allow_write: bool,
        expires_at: i64,
    }

    if let Some(error) = query.error {
        anyhow::bail!("{}", query.error_description.unwrap_or(error));
    }
    let (Some(token), Some(code)) = (query.state.as_deref(), query.code.as_deref()) else {
        anyhow::bail!("The address is missing the sign-in code.");
    };
    // Deleting and reading in one step means a code can only be used once.
    let row: Option<StateRow> = sqlx::query_as(
        "DELETE FROM oauth_states WHERE state = ? AND (?2 IS NULL OR owner_principal_id = ?2) \
         RETURNING owner_principal_id, provider, client_id, client_secret_enc, redirect_uri, \
                   config_json, allow_write, expires_at",
    )
    .bind(token)
    .bind(owner.map(|id| entity_id_bytes(id).to_vec()))
    .fetch_optional(&state.pool)
    .await?;
    let row = row
        .filter(|row| row.expires_at >= now_unix())
        .context("This sign-in expired or was already used. Start again from Boots.")?;

    let client = http_client();
    let mut config: ConnectorConfig = serde_json::from_str(&row.config_json)?;
    let mut name = catalog_entry(&row.provider)
        .map_or_else(|| row.provider.clone(), |entry| entry.name.clone());
    let mut secrets = ConnectorSecrets {
        client_id: Some(row.client_id.clone()),
        tenant_id: config.tenant_id.clone(),
        ..Default::default()
    };
    let received = if row.provider == "mcp" {
        let pending: PendingSignIn = decrypt_json(&state.config, &row.client_secret_enc)?;
        if let Some(label) = config.username.take() {
            name = label;
        }
        let url = config.mcp_url.as_deref().unwrap_or_default();
        let received = pending
            .oauth
            .exchange(&client, url, &pending, &row.redirect_uri, code)
            .await?;
        secrets.client_secret = pending.client_secret;
        secrets.mcp_oauth = Some(pending.oauth);
        received
    } else {
        let secret: String = decrypt_json(&state.config, &row.client_secret_enc)?;
        let received = exchange_oauth_code(
            &client,
            &row.provider,
            &row.client_id,
            &secret,
            &row.redirect_uri,
            code,
            config.tenant_id.as_deref(),
        )
        .await?;
        secrets.client_secret = Some(secret);
        received
    };
    secrets.apply(received);

    let outcome = verify_connector(&client, &row.provider, &secrets, &config)
        .await
        .context("Signed in, but the account could not be checked")?;
    let connection = Connection {
        owner: &row.owner_principal_id,
        provider: &row.provider,
        label: &name,
        account_label: &outcome.account_label,
        auth_kind: "oauth",
        secrets: &secrets,
        config: &outcome.config,
        allow_write: row.allow_write,
    };
    let id = connection.save(state, true).await?;
    Ok(Connected {
        id,
        name,
        account_label: outcome.account_label,
    })
}

async fn load_connector(
    state: &AppState,
    principal: &uuid::Uuid,
    id: &[u8],
) -> Result<ConnectorDbRow, Response> {
    sqlx::query_as("SELECT * FROM connectors WHERE id = ? AND owner_principal_id = ?")
        .bind(id)
        .bind(entity_id_bytes(principal).as_slice())
        .fetch_optional(&state.pool)
        .await
        .map_err(db_err)?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "connector not found"))
}

async fn fetch_connector_view(state: &AppState, principal: &uuid::Uuid, id: &[u8]) -> Response {
    let row = match load_connector(state, principal, id).await {
        Ok(row) => row,
        Err(response) => return response,
    };
    match row.into_view(&HashMap::new()) {
        Ok(view) => Json(view).into_response(),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
    }
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn html_page(title: &str, message: &str, ok: bool) -> Html<String> {
    let accent = if ok { "#34d399" } else { "#f87171" };
    let symbol = if ok { "&#10003;" } else { "!" };
    let t = escape_html(title);
    let m = escape_html(message);
    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width" />
<title>{t} — Boots</title>
<style>
  body {{ background: #121212; color: #f5f5f5; font-family: -apple-system, BlinkMacSystemFont, sans-serif; display: flex; align-items: center; justify-content: center; height: 100vh; margin: 0; }}
  .card {{ background: #1c1c1c; border: 1px solid #303030; border-radius: 18px; padding: 32px; max-width: 420px; text-align: center; }}
  .badge {{ width: 44px; height: 44px; border-radius: 999px; background: {accent}22; color: {accent}; display: inline-flex; align-items: center; justify-content: center; font-size: 22px; font-weight: 700; margin-bottom: 14px; }}
  h1 {{ font-size: 20px; margin: 0 0 10px; font-weight: 600; }}
  p {{ color: #afafaf; font-size: 14px; line-height: 1.5; margin: 0; }}
</style>
</head>
<body><div class="card"><div class="badge">{symbol}</div><h1>{t}</h1><p>{m}</p></div></body>
</html>"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ModelRegistry;
    use std::path::PathBuf;

    async fn test_state(env_cid: Option<&str>, env_sec: Option<&str>) -> AppState {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::db::run_migrations(&pool).await.unwrap();
        let cfg = crate::config::Config {
            listen: "127.0.0.1:0".into(),
            data_dir: PathBuf::from("./data"),
            jwt_secret: "test-jwt-secret".into(),
            connector_secret: None,
            google_oauth_client_id: env_cid.map(str::to_string),
            google_oauth_client_secret: env_sec.map(str::to_string),
            openrouter_api_key: None,
            default_chat_model: "openai/gpt-4o-mini".into(),
            allow_registration: true,
            join_password: None,
            public_url: None,
            setup_complete: false,
        };
        let models = ModelRegistry::load(None).unwrap();
        AppState::new(
            pool,
            cfg,
            models,
            crate::model_settings::GlobalModelSettings::default(),
        )
    }

    #[test]
    fn masks_long_google_client_ids() {
        let masked = mask_client_id("1234567890-abcdef.apps.googleusercontent.com");
        assert!(masked.starts_with("1234567890"));
        assert!(masked.contains('…'));
        assert!(masked.ends_with("leusercontent.com"));
        assert_eq!(mask_client_id("short-id"), "short-id");
    }

    #[tokio::test]
    async fn shared_google_oauth_prefers_saved_then_env_fallback() {
        let state = test_state(Some("env-client-id"), Some("env-secret")).await;
        let st = google_oauth_status(&state).await;
        assert!(st.configured);
        assert_eq!(st.source, "env");

        save_shared_google_oauth(&state, "saved-client-id", "saved-secret")
            .await
            .unwrap();
        let (cid, sec, src) = load_shared_google_oauth(&state).await.unwrap();
        assert_eq!(
            (cid.as_str(), sec.as_str(), src),
            ("saved-client-id", "saved-secret", "saved")
        );

        sqlx::query("DELETE FROM server_settings WHERE key = ?")
            .bind(GOOGLE_OAUTH_SETTING_KEY)
            .execute(&state.pool)
            .await
            .unwrap();
        let (cid2, sec2, src2) = load_shared_google_oauth(&state).await.unwrap();
        assert_eq!(
            (cid2.as_str(), sec2.as_str(), src2),
            ("env-client-id", "env-secret", "env")
        );
    }

    #[test]
    fn mcp_sign_in_returns_to_an_address_the_service_accepts() {
        let path = "v1/connectors/oauth/callback";
        for base in ["https://boots.example", "http://127.0.0.1:8080", "http://localhost:3000"] {
            let expected = (format!("{base}/{path}"), false);
            assert_eq!(mcp_redirect_uri(base, "0.0.0.0:8080"), expected);
        }
        assert_eq!(
            mcp_redirect_uri("http://192.168.1.20:9000", "0.0.0.0:9000"),
            (format!("http://localhost:9000/{path}"), true)
        );
    }

    #[tokio::test]
    async fn mcp_sign_in_connects_reconnects_and_refreshes_once() {
        use std::sync::atomic::Ordering::SeqCst;

        let state = test_state(None, None).await;
        let owner = new_entity_id();
        let other = new_entity_id();
        for id in [&owner, &other] {
            sqlx::query("INSERT INTO principals (id, created_at) VALUES (?, 1)")
                .bind(entity_id_bytes(id).as_slice())
                .execute(&state.pool)
                .await
                .unwrap();
        }
        let (base, fake) = crate::connectors::mcp::tests::fake_server().await;
        let sign_in = async || {
            let body: StartOAuthBody = serde_json::from_value(json!({
                "mcp_url": format!("{base}/mcp"), "label": "My server"
            }))
            .unwrap();
            let response = start_mcp_oauth(&state, &owner, &HeaderMap::new(), body).await;
            assert_eq!(response.status(), StatusCode::OK);
            let bytes = axum::body::to_bytes(response.into_body(), 10_000).await.unwrap();
            let started: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let url = url::Url::parse(started["authorization_url"].as_str().unwrap()).unwrap();
            let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
            // The query the server put into its own URL has to survive.
            assert_eq!(query["tenant"], "1");
            assert_eq!(query["code_challenge_method"], "S256");
            assert_eq!(query["scope"], "read write");
            query["state"].clone()
        };
        let answer = |token: &str| OAuthCallbackQuery {
            state: Some(token.into()),
            code: Some("code-1".into()),
            error: None,
            error_description: None,
        };

        let token = sign_in().await;
        // Nobody else can finish the sign-in, and it works only once.
        assert!(finish_oauth(&state, answer(&token), Some(&other)).await.is_err());
        let first = finish_oauth(&state, answer(&token), Some(&owner)).await.unwrap();
        assert_eq!((first.name.as_str(), first.account_label.as_str()), ("My server", "Fake (1 tools)"));
        assert!(finish_oauth(&state, answer(&token), None).await.is_err());

        let again = finish_oauth(&state, answer(&sign_in().await), None).await.unwrap();
        assert_eq!(first.id, again.id);

        // Two bots use an expired token at the same time. Only one refresh may happen.
        let row = load_connector(&state, &owner, &first.id).await.unwrap();
        let mut secrets: ConnectorSecrets =
            decrypt_json(&state.config, &row.credentials_enc).unwrap();
        secrets.token_expires_at = Some(1);
        sqlx::query("UPDATE connectors SET credentials_enc = ?")
            .bind(encrypt_json(&state.config, &secrets).unwrap())
            .execute(&state.pool)
            .await
            .unwrap();
        let row = load_connector(&state, &owner, &first.id).await.unwrap();
        let client = http_client();
        let refresh = || resolve_fresh_secrets(&state.pool, &state.config, &client, &row);
        let (a, b) = tokio::join!(refresh(), refresh());
        assert_eq!(a.unwrap().refresh_token.as_deref(), Some("refresh-1"));
        assert_eq!(b.unwrap().refresh_token.as_deref(), Some("refresh-1"));
        assert_eq!(fake.refreshed.load(SeqCst), 1);
    }
}
