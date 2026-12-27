use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageImage {
    pub name: String,
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
}

/// Only opaque key handles and user-assigned names may leave the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeyInfo {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Providers {
    pub server: bool,
    pub allowed_models: Vec<String>,
    pub keys: Vec<KeyInfo>,
    pub desktop: Vec<Provider>,
}

/// Per-turn choice. Kept separate from a bot's shared settings.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChatRoute {
    Server { model: String },
    Personal { key_id: String, model: String },
    Desktop { provider: Provider },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generation {
    pub provider: Provider,
    pub bot_id: String,
    pub prompt: String,
    pub images: Vec<MessageImage>,
}
