use axum::{
    Json, Router,
    extract::State,
    routing::get,
};
use serde::Serialize;
use std::collections::HashMap;

use crate::model_settings::{effective_global_map, load_global};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/models/roles", get(get_role_models))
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