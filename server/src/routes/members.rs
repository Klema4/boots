//! People on the server and who can use a bot.

use crate::{auth::AuthPrincipal, ids::*, state::AppState};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode as Status,
    routing::{get, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/members", get(list).put(profile))
        .route("/v1/bots/{id}/access", put(access))
}
pub(super) fn db(e: sqlx::Error) -> Status {
    tracing::error!(%e,"member database error");
    Status::INTERNAL_SERVER_ERROR
}
fn id(s: &str) -> Result<uuid::Uuid, Status> {
    parse_entity_id(s).map_err(|_| Status::BAD_REQUEST)
}
pub(super) async fn admin(pool: &sqlx::SqlitePool, a: &AuthPrincipal) -> Result<(), Status> {
    sqlx::query("SELECT 1 FROM principals WHERE id=? AND is_admin")
        .bind(id(&a.principal_id)?)
        .fetch_optional(pool)
        .await
        .map_err(db)?
        .ok_or(Status::FORBIDDEN)?;
    Ok(())
}
async fn list(State(s): State<AppState>, a: AuthPrincipal) -> Result<Json<Value>, Status> {
    let rows = sqlx::query_as::<_, (Vec<u8>, String, String, bool, String)>(
        "SELECT id, coalesce(display_name,'Member'), avatar, is_admin,
         coalesce((SELECT group_concat(hex(bot_id)) FROM bot_members
                   JOIN bots ON bots.id=bot_id
                   WHERE owner_principal_id=? AND member=p.id AND archived_at IS NULL),'')
         FROM principals p WHERE id<>X'A0000000000070008000000000000001'
         ORDER BY display_name,id",
    )
    .bind(id(&a.principal_id)?)
    .fetch_all(&s.pool)
    .await
    .map_err(db)?;
    let mut members = vec![];
    for (bytes, name, avatar, admin, shares) in rows {
        let uid = entity_id_to_string(&bytes).map_err(|_| Status::INTERNAL_SERVER_ERROR)?;
        let shares = shares
            .split(',')
            .filter_map(|v| uuid::Uuid::parse_str(v).ok().map(|u| u.to_string()))
            .collect::<Vec<_>>();
        let mut member = json!({
            "id":uid, "name":name, "avatar":avatar, "admin":admin,
            "me":uid==a.principal_id, "shares":shares
        });
        if admin && uid == a.principal_id {
            member["server_update"] = json!(*s.server_update.read().await);
            member["registration"] = super::pairing::registration_settings(&s).await?;
        }
        members.push(member);
    }
    Ok(Json(json!(members)))
}
#[derive(Deserialize)]
struct Profile {
    name: String,
    avatar: String,
}
async fn profile(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Json(p): Json<Profile>,
) -> Result<Status, Status> {
    let name = p.name.trim();
    if !(1..=40).contains(&name.chars().count())
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-'".contains(c))
        || !matches!(
            p.avatar.as_str(),
            "👤" | "🐱" | "🐶" | "🦊" | "🐼" | "🐸" | "🐙" | "🐝"
        )
    {
        return Err(Status::BAD_REQUEST);
    }
    sqlx::query("UPDATE principals SET display_name=?,avatar=? WHERE id=?")
        .bind(name)
        .bind(p.avatar)
        .bind(id(&a.principal_id)?)
        .execute(&s.pool)
        .await
        .map_err(db)?;
    s.notify_all(boots_stream::LiveEvent::Members);
    Ok(Status::NO_CONTENT)
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Access {
    Member { member: String, enabled: bool },
    Global { global: bool },
}
async fn access(
    State(s): State<AppState>,
    a: AuthPrincipal,
    Path(bot): Path<String>,
    Json(change): Json<Access>,
) -> Result<Status, Status> {
    let bot = id(&bot)?;
    let owner = id(&a.principal_id)?;
    sqlx::query("SELECT 1 FROM bot_scope WHERE bot=? AND owner=?")
        .bind(&bot)
        .bind(&owner)
        .fetch_optional(&s.pool)
        .await
        .map_err(db)?
        .ok_or(Status::FORBIDDEN)?;
    match change {
        Access::Global { global } => {
            admin(&s.pool, &a).await?;
            sqlx::query("UPDATE bots SET is_global=? WHERE id=?")
                .bind(global)
                .bind(bot)
                .execute(&s.pool)
                .await
                .map_err(db)?;
            s.notify_all(boots_stream::LiveEvent::Bots);
        }
        Access::Member { member, enabled } => {
            let member = id(&member)?;
            if owner == member {
                return Err(Status::BAD_REQUEST);
            }
            let query = if enabled {
                "INSERT INTO bot_members SELECT ?,id FROM principals WHERE id=? ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM bot_members WHERE bot_id=? AND member=?"
            };
            sqlx::query(query)
                .bind(bot)
                .bind(&member)
                .execute(&s.pool)
                .await
                .map_err(db)?;
            s.notify_users(vec![owner, member], boots_stream::LiveEvent::Bots);
        }
    }
    Ok(Status::NO_CONTENT)
}
