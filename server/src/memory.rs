//! Background memory jobs (stubs) — role models respect global + per-bot overrides.

use sqlx::SqlitePool;
use tracing::info;

use crate::models::ModelRole;
use crate::openrouter;
use crate::secrets::Secrets;
use crate::state::AppState;

pub async fn schedule_post_turn_jobs(state: &AppState, session_id: &[u8], bot_id: &[u8]) {
    let pool = state.pool.clone();
    let session_id = session_id.to_vec();
    let bot_id = bot_id.to_vec();
    let api_key = Secrets::openrouter_key(&state.config);
    let state = state.clone();

    tokio::spawn(async move {
        if let Err(e) =
            run_memory_stubs(&state, &pool, api_key.as_deref(), &session_id, &bot_id).await
        {
            tracing::warn!(%e, "memory stub pipeline failed");
        }
    });
}

async fn run_memory_stubs(
    state: &AppState,
    pool: &SqlitePool,
    api_key: Option<&str>,
    session_id: &[u8],
    bot_id: &[u8],
) -> anyhow::Result<()> {
    let compact_model = state
        .role_model_for_bot(bot_id, ModelRole::MemoryCompact)
        .await?;
    let extract_model = state
        .role_model_for_bot(bot_id, ModelRole::MemoryExtract)
        .await?;
    let embed_model = state
        .role_model_for_bot(bot_id, ModelRole::Embedding)
        .await?;
    let sub_agent_model = state.sub_agent_model_for_bot(bot_id).await?;

    info!(
        session_bytes = session_id.len(),
        %compact_model,
        %extract_model,
        %embed_model,
        %sub_agent_model,
        "memory pipeline stub queued"
    );

    let Some(key) = api_key else {
        return Ok(());
    };

    let client = reqwest::Client::new();
    let _ = openrouter::complete_once(
        &client,
        key,
        &compact_model,
        "Summarize this thread in one sentence (stub).",
    )
    .await;

    let _ = openrouter::complete_once(
        &client,
        key,
        &extract_model,
        "Extract zero or one user fact (stub).",
    )
    .await;

    let _ = openrouter::embedding_once(&client, key, &embed_model, "stub embedding payload").await;

    let count: i64 = sqlx::query_scalar("SELECT message_count FROM sessions WHERE id = ?")
        .bind(session_id)
        .fetch_optional(pool)
        .await?
        .unwrap_or(0);

    info!(%count, "memory stub pass complete");
    Ok(())
}