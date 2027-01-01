//! Services that bots can use. Read the README in this folder first.

pub mod catalog;
pub mod crypto;
pub mod http;
pub mod mcp;
pub mod oauth;
pub mod providers;
pub mod rest;
pub mod tools;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::HashMap;

use crate::ids::entity_id_to_string;

// Re-export core helpers to keep existing imports across `server/src/` intact.
pub use catalog::{catalog_entry, is_valid_provider, mcp_presets, provider_catalog};
pub use crypto::{decrypt_json, encrypt_json};
pub use http::validate_http_url;
pub use mcp::directory::McpPresetEntry;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectorCatalogEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub accent_hex: String,
    pub auth_methods: Vec<String>,
    pub supports_write: bool,
    pub allow_multiple: bool,
    pub requires_token: bool,
    pub token_label: String,
    pub token_placeholder: String,
    pub requires_base_url: bool,
    pub optional_base_url: bool,
    pub base_url_label: Option<String>,
    pub base_url_placeholder: Option<String>,
    pub default_base_url: Option<String>,
    pub requires_username: bool,
    pub username_label: Option<String>,
    pub username_placeholder: Option<String>,
    pub requires_secondary_secret: bool,
    pub secondary_secret_label: Option<String>,
    pub secondary_secret_placeholder: Option<String>,
    pub setup_hint: String,
    pub default_scopes: Vec<String>,
    pub capabilities: Vec<String>,
    pub write_capabilities: Vec<String>,
    pub tags: Vec<String>,
    pub docs_url: Option<String>,
}

