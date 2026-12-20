use axum::extract::FromRef;
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::config::Config;
use crate::model_settings::{self, BotModelOverrides, GlobalModelSettings};
use crate::models::{ModelRegistry, ModelRole};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
    pub models: Arc<RwLock<ModelRegistry>>,
    pub global_models: Arc<RwLock<GlobalModelSettings>>,
}

impl AppState {
    pub fn new(
        pool: SqlitePool,
        config: Config,
        models: ModelRegistry,
        global_models: GlobalModelSettings,
    ) -> Self {
        Self {
            pool,
            config: Arc::new(config),
            models: Arc::new(RwLock::new(models)),
            global_models: Arc::new(RwLock::new(global_models)),
        }
    }

    pub async fn chat_model_for_bot(&self, bot_id: &[u8]) -> Result<String, sqlx::Error> {
        let global = self.global_models.read().await.clone();
        let registry = self.models.read().await;
        let bot = model_settings::load_bot_overrides(&self.pool, bot_id).await?;
        Ok(model_settings::resolve_chat(&registry, &global, &bot))
    }

    pub async fn sub_agent_model_for_bot(&self, bot_id: &[u8]) -> Result<String, sqlx::Error> {
        let global = self.global_models.read().await.clone();
        let registry = self.models.read().await;
        let bot = model_settings::load_bot_overrides(&self.pool, bot_id).await?;
        Ok(model_settings::resolve_sub_agent(&registry, &global, &bot))
    }

    pub async fn role_model_for_bot(
        &self,
        bot_id: &[u8],
        role: ModelRole,
    ) -> Result<String, sqlx::Error> {
        let global = self.global_models.read().await.clone();
        let registry = self.models.read().await;
        let bot = model_settings::load_bot_overrides(&self.pool, bot_id).await?;
        Ok(model_settings::resolve_role(
            &registry,
            &global,
            Some(&bot),
            role,
        ))
    }

    #[allow(dead_code)]
    pub async fn bot_overrides(&self, bot_id: &[u8]) -> Result<BotModelOverrides, sqlx::Error> {
        model_settings::load_bot_overrides(&self.pool, bot_id).await
    }
}

impl FromRef<AppState> for SqlitePool {
    fn from_ref(input: &AppState) -> Self {
        input.pool.clone()
    }
}