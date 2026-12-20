use axum::{
    Json, Router,
    extract::State,
    routing::{get, patch},
};

use crate::auth::AuthPrincipal;
use crate::model_settings::{
    ModelSettingsView, PatchModelSettingsBody, effective_global_map, load_global, save_global,
};
use crate::openrouter;
use crate::secrets::Secrets;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/settings/models", get(get_models).patch(patch_models))
}

async fn get_models(
    State(state): State<AppState>,
) -> Result<Json<ModelSettingsView>, axum::http::StatusCode> {
    let global = load_global(&state.pool)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    let registry = state.models.read().await;
    let mut catalog = "https://openrouter.ai/models".to_string();
    if let Some(key) = Secrets::openrouter_key(&state.config) {
        let client = reqwest::Client::new();
        if let Ok(ids) = openrouter::fetch_model_catalog(&client, &key).await {
            catalog = format!("{catalog} ({} OpenRouter models reachable)", ids.len());
        }
    }

    Ok(Json(ModelSettingsView {
        effective_global: effective_global_map(&registry, &global),
        file_defaults: registry.file_defaults_map(),
        config_path: registry.config_path().display().to_string(),
        openrouter_catalog: catalog,
        global,
    }))
}

async fn patch_models(
    State(state): State<AppState>,
    _auth: AuthPrincipal,
    Json(body): Json<PatchModelSettingsBody>,
) -> Result<Json<ModelSettingsView>, axum::http::StatusCode> {
    let Some(mut global) = body.global else {
        return Err(axum::http::StatusCode::BAD_REQUEST);
    };

    if global.use_one_model_for_all {
        if let Some(chat) = &global.chat_model {
            for role in crate::models::ModelRole::ALL {
                global.roles.insert(role.as_str().into(), chat.clone());
            }
            global.sub_agent_model = Some(chat.clone());
        }
    }

    save_global(&state.pool, &global)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    {
        let mut guard = state.global_models.write().await;
        *guard = global;
    }

    get_models(State(state)).await
}