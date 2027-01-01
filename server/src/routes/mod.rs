//! The HTTP API. Every file adds its own routes.

mod bots;
mod desktop;
pub(crate) mod relay;
pub(crate) mod live;
mod connectors;
mod memories;
mod models;
pub(crate) mod pairing;
mod members;
mod settings;
pub(crate) mod sessions;
pub(crate) mod runners;
mod stream;

use axum::{Json, Router, routing::get};
use serde::Serialize;

use crate::state::AppState;

pub fn api_v1() -> Router<AppState> {
    Router::new()
        .route("/v1/models/desktop/{provider}", get(relay::upgrade))
        .route("/v1/live", get(live::upgrade))
        .route("/v1/info", get(info))
        .merge(pairing::routes())
        .merge(members::routes())
        .merge(bots::routes())
        .merge(crate::routines::routes())
        .merge(connectors::routes())
        .merge(crate::discord::routes())
        .merge(memories::routes())
        .merge(crate::vault::routes())
        .merge(sessions::routes())
        .merge(models::routes())
        .merge(settings::routes())
        .merge(runners::routes())
}

pub async fn health() -> &'static str {
    "ok"
}

#[derive(Serialize)]
struct InfoResponse {
    name: &'static str,
    version: &'static str,
}

async fn info() -> Json<InfoResponse> {
    Json(InfoResponse {
        name: "boots-server",
        version: crate::VERSION,
    })
}
#[cfg(test)]
pub(crate) mod chat_tests;
#[cfg(test)]
mod multiplayer;
