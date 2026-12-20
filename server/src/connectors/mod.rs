pub mod providers;
pub mod tools;

use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::HashMap;

use crate::config::Config;
use crate::ids::entity_id_to_string;

pub const ALL_PROVIDERS: [&str; 9] = [
    "gmail",
    "outlook",
    "github",
    "google_calendar",
    "google_drive",
    "notion",
    "linear",
    "slack",
    "mcp",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorCatalogEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub accent_hex: String,
    pub auth_methods: Vec<String>,
    pub supports_write: bool,
    pub allow_multiple: bool,
    pub token_label: String,
    pub token_placeholder: String,
    pub setup_hint: String,
    pub default_scopes: Vec<String>,
    pub capabilities: Vec<String>,
    pub write_capabilities: Vec<String>,
}

pub fn provider_catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "gmail".into(),
            name: "Gmail".into(),
            category: "Email".into(),
            description: "Search inbox, read email threads, create drafts, and send replies."
                .into(),
            accent_hex: "#ea4335".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Connect via Google OAuth 2.0 (Client ID + Secret with Gmail scopes) or paste a Google OAuth access token. Add the redirect URI below to your Google Cloud OAuth client.".into(),
            default_scopes: vec![
                "https://www.googleapis.com/auth/gmail.readonly".into(),
                "https://www.googleapis.com/auth/gmail.compose".into(),
                "https://www.googleapis.com/auth/gmail.send".into(),
            ],
            capabilities: vec![
                "Search inbox (from:, subject:, is:unread)".into(),
                "Read full messages".into(),
            ],
            write_capabilities: vec!["Create drafts".into(), "Send emails".into()],
        },
        ConnectorCatalogEntry {
            id: "outlook".into(),
            name: "Outlook".into(),
            category: "Email".into(),
            description: "Microsoft 365 & Outlook mail: search inbox, read threads, draft, and send."
                .into(),
            accent_hex: "#0078d4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "Microsoft Graph access token".into(),
            token_placeholder: "eyJ0eXAiOiJKV1Qi…".into(),
            setup_hint: "Connect via Microsoft Entra OAuth 2.0 (Mail.Read / Mail.Send) or paste a Graph API access token. Optional tenant ID defaults to 'common'.".into(),
            default_scopes: vec![
                "offline_access".into(),
                "User.Read".into(),
                "Mail.Read".into(),
                "Mail.ReadWrite".into(),
                "Mail.Send".into(),
            ],
            capabilities: vec!["Search Outlook mail".into(), "Read messages".into()],
            write_capabilities: vec!["Create drafts".into(), "Send emails".into()],
        },
        ConnectorCatalogEntry {
            id: "github".into(),
            name: "GitHub".into(),
            category: "Developer".into(),
            description: "Browse repositories, search code, inspect pull requests, and manage issues."
                .into(),
            accent_hex: "#f0f0f0".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "Personal Access Token".into(),
            token_placeholder: "ghp_… or github_pat_…".into(),
            setup_hint: "Create a fine-grained or classic GitHub PAT with repo read access (add Issues write only if you enable write actions), or connect with a GitHub OAuth app.".into(),
            default_scopes: vec!["repo".into(), "read:user".into()],
            capabilities: vec![
                "List repositories".into(),
                "List issues & pull requests".into(),
                "Read issue/PR details".into(),
                "Search code".into(),
            ],
            write_capabilities: vec!["Create issues".into()],
        },
        ConnectorCatalogEntry {
            id: "google_calendar".into(),
            name: "Google Calendar".into(),
            category: "Productivity".into(),
            description: "View upcoming events, check your schedule, and create calendar invites."
                .into(),
            accent_hex: "#4285f4".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Connect via Google OAuth 2.0 (Calendar API enabled) or paste an OAuth access token with calendar scopes.".into(),
            default_scopes: vec![
                "https://www.googleapis.com/auth/calendar.readonly".into(),
                "https://www.googleapis.com/auth/calendar.events".into(),
            ],
            capabilities: vec!["List & search events".into()],
            write_capabilities: vec!["Create calendar events".into()],
        },
        ConnectorCatalogEntry {
            id: "google_drive".into(),
            name: "Google Drive".into(),
            category: "Productivity".into(),
            description: "Search files and read content from Google Docs, Sheets, and Drive files."
                .into(),
            accent_hex: "#34a853".into(),
            auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: false,
            allow_multiple: false,
            token_label: "OAuth access token".into(),
            token_placeholder: "ya29.…".into(),
            setup_hint: "Connect via Google OAuth 2.0 (Drive API enabled, drive.readonly) or paste a Drive access token.".into(),
            default_scopes: vec!["https://www.googleapis.com/auth/drive.readonly".into()],
            capabilities: vec!["Search Drive files".into(), "Read Docs, Sheets & text".into()],
            write_capabilities: vec![],
        },
        ConnectorCatalogEntry {
            id: "notion".into(),
            name: "Notion".into(),
            category: "Productivity".into(),
            description: "Search your workspace, read pages and wikis, and append new notes."
                .into(),
            accent_hex: "#e5e5e5".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "Internal integration token".into(),
            token_placeholder: "ntn_… or secret_…".into(),
            setup_hint: "Create an internal integration at notion.so/profile/integrations, share the pages you want Boots to access, and paste the token.".into(),
            default_scopes: vec![],
            capabilities: vec!["Search pages & databases".into(), "Read page content".into()],
            write_capabilities: vec!["Append blocks to pages".into()],
        },
        ConnectorCatalogEntry {
            id: "linear".into(),
            name: "Linear".into(),
            category: "Productivity".into(),
            description: "Query issues, track sprints and roadmaps, and create new tasks.".into(),
            accent_hex: "#5e6ad2".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "Personal API key".into(),
            token_placeholder: "lin_api_…".into(),
            setup_hint: "Generate a Personal API key in Linear → Settings → Account → Security & Access → API, or connect with a Linear OAuth app.".into(),
            default_scopes: vec!["read".into(), "write".into()],
            capabilities: vec!["List & search issues".into()],
            write_capabilities: vec!["Create issues".into()],
        },
        ConnectorCatalogEntry {
            id: "slack".into(),
            name: "Slack".into(),
            category: "Communication".into(),
            description: "List channels, read recent conversation history, and post updates.".into(),
            accent_hex: "#e01e5a".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true,
            allow_multiple: false,
            token_label: "Bot or user token".into(),
            token_placeholder: "xoxb-… or xoxp-…".into(),
            setup_hint: "Create a Slack app with channels:read, channels:history (and chat:write for posting), install it to your workspace, and paste the token.".into(),
            default_scopes: vec![
                "channels:read".into(),
                "channels:history".into(),
                "chat:write".into(),
            ],
            capabilities: vec!["List channels".into(), "Read channel history".into()],
            write_capabilities: vec!["Post messages".into()],
        },
        ConnectorCatalogEntry {
            id: "mcp".into(),
            name: "Custom MCP Server".into(),
            category: "Custom".into(),
            description: "Connect any HTTP Model Context Protocol server (Jira, AgentMail, IMAP bridge, internal tools)."
                .into(),
            accent_hex: "#ff9310".into(),
            auth_methods: vec!["mcp_http".into()],
            supports_write: true,
            allow_multiple: true,
            token_label: "Bearer token (optional)".into(),
            token_placeholder: "Optional secret token".into(),
            setup_hint: "Enter your MCP HTTP/JSON-RPC endpoint URL (e.g. https://mcp.example.com/mcp). Boots calls initialize and tools/list to expose its tools automatically.".into(),
            default_scopes: vec![],
            capabilities: vec!["Auto-discover remote MCP tools".into()],
            write_capabilities: vec!["Invoke remote tool calls".into()],
        },
    ]
}

