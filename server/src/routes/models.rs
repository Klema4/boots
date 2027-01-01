//! Models, model providers and personal keys.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode as Status,
    routing::{delete, get, post, put},
};
use boots_stream::providers::{KeyInfo, Provider, Providers};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

use crate::auth::AuthPrincipal;
use crate::ids::{new_entity_id, parse_entity_id};
use crate::model_settings::{effective_global_map, save_global, valid_model};
use crate::openrouter::{self, providers as accounts};
use crate::secrets::Secrets;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/models/roles", get(get_role_models))
        .route("/v1/models/catalog", get(get_catalog))
        .route("/v1/models/providers", get(providers))
        .route("/v1/models/allowed", put(save_allowed))
        .route("/v1/models/keys", post(add_key))
        .route("/v1/models/connections", post(add_connection))
        .route("/v1/models/keys/{id}/models", get(key_models))
        .route("/v1/models/keys/{id}", delete(remove_key))
}

fn owner(auth: &AuthPrincipal) -> Result<Uuid, Status> {
    parse_entity_id(&auth.principal_id).map_err(|_| Status::BAD_REQUEST)
}

#[derive(Deserialize)]
struct Capabilities {
    #[serde(default)]
    multi: bool,
}

async fn providers(
    Query(caps): Query<Capabilities>,
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Providers>, Status> {
    let owner = owner(&auth)?;
    let keys = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, label, provider FROM openrouter_keys WHERE owner=? AND (? OR provider='openrouter') ORDER BY label",
    )
    .bind(owner)
    .bind(caps.multi)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| Status::INTERNAL_SERVER_ERROR)?
    .into_iter()
    .map(|(id, label, provider)| KeyInfo {
        provider,
        id: id.to_string(),
        label,
    })
    .collect();
    Ok(Json(Providers {
        server: state.config.openrouter_api_key.is_some(),
        allowed_models: state.global_models.read().await.allowed_models.clone(),
        keys,
        api: accounts::available(),
        desktop: state
            .relays
            .available(owner)
            .into_iter()
            .filter(|p| {
                caps.multi
                    || matches!(
                        p,
                        Provider::Codex | Provider::Claude | Provider::Antigravity
                    )
            })
            .collect(),
    }))
}

