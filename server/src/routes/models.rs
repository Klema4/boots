use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::get,
};
use serde::Serialize;
use std::collections::HashMap;

use crate::model_settings::{effective_global_map, load_global};
use crate::auth::AuthPrincipal;
use crate::openrouter;
use crate::secrets::Secrets;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/models/roles", get(get_role_models))
        .route("/v1/models/catalog", get(get_catalog))
}

/// IDs of all models the server can use. Empty without an OpenRouter key.
async fn get_catalog(
    State(state): State<AppState>,
    _auth: AuthPrincipal,
) -> Result<Json<Vec<String>>, StatusCode> {
    let Some(key) = Secrets::openrouter_key(&state.config) else {
        return Ok(Json(Vec::new()));
    };
    match openrouter::model_catalog(&key).await {
        Ok(ids) => Ok(Json(ids.to_vec())),
        Err(error) => {
            tracing::warn!(%error, "model list unavailable");
            Err(StatusCode::BAD_GATEWAY)
        }
    }
}

#[derive(Serialize)]
struct RoleModelsResponse {
    active: HashMap<String, String>,
    resolution: &'static str,
}

async fn get_role_models(
    State(state): State<AppState>,
) -> Result<Json<RoleModelsResponse>, axum::http::StatusCode> {
    let global = load_global(&state.pool)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    let registry = state.models.read().await;
    Ok(Json(RoleModelsResponse {
        active: effective_global_map(&registry, &global),
        resolution:
            "chat: bot.chat_model ?? global.chat_model; sub_agent: bot.sub_agent_model ?? global.sub_agent_model",
    }))
}