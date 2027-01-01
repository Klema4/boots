//! The list of services shown in the apps.

use std::sync::LazyLock;

use crate::connectors::ConnectorCatalogEntry;
use crate::connectors::mcp::directory::{McpPresetEntry, load_presets};
use crate::connectors::providers::{all_provider_catalog_entries, provider_entry};

pub fn provider_catalog() -> &'static [ConnectorCatalogEntry] {
    all_provider_catalog_entries()
}

pub fn mcp_presets() -> &'static [McpPresetEntry] {
    static PRESETS: LazyLock<Vec<McpPresetEntry>> = LazyLock::new(load_presets);
    &PRESETS
}

pub fn catalog_entry(provider: &str) -> Option<&'static ConnectorCatalogEntry> {
    provider_entry(provider)
}

pub fn is_valid_provider(provider: &str) -> bool {
    provider_entry(provider).is_some()
}
