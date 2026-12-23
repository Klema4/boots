use axum::extract::FromRef;
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::config::Config;
use crate::model_settings::{self, BotModelOverrides, GlobalModelSettings};
use crate::models::{ModelRegistry, ModelRole};

#[derive(Clone)]
pub struct AppState {
    turns: Arc<
        std::sync::Mutex<
            std::collections::HashMap<uuid::Uuid, std::sync::Weak<tokio::sync::Mutex<()>>>,
        >,
    >,
    pub(crate) live: tokio::sync::broadcast::Sender<crate::routes::live::Notice>,
    pub(crate) install: Arc<tokio::sync::Mutex<Option<crate::routes::runners::Install>>>,
    pub(crate) runners: Arc<Vec<crate::routes::runners::Runner>>,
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
            live: tokio::sync::broadcast::channel(256).0,
            install: Default::default(),
            runners: Default::default(),
            turns: Default::default(),
            pool,
            config: Arc::new(config),
            models: Arc::new(RwLock::new(models)),
            global_models: Arc::new(RwLock::new(global_models)),
        }
    }

    // Keep an active turn locked until the assistant reply has been committed.
    pub fn begin_turn(&self, id: uuid::Uuid) -> Option<tokio::sync::OwnedMutexGuard<()>> {
        self.turn_lock(id).try_lock_owned().ok()
    }

    // Scheduled replies can queue behind a streaming turn instead of racing its reserved seq.
    pub(crate) fn turn_lock(&self, id: uuid::Uuid) -> Arc<tokio::sync::Mutex<()>> {
        let mut turns = self.turns.lock().unwrap_or_else(|e| e.into_inner());
        turns.retain(|_, lock| lock.strong_count() > 0);
        let lock = turns
            .get(&id)
            .and_then(|lock| lock.upgrade())
            .unwrap_or_default();
        turns.insert(id, Arc::downgrade(&lock));
        lock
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
