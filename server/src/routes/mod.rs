mod bots;
mod connectors;
mod memories;
mod models;
mod pairing;
mod settings;
mod sessions;
mod stream;

use axum::{Json, Router, routing::get};
use serde::Serialize;

use crate::state::AppState;

pub fn api_v1() -> Router<AppState> {
    Router::new()
        .route("/v1/info", get(info))
        .merge(pairing::routes())
        .merge(bots::routes())
        .merge(crate::routines::routes())
        .merge(connectors::routes())
        .merge(memories::routes())
        .merge(sessions::routes())
        .merge(models::routes())
        .merge(settings::routes())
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
        version: env!("CARGO_PKG_VERSION"),
    })
}