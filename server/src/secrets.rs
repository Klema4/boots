//! Server credentials and account-scoped model keys.

use crate::{
    config::Config,
    openrouter::providers::{Account, Credential},
};

pub struct Secrets;

impl Secrets {
    pub fn openrouter_key(config: &Config) -> Option<String> {
        config.openrouter_api_key.clone()
    }

    /// A caller must explicitly select a key. Never look one up by bot owner.
    pub async fn personal_key(
        state: &crate::state::AppState,
        principal: uuid::Uuid,
        key_id: uuid::Uuid,
        session: uuid::Uuid,
    ) -> Result<Account, axum::http::StatusCode> {
        use axum::http::StatusCode;
        let (provider, encrypted): (String, String) = sqlx::query_as(
            "SELECT provider, secret_enc FROM openrouter_keys WHERE owner=? AND id=?",
        )
        .bind(principal)
        .bind(key_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
        let credential: Credential = crate::connectors::decrypt_json(&state.config, &encrypted)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        credential
            .connect(&provider, session)
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
    }
}
