//! Services with their own code. Simple REST services belong to `connectors/rest/catalog`.

pub mod cloud_infra;
pub mod code_hosts;
pub mod communication;
pub mod data_finance;
pub mod google;
pub mod knowledge;
pub mod microsoft;
pub mod packages;
pub mod project_mgmt;
pub mod social_media;

use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::connectors::rest;
use crate::connectors::mcp::{format_mcp_label, McpServer};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets, validate_http_url};
use crate::connectors::tools::ToolDefinition;

// Re-export helpers so existing imports (`crate::connectors::providers::...`) keep working.
pub use crate::connectors::http::{http_client, sanitize_tenant_id};
pub use crate::connectors::oauth::{
    build_oauth_authorize_url, exchange_oauth_code, resolve_fresh_secrets,
};

/// Asks each provider module in turn. The one that knows the provider returns `Some`.
macro_rules! dispatch {
    ($function:ident($($arg:expr),*)) => {
        dispatch!(@ $function($($arg),*) rest google microsoft code_hosts project_mgmt
            communication cloud_infra knowledge packages data_finance social_media)
    };
    (@ $function:ident $args:tt $($module:ident)*) => {
        // Boxed, so the caller does not hold the state of every provider at once.
        $(if let Some(result) = Box::pin($module::$function $args).await {
            return result;
        })*
    };
}

#[derive(Debug, Clone)]
pub struct VerificationOutcome {
    pub account_label: String,
    pub config: ConnectorConfig,
}

#[derive(Debug, Clone)]
pub struct ProviderToolSpec {
    pub def: ToolDefinition,
    pub is_write: bool,
}

pub fn make_tool(
    name: &str,
    description: &str,
    parameters: Value,
    is_write: bool,
) -> ProviderToolSpec {
    ProviderToolSpec {
        def: crate::connectors::tools::fn_def(name, description, parameters),
        is_write,
    }
}

/// Everything about a provider that never changes while the server runs. Building it once
/// matters: the catalog has hundreds of entries and used to be rebuilt for each lookup.
struct Registry {
    entries: Vec<ConnectorCatalogEntry>,
    index: HashMap<String, usize>,
    tools: HashMap<String, Vec<ProviderToolSpec>>,
}

static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    let entries: Vec<_> = [
        google::catalog(),
        microsoft::catalog(),
        code_hosts::catalog(),
        project_mgmt::catalog(),
        communication::catalog(),
        cloud_infra::catalog(),
        knowledge::catalog(),
        packages::catalog(),
        data_finance::catalog(),
        social_media::catalog(),
        rest::catalog(),
        vec![custom_mcp_entry()],
    ]
    .into_iter()
    .flatten()
    .collect();
    Registry {
        index: entries.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect(),
        tools: entries.iter().map(|e| (e.id.clone(), build_tools(&e.id))).collect(),
        entries,
    }
});

pub fn all_provider_catalog_entries() -> &'static [ConnectorCatalogEntry] {
    &REGISTRY.entries
}

pub fn provider_entry(provider: &str) -> Option<&'static ConnectorCatalogEntry> {
    REGISTRY.index.get(provider).map(|&i| &REGISTRY.entries[i])
}

pub fn tools_for_provider(provider: &str) -> &'static [ProviderToolSpec] {
    REGISTRY.tools.get(provider).map_or(&[], Vec::as_slice)
}

pub fn custom_mcp_entry() -> ConnectorCatalogEntry {
    ConnectorCatalogEntry {
        id: "mcp".into(),
        name: "Custom MCP Server".into(),
        category: "Custom".into(),
        description: "Connect any HTTP / Streamable HTTP Model Context Protocol server (public, self-hosted, or vendor endpoint).".into(),
        accent_hex: "#ff9310".into(),
        auth_methods: vec!["mcp_http".into()],
        supports_write: true,
        allow_multiple: true,
        requires_token: false,
        token_label: "Bearer token (optional)".into(),
        token_placeholder: "Optional secret token".into(),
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
        setup_hint: "Enter any MCP Streamable HTTP JSON-RPC endpoint URL (e.g. https://mcp.deepwiki.com/mcp or http://127.0.0.1:9000/mcp). Boots calls initialize and tools/list to expose its tools automatically.".into(),
        default_scopes: vec![],
        capabilities: vec!["Auto-discover remote MCP tools".into()],
        write_capabilities: vec!["Invoke remote tool calls".into()],
        tags: vec!["mcp".into(), "custom".into(), "http".into(), "sse".into(), "jsonrpc".into()],
        docs_url: Some("https://modelcontextprotocol.io/".into()),
    }
}

fn build_tools(provider: &str) -> Vec<ProviderToolSpec> {
    [
        google::tools,
        microsoft::tools,
        code_hosts::tools,
        project_mgmt::tools,
        communication::tools,
        cloud_infra::tools,
        knowledge::tools,
        packages::tools,
        data_finance::tools,
        social_media::tools,
        rest::tools,
    ]
    .iter()
    .find_map(|tools| tools(provider))
    .unwrap_or_default()
}

pub fn count_tools_for_provider(
    provider: &str,
    allow_write: bool,
    config: &ConnectorConfig,
) -> usize {
    if provider == "mcp" {
        return config.mcp_tools.len();
    }
    tools_for_provider(provider)
        .iter()
        .filter(|t| allow_write || !t.is_write)
        .count()
}

pub async fn verify_connector(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> anyhow::Result<VerificationOutcome> {
    if provider == "mcp" {
        let raw_url = config
            .mcp_url
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("MCP server URL is required"))?;
        let mcp_url = validate_http_url(raw_url)?;
        let token = secrets
            .bearer_token
            .as_deref()
            .or(secrets.access_token.as_deref())
            .filter(|s| !s.trim().is_empty());
        let server = McpServer {
            client,
            url: &mcp_url,
            token,
            auth_header: config.mcp_auth_header.as_deref(),
        };
        let (server_name, discovered) = server.discover_tools().await?;
        let count = discovered.len();
        let mut next_config = config.clone();
        next_config.mcp_url = Some(mcp_url.clone());
        next_config.mcp_tools = discovered;
        return Ok(VerificationOutcome {
            account_label: format_mcp_label(server_name, &mcp_url, count),
            config: next_config,
        });
    }

    dispatch!(verify(client, provider, secrets, config));
    anyhow::bail!("unsupported connector provider: {provider}")
}

pub async fn execute_provider_tool(
    client: &Client,
    provider: &str,
    tool_name: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    args: &Value,
) -> anyhow::Result<Value> {
    dispatch!(execute(client, provider, tool_name, secrets, config, args));
    anyhow::bail!("unknown tool '{tool_name}' for provider '{provider}'")
}
