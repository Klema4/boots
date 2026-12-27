//! Public vault metadata. A value is accepted only on writes and never in a chat event.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Auth {
    Basic,
    Bearer,
    ApiKey,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub hint: String,
    pub auth: Auth,
    #[serde(default)]
    pub username: String,
    /// A fixed HTTPS destination. Empty for PostgreSQL and disabled items.
    #[serde(default)]
    pub endpoint: String,
    /// Allow a one-command credential handle on a paired Docker computer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub computer: bool,
}

#[derive(Serialize, Deserialize)]
pub struct List {
    pub revision: i64,
    pub items: Vec<Item>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    pub revision: i64,
    /// Absent for creation. Identifies the item even when changing its name.
    pub original: Option<String>,
    pub item: Item,
    #[serde(default)]
    pub value: String,
}

pub const PASSWORD: &str = "request_password";
pub const KEY: &str = "request_api_key";
pub const READ: &str = "vault_read";

pub fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.as_bytes()[0].is_ascii_digit()
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}