pub fn catalog_entry(provider: &str) -> Option<ConnectorCatalogEntry> {
    provider_catalog().into_iter().find(|e| e.id == provider)
}

pub fn is_valid_provider(provider: &str) -> bool {
    ALL_PROVIDERS.contains(&provider)
}

/// Encrypted secret fields stored inside `connectors.credentials_enc`.
/// Never serialized to API responses.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectorSecrets {
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub token_expires_at: Option<i64>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub bearer_token: Option<String>,
}

/// Cached discovered MCP tool definition stored inside `config_json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredMcpTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub input_schema: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectorConfig {
    #[serde(default)]
    pub mcp_url: Option<String>,
    #[serde(default)]
    pub mcp_tools: Vec<DiscoveredMcpTool>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub client_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorView {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub category: String,
    pub status: String,
    pub account_label: Option<String>,
    pub auth_kind: String,
    pub enabled: bool,
    pub enabled_for_bot: bool,
    pub allow_write: bool,
    pub supports_write: bool,
    pub tools_count: usize,
    pub mcp_url: Option<String>,
    pub last_error: Option<String>,
    pub last_checked_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ConnectorDbRow {
    pub id: Vec<u8>,
    pub provider: String,
    pub label: String,
    pub status: String,
    pub account_label: Option<String>,
    pub auth_kind: String,
    pub credentials_enc: String,
    pub config_json: String,
    pub enabled: i64,
    pub allow_write: i64,
    pub last_error: Option<String>,
    pub last_checked_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ConnectorDbRow {
    pub fn parsed_config(&self) -> ConnectorConfig {
        serde_json::from_str(&self.config_json).unwrap_or_default()
    }

    pub fn into_view(self, bot_overrides: &HashMap<String, bool>) -> anyhow::Result<ConnectorView> {
        let id = entity_id_to_string(&self.id)?;
        let entry = catalog_entry(&self.provider);
        let category = entry
            .as_ref()
            .map(|e| e.category.clone())
            .unwrap_or_else(|| "Custom".into());
        let supports_write = entry.as_ref().is_some_and(|e| e.supports_write);
        let config = self.parsed_config();
        let allow_write = self.allow_write != 0;
        let tools_count = tools::count_tools_for_connector(&self.provider, allow_write, &config);
        let enabled = self.enabled != 0;
        let enabled_for_bot = bot_overrides.get(&id).copied().unwrap_or(true);
        Ok(ConnectorView {
            id,
            provider: self.provider,
            label: self.label,
            category,
            status: self.status,
            account_label: self.account_label,
            auth_kind: self.auth_kind,
            enabled,
            enabled_for_bot,
            allow_write,
            supports_write,
            tools_count,
            mcp_url: config.mcp_url,
            last_error: self.last_error,
            last_checked_at: self.last_checked_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub async fn load_bot_overrides(
    pool: &SqlitePool,
    bot_id: &[u8],
) -> sqlx::Result<HashMap<String, bool>> {
    let rows: Vec<(Vec<u8>, i64)> =
        sqlx::query_as("SELECT connector_id, enabled FROM bot_connectors WHERE bot_id = ?")
            .bind(bot_id)
            .fetch_all(pool)
            .await?;
    let mut map = HashMap::with_capacity(rows.len());
    for (cid, en) in rows {
        if let Ok(id_str) = entity_id_to_string(&cid) {
            map.insert(id_str, en != 0);
        }
    }
    Ok(map)
}

pub async fn load_active_for_bot(
    pool: &SqlitePool,
    principal_id: &[u8],
    bot_id: &[u8],
) -> sqlx::Result<Vec<ConnectorDbRow>> {
    let all: Vec<ConnectorDbRow> = sqlx::query_as(
        r#"
        SELECT id, provider, label, status, account_label,
               auth_kind, credentials_enc, config_json, enabled, allow_write,
               last_error, last_checked_at, created_at, updated_at
        FROM connectors
        WHERE owner_principal_id = ? AND enabled = 1 AND status = 'connected'
        ORDER BY created_at ASC
        "#,
    )
    .bind(principal_id)
    .fetch_all(pool)
    .await?;

    let overrides = load_bot_overrides(pool, bot_id).await?;
    Ok(all
        .into_iter()
        .filter(|row| {
            entity_id_to_string(&row.id)
                .ok()
                .and_then(|id| overrides.get(&id).copied())
                .unwrap_or(true)
        })
        .collect())
}

// ---------------------------------------------------------------------------
// AES-256-GCM encryption for credentials at rest
// ---------------------------------------------------------------------------

fn derive_key(config: &Config) -> LessSafeKey {
    let secret = config
        .connector_secret
        .as_deref()
        .unwrap_or(&config.jwt_secret);
    let mut material = Vec::with_capacity(secret.len() + 32);
    material.extend_from_slice(b"boots-connector-aes256gcm-v1:");
    material.extend_from_slice(secret.as_bytes());
    let key_bytes = digest(&SHA256, &material);
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes.as_ref()).expect("valid AES-256 key");
    LessSafeKey::new(unbound)
}

pub fn encrypt_json<T: Serialize>(config: &Config, value: &T) -> anyhow::Result<String> {
    let plaintext = serde_json::to_vec(value).context("serialize secret payload")?;
    encrypt_bytes(config, &plaintext)
}

pub fn decrypt_json<T: for<'de> Deserialize<'de>>(
    config: &Config,
    encoded: &str,
) -> anyhow::Result<T> {
    let plaintext = decrypt_bytes(config, encoded)?;
    serde_json::from_slice(&plaintext).context("decode secret payload")
}

pub fn encrypt_bytes(config: &Config, plaintext: &[u8]) -> anyhow::Result<String> {
    let key = derive_key(config);
    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| anyhow::anyhow!("CSPRNG failed"))?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| anyhow::anyhow!("encryption failed"))?;
    let mut combined = Vec::with_capacity(NONCE_LEN + in_out.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&in_out);
    Ok(BASE64.encode(combined))
}

pub fn decrypt_bytes(config: &Config, encoded: &str) -> anyhow::Result<Vec<u8>> {
    let combined = BASE64
        .decode(encoded.trim().as_bytes())
        .context("decode base64 secret")?;
    if combined.len() <= NONCE_LEN {
        anyhow::bail!("ciphertext too short");
    }
    let (nonce_slice, cipher_slice) = combined.split_at(NONCE_LEN);
    let nonce_bytes: [u8; NONCE_LEN] = nonce_slice.try_into().context("invalid nonce")?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let key = derive_key(config);
    let mut in_out = cipher_slice.to_vec();
    let plaintext = key
        .open_in_place(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| anyhow::anyhow!("decryption failed (wrong key or corrupted secret)"))?;
    Ok(plaintext.to_vec())
}

pub fn validate_http_url(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        anyhow::bail!("URL cannot be empty or contain control characters");
    }
    let parsed = url::Url::parse(trimmed).context("invalid URL")?;
    match parsed.scheme() {
        "https" | "http" => {}
        other => anyhow::bail!("unsupported URL scheme '{other}' (use https:// or http://)"),
    }
    if parsed.host_str().is_none() {
        anyhow::bail!("URL must include a host");
    }
    Ok(parsed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_config(secret: &str) -> Config {
        Config {
            listen: "127.0.0.1:0".into(),
            data_dir: PathBuf::from("./data"),
            jwt_secret: secret.into(),
            connector_secret: None,
            google_oauth_client_id: None,
            google_oauth_client_secret: None,
            openrouter_api_key: None,
            default_chat_model: "openai/gpt-4o-mini".into(),
            pairing_auto_approve: true,
            public_url: None,
            setup_complete: false,
        }
    }

    #[test]
    fn catalog_covers_all_providers_uniquely() {
        let cat = provider_catalog();
        assert_eq!(cat.len(), ALL_PROVIDERS.len());
        for p in ALL_PROVIDERS {
            assert!(cat.iter().any(|e| e.id == p), "missing {p}");
        }
    }

    #[test]
    fn encrypt_decrypt_roundtrip_and_tamper_detection() {
        let cfg = test_config("super-secret-jwt-key");
        let payload = ConnectorSecrets {
            access_token: Some("ghp_example123".into()),
            refresh_token: Some("ref_456".into()),
            ..Default::default()
        };
        let enc1 = encrypt_json(&cfg, &payload).unwrap();
        let enc2 = encrypt_json(&cfg, &payload).unwrap();
        assert_ne!(enc1, enc2, "random nonces must produce distinct ciphertexts");

        let dec: ConnectorSecrets = decrypt_json(&cfg, &enc1).unwrap();
        assert_eq!(dec.access_token.as_deref(), Some("ghp_example123"));
        assert_eq!(dec.refresh_token.as_deref(), Some("ref_456"));

        let wrong_cfg = test_config("different-secret");
        assert!(decrypt_json::<ConnectorSecrets>(&wrong_cfg, &enc1).is_err());

        let mut tampered = BASE64.decode(&enc1).unwrap();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decrypt_bytes(&cfg, &BASE64.encode(tampered)).is_err());
    }

    #[test]
    fn validate_http_url_rejects_bad_schemes() {
        assert!(validate_http_url("https://mcp.example.com/mcp").is_ok());
        assert!(validate_http_url("http://127.0.0.1:9000/mcp").is_ok());
        assert!(validate_http_url("file:///etc/passwd").is_err());
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("not-a-url").is_err());
    }

    #[tokio::test]
    async fn sqlite_migration_constraints_and_bot_overrides() {
        use crate::ids::{entity_id_bytes, new_entity_id, now_unix};
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .after_connect(|conn, _| {
                Box::pin(async move {
                    sqlx::query("PRAGMA foreign_keys = ON")
                        .execute(&mut *conn)
                        .await?;
                    Ok(())
                })
            })
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::db::run_migrations(&pool).await.unwrap();

        let now = now_unix();
        let principal = new_entity_id();
        let bot = new_entity_id();
        sqlx::query("INSERT INTO principals (id, display_name, created_at) VALUES (?, 'Tester', ?)")
            .bind(entity_id_bytes(&principal).as_slice())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO bots (id, owner_principal_id, name, instructions, created_at) VALUES (?, ?, 'Bot', 'Help', ?)",
        )
        .bind(entity_id_bytes(&bot).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();

        let cfg = test_config("sqlite-test-secret");
        let enc = encrypt_json(
            &cfg,
            &ConnectorSecrets {
                access_token: Some("tok".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let gh1 = new_entity_id();
        let gh2 = new_entity_id();
        sqlx::query(
            r#"
            INSERT INTO connectors (
                id, owner_principal_id, provider, label, status, auth_kind,
                credentials_enc, config_json, enabled, allow_write, created_at, updated_at
            ) VALUES (?, ?, 'github', 'GitHub', 'connected', 'token', ?, '{}', 1, 0, ?, ?)
            "#,
        )
        .bind(entity_id_bytes(&gh1).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .bind(&enc)
        .bind(now)
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();

        // Duplicate built-in provider for same principal must fail.
        let dup_res = sqlx::query(
            r#"
            INSERT INTO connectors (
                id, owner_principal_id, provider, label, status, auth_kind,
                credentials_enc, config_json, enabled, allow_write, created_at, updated_at
            ) VALUES (?, ?, 'github', 'GitHub 2', 'connected', 'token', ?, '{}', 1, 0, ?, ?)
            "#,
        )
        .bind(entity_id_bytes(&gh2).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .bind(&enc)
        .bind(now)
        .bind(now)
        .execute(&pool)
        .await;
        assert!(dup_res.is_err());

        // Multiple custom MCP servers for same principal must succeed.
        for label in ["MCP One", "MCP Two"] {
            let cid = new_entity_id();
            sqlx::query(
                r#"
                INSERT INTO connectors (
                    id, owner_principal_id, provider, label, status, auth_kind,
                    credentials_enc, config_json, enabled, allow_write, created_at, updated_at
                ) VALUES (?, ?, 'mcp', ?, 'connected', 'mcp_http', ?, '{"mcp_url":"https://example.com/mcp"}', 1, 0, ?, ?)
                "#,
            )
            .bind(entity_id_bytes(&cid).as_slice())
            .bind(entity_id_bytes(&principal).as_slice())
            .bind(label)
            .bind(&enc)
            .bind(now)
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
        }

        // All 3 connectors active by default.
        let active = load_active_for_bot(
            &pool,
            entity_id_bytes(&principal).as_slice(),
            entity_id_bytes(&bot).as_slice(),
        )
        .await
        .unwrap();
        assert_eq!(active.len(), 3);

        // Disable GitHub specifically for this bot.
        sqlx::query("INSERT INTO bot_connectors (bot_id, connector_id, enabled) VALUES (?, ?, 0)")
            .bind(entity_id_bytes(&bot).as_slice())
            .bind(entity_id_bytes(&gh1).as_slice())
            .execute(&pool)
            .await
            .unwrap();
        let active_after = load_active_for_bot(
            &pool,
            entity_id_bytes(&principal).as_slice(),
            entity_id_bytes(&bot).as_slice(),
        )
        .await
        .unwrap();
        assert_eq!(active_after.len(), 2);
        assert!(active_after.iter().all(|c| c.provider == "mcp"));

        // Deleting connector cascades bot_connectors.
        sqlx::query("DELETE FROM connectors WHERE id = ?")
            .bind(entity_id_bytes(&gh1).as_slice())
            .execute(&pool)
            .await
            .unwrap();
        let override_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bot_connectors")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(override_count, 0);
    }
}
