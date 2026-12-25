use crate::connectors::ConnectorCatalogEntry;
use crate::connectors::mcp::directory::{McpPresetEntry, mcp_presets as load_mcp_presets};
use crate::connectors::providers::all_provider_catalog_entries;

pub fn provider_catalog() -> Vec<ConnectorCatalogEntry> {
    all_provider_catalog_entries()
}

pub fn mcp_presets() -> Vec<McpPresetEntry> {
    load_mcp_presets()
}

pub fn catalog_entry(provider: &str) -> Option<ConnectorCatalogEntry> {
    provider_catalog().into_iter().find(|e| e.id == provider)
}

pub fn is_valid_provider(provider: &str) -> bool {
    provider_catalog().iter().any(|e| e.id == provider)
}
