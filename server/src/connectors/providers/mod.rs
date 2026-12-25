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

use crate::connectors::mcp::{format_mcp_label, mcp_discover_tools_with_header};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets, validate_http_url};
use crate::connectors::tools::ToolDefinition;

// Re-export helpers so existing imports (`crate::connectors::providers::...`) keep working.
pub use crate::connectors::http::{http_client, sanitize_tenant_id};
pub use crate::connectors::oauth::{
    build_oauth_authorize_url, exchange_oauth_code, resolve_fresh_secrets,
};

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

pub fn all_provider_catalog_entries() -> Vec<ConnectorCatalogEntry> {
    let mut out = Vec::with_capacity(110);
    out.extend(google::catalog());
    out.extend(microsoft::catalog());
    out.extend(code_hosts::catalog());
    out.extend(project_mgmt::catalog());
    out.extend(communication::catalog());
    out.extend(cloud_infra::catalog());
    out.extend(knowledge::catalog());
    out.extend(packages::catalog());
    out.extend(data_finance::catalog());
    out.extend(social_media::catalog());
    out.push(custom_mcp_entry());
    out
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

pub fn tools_for_provider(provider: &str) -> Vec<ProviderToolSpec> {
    if let Some(t) = google::tools(provider) {
        return t;
    }
    if let Some(t) = microsoft::tools(provider) {
        return t;
    }
    if let Some(t) = code_hosts::tools(provider) {
        return t;
    }
    if let Some(t) = project_mgmt::tools(provider) {
        return t;
    }
    if let Some(t) = communication::tools(provider) {
        return t;
    }
    if let Some(t) = cloud_infra::tools(provider) {
        return t;
    }
    if let Some(t) = knowledge::tools(provider) {
        return t;
    }
    if let Some(t) = packages::tools(provider) {
        return t;
    }
    if let Some(t) = data_finance::tools(provider) {
        return t;
    }
    if let Some(t) = social_media::tools(provider) {
        return t;
    }
    Vec::new()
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
        .into_iter()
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
        let (server_name, discovered) = mcp_discover_tools_with_header(
            client,
            &mcp_url,
            token,
            config.mcp_auth_header.as_deref(),
        )
        .await?;
        let count = discovered.len();
        let mut next_config = config.clone();
        next_config.mcp_url = Some(mcp_url.clone());
        next_config.mcp_tools = discovered;
        return Ok(VerificationOutcome {
            account_label: format_mcp_label(server_name, &mcp_url, count),
            config: next_config,
        });
    }

    if let Some(res) = google::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = microsoft::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = code_hosts::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = project_mgmt::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = communication::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = cloud_infra::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = knowledge::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = packages::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = data_finance::verify(client, provider, secrets, config).await {
        return res;
    }
    if let Some(res) = social_media::verify(client, provider, secrets, config).await {
        return res;
    }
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
    if let Some(res) = google::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = microsoft::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = code_hosts::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = project_mgmt::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = communication::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = cloud_infra::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = knowledge::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = packages::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = data_finance::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    if let Some(res) = social_media::execute(client, provider, tool_name, secrets, config, args).await {
        return res;
    }
    anyhow::bail!("unknown tool '{tool_name}' for provider '{provider}'")
}
