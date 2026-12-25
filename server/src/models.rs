use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::ids::now_unix;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    Chat,
    MemoryCompact,
    MemoryExtract,
    Embedding,
    Decision,
    Vision,
    Fast,
}

impl ModelRole {
    pub const ALL: [ModelRole; 7] = [
        ModelRole::Chat,
        ModelRole::MemoryCompact,
        ModelRole::MemoryExtract,
        ModelRole::Embedding,
        ModelRole::Decision,
        ModelRole::Vision,
        ModelRole::Fast,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ModelRole::Chat => "chat",
            ModelRole::MemoryCompact => "memory_compact",
            ModelRole::MemoryExtract => "memory_extract",
            ModelRole::Embedding => "embedding",
            ModelRole::Decision => "decision",
            ModelRole::Vision => "vision",
            ModelRole::Fast => "fast",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "chat" => Some(Self::Chat),
            "memory_compact" => Some(Self::MemoryCompact),
            "memory_extract" => Some(Self::MemoryExtract),
            "embedding" => Some(Self::Embedding),
            "decision" => Some(Self::Decision),
            "vision" => Some(Self::Vision),
            "fast" => Some(Self::Fast),
            _ => None,
        }
    }

    fn env_var(self) -> &'static str {
        match self {
            ModelRole::Chat => "BOOTS_MODEL_CHAT",
            ModelRole::MemoryCompact => "BOOTS_MODEL_MEMORY_COMPACT",
            ModelRole::MemoryExtract => "BOOTS_MODEL_MEMORY_EXTRACT",
            ModelRole::Embedding => "BOOTS_MODEL_EMBEDDING",
            ModelRole::Decision => "BOOTS_MODEL_DECISION",
            ModelRole::Vision => "BOOTS_MODEL_VISION",
            ModelRole::Fast => "BOOTS_MODEL_FAST",
        }
    }
}

#[derive(Debug, Deserialize)]
struct ModelsFile {
    defaults: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoleModelsResponse {
    pub active: HashMap<String, String>,
    pub file_defaults: HashMap<String, String>,
    pub config_path: String,
    pub openrouter_catalog: String,
}

#[derive(Debug, Clone)]
pub struct ModelRegistry {
    active: HashMap<ModelRole, String>,
    file_defaults: HashMap<ModelRole, String>,
    config_path: PathBuf,
}

impl ModelRegistry {
    pub fn load(config_path: Option<PathBuf>) -> anyhow::Result<Self> {
        let path = config_path.unwrap_or_else(default_models_path);
        let file_defaults = load_models_file(&path)?;
        let mut active = file_defaults.clone();

        for role in ModelRole::ALL {
            if let Ok(value) = std::env::var(role.env_var()) {
                if !value.trim().is_empty() {
                    active.insert(role, value);
                }
            }
        }

        if let Ok(legacy) = std::env::var("BOOTS_DEFAULT_MODEL") {
            if !legacy.trim().is_empty() {
                active.insert(ModelRole::Chat, legacy);
            }
        }

        Ok(Self {
            active,
            file_defaults,
            config_path: path,
        })
    }

    pub async fn hydrate_from_db(&mut self, pool: &SqlitePool) -> sqlx::Result<()> {
        let rows = sqlx::query_as::<_, (String, String)>(
            "SELECT role, model_id FROM model_role_settings",
        )
        .fetch_all(pool)
        .await?;

        for (role, model_id) in rows {
            if let Some(parsed) = ModelRole::from_str(&role) {
                self.active.insert(parsed, model_id);
            }
        }
        Ok(())
    }

    pub fn get(&self, role: ModelRole) -> String {
        self.active
            .get(&role)
            .cloned()
            .unwrap_or_else(|| self.fallback(role))
    }

    fn fallback(&self, role: ModelRole) -> String {
        self.file_defaults
            .get(&role)
            .cloned()
            .unwrap_or_else(|| "openai/gpt-4.1-mini".to_string())
    }

    pub fn active_map(&self) -> HashMap<String, String> {
        ModelRole::ALL
            .iter()
            .map(|role| (role.as_str().to_string(), self.get(*role)))
            .collect()
    }

    pub fn file_defaults_map(&self) -> HashMap<String, String> {
        self.file_defaults
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), v.clone()))
            .collect()
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    pub async fn upsert_role(
        pool: &SqlitePool,
        role: ModelRole,
        model_id: &str,
    ) -> sqlx::Result<()> {
        sqlx::query(
            r#"
            INSERT INTO model_role_settings (role, model_id, updated_at)
            VALUES (?, ?, ?)
            ON CONFLICT(role) DO UPDATE SET model_id = excluded.model_id, updated_at = excluded.updated_at
            "#,
        )
        .bind(role.as_str())
        .bind(model_id.trim())
        .bind(now_unix())
        .execute(pool)
        .await?;
        Ok(())
    }
}

fn default_models_path() -> PathBuf {
    if let Ok(path) = std::env::var("BOOTS_MODELS_CONFIG") {
        return PathBuf::from(path);
    }
    for candidate in [
        PathBuf::from("config/models.toml"),
        PathBuf::from("../config/models.toml"),
    ] {
        if candidate.exists() {
            return candidate;
        }
    }
    PathBuf::from("config/models.toml")
}

fn load_models_file(path: &Path) -> anyhow::Result<HashMap<ModelRole, String>> {
    if !path.exists() {
        return Ok(builtin_defaults());
    }
    let raw = std::fs::read_to_string(path)?;
    let parsed: ModelsFile = toml::from_str(&raw)?;
    let mut out = builtin_defaults();
    for (key, value) in parsed.defaults {
        if let Some(role) = ModelRole::from_str(&key) {
            out.insert(role, value);
        }
    }
    Ok(out)
}

fn builtin_defaults() -> HashMap<ModelRole, String> {
    HashMap::from([
        (ModelRole::Chat, "anthropic/claude-sonnet-4.5".into()),
        (ModelRole::MemoryCompact, "google/gemini-2.5-flash".into()),
        (ModelRole::MemoryExtract, "google/gemini-2.5-flash".into()),
        (ModelRole::Embedding, "openai/text-embedding-3-small".into()),
        (ModelRole::Decision, "openai/gpt-4.1-mini".into()),
        (ModelRole::Vision, "google/gemini-2.5-flash".into()),
        (ModelRole::Fast, "google/gemini-2.5-flash-lite".into()),
    ])
}