async fn key_models(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<String>>, Status> {
    let account = Secrets::personal_key(&state, owner(&auth)?, id, Uuid::nil()).await?;
    account
        .models()
        .await
        .map(Json)
        .map_err(|_| Status::BAD_GATEWAY)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewKey {
    label: String,
    key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Connection {
    label: String,
    key: String,
    provider: String,
    base: Option<String>,
    tools: bool,
}

// A separate write route makes new clients fail closed against old servers,
// which silently ignored extra fields and treated every secret as OpenRouter.
async fn add_key(
    state: State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<NewKey>,
) -> Result<Status, Status> {
    add_connection(
        state,
        auth,
        Json(Connection {
            label: body.label,
            key: body.key,
            provider: "openrouter".into(),
            base: None,
            tools: true,
        }),
    )
    .await
}

async fn add_connection(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(body): Json<Connection>,
) -> Result<Status, Status> {
    let owner = owner(&auth)?;
    let label = body.label.trim();
    let key = body.key.trim();
    if !(1..=48).contains(&label.chars().count())
        || label.chars().any(char::is_control)
        || (!key.is_empty() && label.contains(key))
    {
        return Err(Status::BAD_REQUEST);
    }
    let credential =
        accounts::Credential::new(body.provider.clone(), key.to_owned(), body.base, body.tools)
            .map_err(|_| Status::BAD_REQUEST)?;
    let encrypted = crate::connectors::encrypt_json(&state.config, &credential)
        .map_err(|_| Status::INTERNAL_SERVER_ERROR)?;
    sqlx::query(
        "INSERT INTO openrouter_keys (id,owner,label,secret_enc,provider) VALUES (?,?,?,?,?)",
    )
    .bind(new_entity_id())
    .bind(owner)
    .bind(label)
    .bind(encrypted)
    .bind(body.provider)
    .execute(&state.pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(e) if e.is_unique_violation() => Status::CONFLICT,
        _ => Status::INTERNAL_SERVER_ERROR,
    })?;
    state.notify_users(vec![owner], boots_stream::LiveEvent::Providers);
    Ok(Status::NO_CONTENT)
}

async fn remove_key(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Status, Status> {
    let owner = owner(&auth)?;
    let removed = sqlx::query("DELETE FROM openrouter_keys WHERE id=? AND owner=?")
        .bind(id)
        .bind(owner)
        .execute(&state.pool)
        .await
        .map_err(|_| Status::INTERNAL_SERVER_ERROR)?;
    if removed.rows_affected() == 0 {
        return Err(Status::NOT_FOUND);
    }
    state.notify_users(vec![owner], boots_stream::LiveEvent::Providers);
    Ok(Status::NO_CONTENT)
}

async fn save_allowed(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(ids): Json<Vec<String>>,
) -> Result<Status, Status> {
    super::members::admin(&state.pool, &auth).await?;
    let mut allowed = Vec::new();
    for model in ids {
        if !valid_model(&model) {
            return Err(Status::BAD_REQUEST);
        }
        if !allowed.contains(&model) {
            allowed.push(model);
        }
    }
    let mut guard = state.global_models.write().await;
    let mut global = guard.clone();
    global.allowed_models = allowed;
    save_global(&state.pool, &global)
        .await
        .map_err(|_| Status::INTERNAL_SERVER_ERROR)?;
    *guard = global;
    drop(guard);
    state.notify_all(boots_stream::LiveEvent::Providers);
    state.notify_all(boots_stream::LiveEvent::Bots);
    Ok(Status::NO_CONTENT)
}

#[derive(Deserialize)]
struct CatalogQuery {
    #[serde(default)]
    full: bool,
}

/// The full public catalog is for personal keys and the admin's policy editor.
/// A server picker can list a restricted set even if OpenRouter is unreachable.
async fn get_catalog(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Query(query): Query<CatalogQuery>,
) -> Result<Json<Vec<String>>, Status> {
    if query.full {
        let own: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM openrouter_keys WHERE owner=? AND provider='openrouter')",
        )
        .bind(owner(&auth)?)
        .fetch_one(&state.pool)
        .await
        .map_err(|_| Status::INTERNAL_SERVER_ERROR)?;
        if !own {
            super::members::admin(&state.pool, &auth).await?;
        }
    } else {
        if state.config.openrouter_api_key.is_none() {
            return Ok(Json(vec![]));
        }
        let allowed = &state.global_models.read().await.allowed_models;
        if !allowed.is_empty() {
            return Ok(Json(allowed.clone()));
        }
    }
    openrouter::model_catalog()
        .await
        .map(|ids| Json(ids.to_vec()))
        .map_err(|error| {
            tracing::warn!(%error, "model list unavailable");
            Status::BAD_GATEWAY
        })
}

#[derive(Serialize)]
struct RoleModelsResponse {
    active: HashMap<String, String>,
    resolution: &'static str,
}

async fn get_role_models(State(state): State<AppState>) -> Json<RoleModelsResponse> {
    let global = state.global_models.read().await;
    let registry = state.models.read().await;
    Json(RoleModelsResponse {
        active: effective_global_map(&registry, &global),
        resolution: "Bot overrides take precedence over global and file defaults. Disabled models use the allowed chat default or the first allowed model.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::multiplayer::call;
    use crate::{
        auth::issue_device_token,
        models::{ModelRegistry, ModelRole},
    };
    use serde_json::{Value, json};

    #[tokio::test]
    async fn policy_and_personal_keys_are_enforced_before_writing_a_turn() -> anyhow::Result<()> {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
        crate::db::run_migrations(&pool).await?;
        let mut config = crate::config::Config::from_env()?;
        config.openrouter_api_key = None;
        let state = AppState::new(
            pool.clone(),
            config,
            ModelRegistry::load(None)?,
            Default::default(),
        );
        let app = crate::routes::api_v1().with_state(state.clone());
        let user = new_entity_id();
        let admin = new_entity_id();
        for id in [user, admin] {
            sqlx::query("INSERT INTO principals(id,created_at,is_admin) VALUES(?,1,?)")
                .bind(id)
                .bind(id == admin)
                .execute(&pool)
                .await?;
        }
        let member = issue_device_token(&state, &user.to_string())?;
        let root = issue_device_token(&state, &admin.to_string())?;
        let secret = "sk-or-v1-personal-test-key";
        for label in ["Home", "Work"] {
            call(
                &app,
                "POST",
                "models/keys",
                &member,
                json!({"key":secret,"label":label}),
                204,
            )
            .await;
        }
        let list = call(&app, "GET", "models/providers", &member, Value::Null, 200).await;
        assert_eq!(list["keys"].as_array().unwrap().len(), 2);
        assert!(!list.to_string().contains(secret));
        let id = list["keys"][0]["id"].as_str().unwrap();
        let encrypted: String =
            sqlx::query_scalar("SELECT secret_enc FROM openrouter_keys LIMIT 1")
                .fetch_one(&pool)
                .await?;
        assert!(!encrypted.contains(secret));
        assert_eq!(
            Secrets::personal_key(&state, user, id.parse()?, Uuid::nil())
                .await
                .unwrap()
                .spec
                .id,
            "openrouter"
        );
        assert_eq!(
            Secrets::personal_key(&state, admin, id.parse()?, Uuid::nil())
                .await
                .err(),
            Some(Status::NOT_FOUND)
        );
        assert_eq!(
            call(&app, "GET", "models/providers", &root, Value::Null, 200).await["keys"],
            json!([])
        );
        call(
            &app,
            "DELETE",
            &format!("models/keys/{id}"),
            &root,
            Value::Null,
            404,
        )
        .await;

        let bot = call(
            &app,
            "POST",
            "bots",
            &root,
            json!({"name":"Before","chat_model":"big/opus","role_overrides":{"vision":"big/opus"}}),
            200,
        )
        .await;
        let bot_id = bot["id"].as_str().unwrap();
        let session = call(
            &app,
            "POST",
            "sessions",
            &root,
            json!({"bot_id":bot_id}),
            200,
        )
        .await;
        let path = format!(
            "sessions/{}/messages",
            session["session_id"].as_str().unwrap()
        );
        let token = &session["continuation_token"];
        assert_eq!(call(&app, "GET", "models/providers", &root, Value::Null, 200).await["server"], false);
        for route in [Value::Null, json!({"source":"server","model":"small/one"})] {
            let target = if route.is_null() { path.clone() } else { path.replace("/messages", "/routed") };
            let error = call(&app, "POST", &target, &root,
                json!({"continuation_token":token,"message":"hello","route":route}), 503).await;
            assert!(error["error"].as_str().unwrap().contains("add or select a provider"));
        }
        let unchanged = call(&app, "GET", &path, &root, Value::Null, 200).await;
        assert_eq!(unchanged["messages"], json!([]));
        assert_eq!(&unchanged["continuation_token"], token);
        let allowed = json!(["small/one", "small/two"]);
        call(&app, "PUT", "models/allowed", &member, allowed.clone(), 403).await;
        call(&app, "PUT", "models/allowed", &root, allowed.clone(), 204).await;
        call(
            &app,
            "PATCH",
            "settings/models",
            &root,
            json!({"global":{"chat_model":"big/opus"}}),
            200,
        )
        .await;
        let global = crate::model_settings::load_global(&pool).await?;
        assert_eq!(json!(global.allowed_models), allowed);
        let mut configured = state.clone();
        std::sync::Arc::make_mut(&mut configured.config).openrouter_api_key =
            Some("fixture".into());
        let configured = crate::routes::api_v1().with_state(configured);
        assert_eq!(
            call(
                &configured,
                "GET",
                "models/catalog",
                &member,
                Value::Null,
                200
            )
            .await,
            allowed
        );
        let bot: Uuid = bot_id.parse()?;
        assert_eq!(state.chat_model_for_bot(bot.as_bytes()).await?, "small/one");
        for role in ModelRole::ALL {
            assert_eq!(
                state.role_model_for_bot(bot.as_bytes(), role).await?,
                "small/one"
            );
        }
        for body in [
            json!({"chat_model":"big/opus"}),
            json!({"sub_agent_model":"big/opus"}),
            json!({"role_overrides":{"memory_extract":"big/opus"}}),
        ] {
            call(&app, "PATCH", &format!("bots/{bot}"), &root, body, 403).await;
        }
        call(
            &app,
            "POST",
            "bots",
            &member,
            json!({"name":"No","default_model":"big/opus"}),
            403,
        )
        .await;
        call(
            &configured,
            "POST",
            &path,
            &root,
            json!({"continuation_token":token,"message":"test","model":"small/one:online"}),
            403,
        )
        .await;
        call(&configured,"POST",&path,&root,json!({"continuation_token":token,"message":"test","route":{"source":"personal","key_id":id,"model":"big/opus"}}),404).await;
        assert_eq!(
            call(&app, "GET", &path, &root, Value::Null, 200).await["messages"],
            json!([])
        );
        call(
            &app,
            "DELETE",
            &format!("models/keys/{id}"),
            &member,
            Value::Null,
            204,
        )
        .await;
        assert_eq!(
            Secrets::personal_key(&state, user, id.parse()?, Uuid::nil())
                .await
                .err(),
            Some(Status::NOT_FOUND)
        );
        Ok(())
    }
}
