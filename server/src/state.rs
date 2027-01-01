//! What all handlers share: database, keys, running replies and live events.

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
    /// Ends a running reply early. Dropped together with the turn.
    stops: Arc<std::sync::Mutex<std::collections::HashMap<uuid::Uuid, tokio::sync::oneshot::Sender<()>>>>,
    pub(crate) relays: Arc<crate::routes::relay::Relays>,
    pub(crate) live: tokio::sync::broadcast::Sender<crate::routes::live::Notice>,
    pub(crate) discord: Arc<crate::discord::Hub>,
    pub(crate) install: Arc<tokio::sync::Mutex<Option<crate::routes::runners::Install>>>,
    pub(crate) runners: Arc<Vec<crate::routes::runners::Runner>>,
    pub(crate) vault_key: Arc<tokio::sync::OnceCell<crate::vault::Key>>,
    pub(crate) server_update: Arc<RwLock<Option<String>>>,
    pub pool: SqlitePool,
    pub config: Arc<Config>,
    pub models: Arc<RwLock<ModelRegistry>>,
    pub global_models: Arc<RwLock<GlobalModelSettings>>,
    #[cfg(test)]
    pub(crate) test_chat_endpoint: Option<String>,
}

impl AppState {
    pub fn new(
        pool: SqlitePool,
        config: Config,
        models: ModelRegistry,
        global_models: GlobalModelSettings,
    ) -> Self {
        Self {
            server_update: Default::default(),
            relays: Default::default(),
            live: tokio::sync::broadcast::channel(256).0,
            discord: Default::default(),
            install: Default::default(),
            runners: Default::default(),
            turns: Default::default(),
            vault_key: Default::default(),
            stops: Default::default(),
            pool,
            config: Arc::new(config),
            models: Arc::new(RwLock::new(models)),
            global_models: Arc::new(RwLock::new(global_models)),
            #[cfg(test)]
            test_chat_endpoint: None,
        }
    }

    // Keep an active turn locked until the assistant reply has been committed.
    pub fn begin_turn(&self, id: uuid::Uuid) -> Option<tokio::sync::OwnedMutexGuard<()>> {
        self.turn_lock(id).try_lock_owned().ok()
    }

    pub fn is_replying(&self, id: uuid::Uuid) -> bool {
        let turns = self.turns.lock().unwrap_or_else(|e| e.into_inner());
        turns.get(&id).is_some_and(|lock| lock.strong_count() > 0)
    }

    /// Resolves when the user stops the reply. The caller must hold the turn.
    pub fn on_stop(&self, id: uuid::Uuid) -> tokio::sync::oneshot::Receiver<()> {
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let mut stops = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        stops.retain(|_, stop| !stop.is_closed());
        stops.insert(id, stop);
        stopped
    }

    pub fn stop_reply(&self, id: uuid::Uuid) -> bool {
        let mut stops = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        stops.remove(&id).is_some_and(|stop| stop.send(()).is_ok())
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
