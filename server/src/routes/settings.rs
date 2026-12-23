use axum::{Json, Router, extract::State, http::StatusCode, routing::get};

use crate::auth::AuthPrincipal;
use crate::ids::parse_entity_id;
use crate::model_settings::{
    ModelSettingsView, PatchModelSettingsBody, effective_global_map, load_global, save_global,
};
use crate::openrouter;
use crate::secrets::Secrets;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/settings/models", get(get_models).patch(patch_models))
        .route(
            "/v1/settings/instructions",
            get(get_instructions).put(save_instructions),
        )
}

async fn get_instructions(
    State(pool): State<sqlx::SqlitePool>,
    auth: AuthPrincipal,
) -> Result<Json<String>, StatusCode> {
    let owner = parse_entity_id(&auth.principal_id).map_err(|_| StatusCode::BAD_REQUEST)?;
    sqlx::query_scalar("SELECT custom_instructions FROM principals WHERE id = ?")
        .bind(owner.as_bytes().as_slice())
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn save_instructions(
    State(pool): State<sqlx::SqlitePool>,
    auth: AuthPrincipal,
    Json(text): Json<String>,
) -> Result<StatusCode, StatusCode> {
    let owner = parse_entity_id(&auth.principal_id).map_err(|_| StatusCode::BAD_REQUEST)?;
    let result = sqlx::query("UPDATE principals SET custom_instructions = ? WHERE id = ?")
        .bind(text.trim())
        .bind(owner.as_bytes().as_slice())
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn get_models(
    _auth: AuthPrincipal,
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
    super::members::admin(&state.pool, &_auth).await?;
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

    get_models(_auth, State(state)).await
}
#[tokio::test]
async fn custom_instructions_are_private_editable_and_clearable() {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::db::run_migrations(&pool).await.unwrap();
    let owner = crate::ids::new_entity_id();
    let other = crate::ids::new_entity_id();
    for id in [owner, other] {
        sqlx::query("INSERT INTO principals (id, created_at) VALUES (?, 1)")
            .bind(id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
    }
    let principal = |id: uuid::Uuid| AuthPrincipal {
        principal_id: id.to_string(),
    };
    for value in ["Jsem Adam.\nPiš česky.", "Odpovídej stručně.", ""] {
        let response = save_instructions(State(pool.clone()), principal(owner), Json(value.into()))
            .await
            .unwrap();
        assert_eq!(response, StatusCode::NO_CONTENT);
        for (id, expected) in [(owner, value), (other, "")] {
            let Json(saved) = get_instructions(State(pool.clone()), principal(id))
                .await
                .unwrap();
            assert_eq!(saved, expected);
        }
    }
}
