//! Which model is used for what: bot, then server, then `config/models.toml`.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;

use crate::ids::now_unix;
use crate::models::{ModelRegistry, ModelRole};

pub const SETTINGS_KEY_MODELS: &str = "models";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlobalModelSettings {
    /// Empty keeps the unrestricted catalog of existing installations.
    #[serde(default)]
    pub allowed_models: Vec<String>,
    #[serde(default)]
    pub chat_model: Option<String>,
    #[serde(default)]
    pub sub_agent_model: Option<String>,
    #[serde(default)]
    pub roles: HashMap<String, String>,
    #[serde(default)]
    pub use_one_model_for_all: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BotModelOverrides {
    #[serde(default)]
    pub chat_model: Option<String>,
    #[serde(default)]
    pub sub_agent_model: Option<String>,
    #[serde(default)]
    pub role_overrides: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelSettingsView {
    pub global: GlobalModelSettings,
    pub file_defaults: HashMap<String, String>,
    pub effective_global: HashMap<String, String>,
    pub config_path: String,
    pub openrouter_catalog: String,
}

#[derive(Debug, Deserialize)]
pub struct PatchModelSettingsBody {
    #[serde(default)]
    pub global: Option<GlobalModelSettings>,
}

pub async fn load_global(pool: &SqlitePool) -> sqlx::Result<GlobalModelSettings> {
    let row =
        sqlx::query_scalar::<_, String>("SELECT value_json FROM server_settings WHERE key = ?")
            .bind(SETTINGS_KEY_MODELS)
            .fetch_optional(pool)
            .await?;

    let Some(json) = row else {
        return Ok(GlobalModelSettings::default());
    };
    serde_json::from_str(&json).map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

pub async fn save_global(pool: &SqlitePool, settings: &GlobalModelSettings) -> sqlx::Result<()> {
    let json = serde_json::to_string(settings).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;
    sqlx::query(
        r#"
        INSERT INTO server_settings (key, value_json, updated_at)
        VALUES (?, ?, ?)
        ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at
        "#,
    )
    .bind(SETTINGS_KEY_MODELS)
    .bind(json)
    .bind(now_unix())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn load_bot_overrides(
    pool: &SqlitePool,
    bot_id: &[u8],
) -> sqlx::Result<BotModelOverrides> {
    let row = sqlx::query_as::<_, (Option<String>, Option<String>, Option<String>)>(
        "SELECT chat_model, sub_agent_model, role_overrides_json FROM bots WHERE id = ?",
    )
    .bind(bot_id)
    .fetch_optional(pool)
    .await?;

    let Some((chat_model, sub_agent_model, role_json)) = row else {
        return Ok(BotModelOverrides::default());
    };

    let role_overrides = role_json
        .as_deref()
        .and_then(|j| serde_json::from_str::<HashMap<String, String>>(j).ok())
        .unwrap_or_default();

    Ok(BotModelOverrides {
        chat_model,
        sub_agent_model,
        role_overrides,
    })
}

impl GlobalModelSettings {
    pub fn allows(&self, id: &str) -> bool {
        self.allowed_models.is_empty() || self.allowed_models.iter().any(|m| m == id)
    }

    /// Previously saved bot overrides and file defaults can outlive a policy change.
    pub fn server_model(&self, model: String) -> String {
        if self.allows(&model) {
            return model;
        }
        self.chat_model
            .as_ref()
            .filter(|id| self.allows(id))
            .unwrap_or(&self.allowed_models[0])
            .clone()
    }
}

pub fn valid_model(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/-_:~.".contains(&c))
}

pub fn effective_global_map(
    registry: &ModelRegistry,
    global: &GlobalModelSettings,
) -> HashMap<String, String> {
    let mut out = registry.active_map();
    if let Some(chat) = &global.chat_model {
        out.insert(ModelRole::Chat.as_str().into(), chat.clone());
    }
    if let Some(sub) = &global.sub_agent_model {
        out.insert("sub_agent".into(), sub.clone());
    }
    for (role, model) in &global.roles {
        if role != "chat" && role != "sub_agent" {
            out.insert(role.clone(), model.clone());
        }
    }
    if global.use_one_model_for_all {
        if let Some(chat) = global
            .chat_model
            .clone()
            .or_else(|| out.get(ModelRole::Chat.as_str()).cloned())
        {
            for role in ModelRole::ALL {
                out.insert(role.as_str().into(), chat.clone());
            }
            out.insert("sub_agent".into(), chat.clone());
        }
    }
    for id in out.values_mut() {
        *id = global.server_model(std::mem::take(id));
    }
    out
}

pub fn resolve_chat(
    registry: &ModelRegistry,
    global: &GlobalModelSettings,
    bot: &BotModelOverrides,
) -> String {
    global.server_model(
        bot.chat_model
            .clone()
            .or_else(|| global.chat_model.clone())
            .unwrap_or_else(|| registry.get(ModelRole::Chat)),
    )
}

pub fn resolve_sub_agent(
    registry: &ModelRegistry,
    global: &GlobalModelSettings,
    bot: &BotModelOverrides,
) -> String {
    if global.use_one_model_for_all {
        return resolve_chat(registry, global, bot);
    }
    global.server_model(
        bot.sub_agent_model
            .clone()
            .or_else(|| global.sub_agent_model.clone())
            .or_else(|| global.roles.get("decision").cloned())
            .or_else(|| global.roles.get(ModelRole::Decision.as_str()).cloned())
            .unwrap_or_else(|| registry.get(ModelRole::Decision)),
    )
}

pub fn resolve_role(
    registry: &ModelRegistry,
    global: &GlobalModelSettings,
    bot: Option<&BotModelOverrides>,
    role: ModelRole,
) -> String {
    if global.use_one_model_for_all {
        return resolve_chat(
            registry,
            global,
            bot.unwrap_or(&BotModelOverrides::default()),
        );
    }

    let id = bot
        .and_then(|b| b.role_overrides.get(role.as_str()))
        .or_else(|| global.roles.get(role.as_str()))
        .cloned()
        .unwrap_or_else(|| registry.get(role));
    global.server_model(id)
}