impl Default for ConnectorCatalogEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            category: "Custom".into(),
            description: String::new(),
            accent_hex: "#888888".into(),
            auth_methods: vec!["token".into()],
            supports_write: false,
            allow_multiple: false,
            requires_token: true,
            token_label: "API key or token".into(),
            token_placeholder: "Paste token…".into(),
            requires_base_url: false,
            optional_base_url: false,
            base_url_label: None,
            base_url_placeholder: None,
            default_base_url: None,
            requires_username: false,
            username_label: None,
            username_placeholder: None,
            requires_secondary_secret: false,
            secondary_secret_label: None,
            secondary_secret_placeholder: None,
            setup_hint: String::new(),
            default_scopes: Vec::new(),
            capabilities: Vec::new(),
            write_capabilities: Vec::new(),
            tags: Vec::new(),
            docs_url: None,
        }
    }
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
    #[serde(default)]
    pub secondary_secret: Option<String>,
    /// Present when a remote MCP server was connected by signing in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_oauth: Option<mcp::oauth::McpOAuth>,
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
    pub mcp_auth_header: Option<String>,
    #[serde(default)]
    pub mcp_preset_id: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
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
    pub mcp_preset_id: Option<String>,
    pub base_url: Option<String>,
    pub username: Option<String>,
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
            mcp_preset_id: config.mcp_preset_id,
            base_url: config.base_url,
            username: config.username,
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

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn test_config(secret: &str) -> crate::config::Config {
        crate::config::Config {
            listen: "127.0.0.1:0".into(),
            data_dir: PathBuf::from("./data"),
            jwt_secret: secret.into(),
            connector_secret: None,
            google_oauth_client_id: None,
            google_oauth_client_secret: None,
            openrouter_api_key: None,
            default_chat_model: "openai/gpt-4o-mini".into(),
            allow_registration: true,
            join_password: None,
            public_url: None,
            setup_complete: false,
        }
    }

    #[test]
    fn catalog_and_mcp_directory_have_unique_ids_and_valid_urls() {
        let cat = provider_catalog();
        assert!(cat.len() >= 80, "expected large native catalog, got {}", cat.len());
        let mut seen = HashSet::new();
        for entry in cat {
            assert!(seen.insert(entry.id.clone()), "duplicate provider id: {}", entry.id);
            if entry.id != "mcp" {
                let tools = providers::tools_for_provider(&entry.id);
                assert!(!tools.is_empty(), "provider '{}' has no tools", entry.id);
            }
        }
        assert!(seen.contains("mcp"));

        let mut tool_names = HashSet::new();
        for entry in cat {
            for t in providers::tools_for_provider(&entry.id) {
                assert!(
                    tool_names.insert(t.def.function.name.clone()),
                    "duplicate tool name: {}",
                    t.def.function.name
                );
            }
        }

        let presets = mcp_presets();
        assert!(presets.len() >= 40, "expected large MCP directory, got {}", presets.len());
        let mut preset_ids = HashSet::new();
        for preset in presets {
            assert!(preset_ids.insert(preset.id.clone()), "duplicate preset id: {}", preset.id);
            if !preset.url_template {
                assert!(
                    validate_http_url(&preset.url).is_ok(),
                    "invalid preset url for {}: {}",
                    preset.id,
                    preset.url
                );
            }
        }
    }

    #[test]
    fn encrypt_decrypt_roundtrip_and_tamper_detection() {
        let cfg = test_config("super-secret-jwt-key");
        let payload = ConnectorSecrets {
            access_token: Some("ghp_example123".into()),
            refresh_token: Some("ref_456".into()),
            secondary_secret: Some("sec_789".into()),
            ..Default::default()
        };
        let enc1 = encrypt_json(&cfg, &payload).unwrap();
        let enc2 = encrypt_json(&cfg, &payload).unwrap();
        assert_ne!(enc1, enc2, "random nonces must produce distinct ciphertexts");

        let dec: ConnectorSecrets = decrypt_json(&cfg, &enc1).unwrap();
        assert_eq!(dec.access_token.as_deref(), Some("ghp_example123"));
        assert_eq!(dec.refresh_token.as_deref(), Some("ref_456"));
        assert_eq!(dec.secondary_secret.as_deref(), Some("sec_789"));

        let wrong_cfg = test_config("different-secret");
        assert!(decrypt_json::<ConnectorSecrets>(&wrong_cfg, &enc1).is_err());

        let mut tampered = BASE64.decode(&enc1).unwrap();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(crypto::decrypt_bytes(&cfg, &BASE64.encode(tampered)).is_err());
    }

    #[test]
    fn validate_http_url_rejects_bad_schemes() {
        assert!(validate_http_url("https://mcp.example.com/mcp").is_ok());
        assert!(validate_http_url("http://127.0.0.1:9000/mcp").is_ok());
        assert!(validate_http_url("file:///etc/passwd").is_err());
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("not-a-url").is_err());
    }

    #[test]
    fn public_fetch_blocks_private_and_metadata_hosts() {
        assert!(http::validate_public_fetch_url("https://example.com/page").is_ok());
        assert!(http::validate_public_fetch_url("http://127.0.0.1:8080/").is_err());
        assert!(http::validate_public_fetch_url("http://169.254.169.254/latest/meta-data/").is_err());
        assert!(http::validate_public_fetch_url("http://10.0.0.1/").is_err());
        assert!(http::validate_public_fetch_url("http://192.168.1.5/").is_err());
        assert!(http::validate_public_fetch_url("http://localhost:3000/").is_err());
        assert!(http::validate_public_fetch_url("http://[::1]/").is_err());
    }

    #[test]
    fn mcp_sse_and_oauth_and_xml_helpers_work() {
        let direct = mcp::parse_json_or_sse_json(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#).unwrap();
        assert_eq!(direct.pointer("/result/ok").and_then(|v| v.as_bool()), Some(true));

        let sse = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[]}}\n\n";
        assert!(mcp::parse_json_or_sse_json(sse).unwrap().pointer("/result/tools").is_some());

        let url = oauth::build_oauth_authorize_url(
            "google_tasks",
            "cid-123",
            "https://bot.example.com/v1/connectors/oauth/callback",
            "state-xyz",
            None,
            false,
        )
        .unwrap();
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("tasks.readonly"));

        assert_eq!(providers::project_mgmt::linear_auth_header("lin_api_abc"), "lin_api_abc");
        assert_eq!(providers::project_mgmt::linear_auth_header("oauth_tok"), "Bearer oauth_tok");

        let rss = r#"<rss><channel><item><title><![CDATA[Hello &amp; World]]></title><link>https://example.com</link></item></channel></rss>"#;
        let items = http::split_xml_blocks(rss, "item");
        assert_eq!(items.len(), 1);
        assert_eq!(http::extract_xml_tag(items[0], "title").as_deref(), Some("Hello & World"));
        assert_eq!(http::strip_html_tags("<p>Hi<script>bad()</script> <b>there</b></p>"), "Hi there");
        assert!(http::extract_host_or_url("codeberg.org", "https").unwrap() == "https://codeberg.org");
        assert!(mcp::directory::find_mcp_preset("mcp_deepwiki").is_some());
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
        let wiki = new_entity_id();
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

        // New keyless public provider with auth_kind = 'none' must succeed.
        sqlx::query(
            r#"
            INSERT INTO connectors (
                id, owner_principal_id, provider, label, status, auth_kind,
                credentials_enc, config_json, enabled, allow_write, created_at, updated_at
            ) VALUES (?, ?, 'wikipedia', 'Wikipedia', 'connected', 'none', ?, '{}', 1, 0, ?, ?)
            "#,
        )
        .bind(entity_id_bytes(&wiki).as_slice())
        .bind(entity_id_bytes(&principal).as_slice())
        .bind(&enc)
        .bind(now)
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();

        // Duplicate built-in provider for same principal must still fail.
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

        // All 4 connectors active by default.
        let active = load_active_for_bot(
            &pool,
            entity_id_bytes(&principal).as_slice(),
            entity_id_bytes(&bot).as_slice(),
        )
        .await
        .unwrap();
        assert_eq!(active.len(), 4);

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
        assert_eq!(active_after.len(), 3);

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

    #[tokio::test]
    async fn migration_012_preserves_existing_rows_and_overrides() {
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

        let migrator = sqlx::migrate!("./migrations");
        // Run migrations 1..=11 manually before inserting legacy rows.
        for m in migrator.iter().filter(|m| m.version <= 11) {
            sqlx::query(&m.sql).execute(&pool).await.unwrap();
        }
        let now = now_unix();
        let principal = new_entity_id();
        let bot = new_entity_id();
        let conn_id = new_entity_id();
        sqlx::query("INSERT INTO principals (id, display_name, created_at) VALUES (?, 'Legacy', ?)")
            .bind(entity_id_bytes(&principal).as_slice())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO bots (id, owner_principal_id, name, instructions, created_at) VALUES (?, ?, 'B', 'H', ?)")
            .bind(entity_id_bytes(&bot).as_slice())
            .bind(entity_id_bytes(&principal).as_slice())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO connectors (id, owner_principal_id, provider, label, status, auth_kind, credentials_enc, config_json, enabled, allow_write, created_at, updated_at) VALUES (?, ?, 'github', 'GitHub', 'connected', 'token', 'abc', '{}', 1, 0, ?, ?)")
            .bind(entity_id_bytes(&conn_id).as_slice())
            .bind(entity_id_bytes(&principal).as_slice())
            .bind(now)
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO bot_connectors (bot_id, connector_id, enabled) VALUES (?, ?, 0)")
            .bind(entity_id_bytes(&bot).as_slice())
            .bind(entity_id_bytes(&conn_id).as_slice())
            .execute(&pool)
            .await
            .unwrap();

        // Now apply migration 12.
        let m12 = migrator.iter().find(|m| m.version == 12).unwrap();
        sqlx::query(&m12.sql).execute(&pool).await.unwrap();

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM connectors")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let ov_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bot_connectors")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(ov_count, 1);
    }
}
