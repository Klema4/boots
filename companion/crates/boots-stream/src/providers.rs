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
    OpenCode,
    Copilot,
    Ollama,
    LmStudio,
}

/// Public metadata only. Endpoint URLs and credentials never leave the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiProvider {
    pub id: String,
    pub name: String,
    pub hint: String,
    pub custom: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeyInfo {
    pub id: String,
    pub label: String,
    #[serde(default = "openrouter")]
    pub provider: String,
}

fn openrouter() -> String {
    "openrouter".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Providers {
    pub server: bool,
    pub allowed_models: Vec<String>,
    pub keys: Vec<KeyInfo>,
    #[serde(default)]
    pub api: Vec<ApiProvider>,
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

impl Providers {
    pub fn provider_name(&self, id: &str) -> &str {
        self.api
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
            .unwrap_or(if id == "openrouter" {
                "OpenRouter"
            } else {
                "Unknown provider"
            })
    }
}
