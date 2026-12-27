//! An opted-in computer advertises one local CLI per socket. A turn reserves
//! that socket until the tool loop ends. Nothing is queued for offline devices.
use crate::{
    desktop::{Desktop, Generation},
    state::AppState,
};
use axum::{
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::StatusCode,
    response::Response,
};
use boots_stream::providers::{MessageImage, Provider};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, mpsc},
    time::timeout,
};
use uuid::Uuid;

#[derive(Default)]
pub(crate) struct Relays(Mutex<HashMap<(Uuid, Provider), Vec<Computer>>>);

struct Computer {
    tx: mpsc::Sender<Turn>,
    gate: Arc<Semaphore>,
}

struct Turn {
    _permit: OwnedSemaphorePermit,
    session: Uuid,
    bot: Uuid,
    images: Vec<MessageImage>,
    requests: mpsc::Receiver<Generation>,
}

impl Relays {
    pub fn available(&self, user: Uuid) -> Vec<Provider> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|((owner, _), computers)| {
                *owner == user && computers.iter().any(|c| !c.tx.is_closed())
            })
            .map(|((_, provider), _)| *provider)
            .collect()
    }

    pub fn reserve(
        &self,
        user: Uuid,
        provider: Provider,
        session: Uuid,
        bot: Uuid,
        images: &[MessageImage],
    ) -> Result<Desktop, StatusCode> {
        if provider == Provider::Antigravity && !images.is_empty() {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        // Release the registry lock before copying a potentially large attachment.
        let (tx, permit) = self
            .0
            .lock()
            .unwrap()
            .get(&(user, provider))
            .and_then(|computers| {
                computers
                    .iter()
                    .rev()
                    .filter(|c| !c.tx.is_closed())
                    .find_map(|c| Some((c.tx.clone(), c.gate.clone().try_acquire_owned().ok()?)))
            })
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        let (desktop, requests) = Desktop::channel();
        let turn = Turn {
            _permit: permit,
            session,
            bot,
            images: images.to_vec(),
            requests,
        };
        tx.try_send(turn)
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        Ok(desktop)
    }
}

pub(super) async fn upgrade(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(provider): Path<Provider>,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let (owner, expires) = super::live::authenticated_device(&state, &headers).await?;
    Ok(ws
        .max_message_size(1024 * 1024)
        .on_upgrade(move |mut ws| async move {
            let (tx, mut turns) = mpsc::channel(1);
            let key = (owner, provider);
            state
                .relays
                .0
                .lock()
                .unwrap()
                .entry(key)
                .or_default()
                .push(Computer {
                    tx: tx.clone(),
                    gate: Arc::new(Semaphore::new(1)),
                });
            state.notify_users(vec![owner], boots_stream::LiveEvent::Providers);
            let ttl = Duration::from_secs((expires - crate::ids::now_unix()).max(0) as u64);
            let _ = timeout(
                ttl,
                serve(&mut ws, &state.pool, owner, provider, &mut turns),
            )
            .await;
            let mut entries = state.relays.0.lock().unwrap();
            if let Some(computers) = entries.get_mut(&key) {
                computers.retain(|c| !c.tx.same_channel(&tx));
                if computers.is_empty() {
                    entries.remove(&key);
                }
            }
            drop(entries);
            state.notify_users(vec![owner], boots_stream::LiveEvent::Providers);
        }))
}

// Keep idle proxies alive and detect an unplugged computer even between rounds.
async fn receive(ws: &mut WebSocket) -> anyhow::Result<String> {
    loop {
        match timeout(Duration::from_secs(30), ws.recv()).await {
            Err(_) => {
                ws.send(Message::Ping(Default::default())).await?;
                match timeout(Duration::from_secs(10), ws.recv())
                    .await?
                    .transpose()?
                {
                    Some(Message::Pong(_) | Message::Ping(_)) => continue,
                    Some(Message::Text(data)) => return Ok(data.to_string()),
                    _ => anyhow::bail!("Desktop closed"),
                }
            }
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
            Ok(Some(Ok(Message::Text(data)))) => return Ok(data.to_string()),
            _ => anyhow::bail!("Desktop closed"),
        }
    }
}

async fn serve(
    ws: &mut WebSocket,
    pool: &sqlx::SqlitePool,
    owner: Uuid,
    provider: Provider,
    turns: &mut mpsc::Receiver<Turn>,
) -> anyhow::Result<()> {
    loop {
        let mut turn = tokio::select! {
            _ = receive(ws) => return Ok(()),
            Some(turn) = turns.recv() => turn,
        };
        loop {
            let mut request = tokio::select! {
                _ = receive(ws) => return Ok(()),
                request = turn.requests.recv() => match request { Some(r) => r, None => break },
            };
            super::desktop::ensure_access(pool, turn.session, owner, request.shared).await?;
            let mut images = turn.images.clone();
            if let Some(data_base64) = request.screen {
                images.push(MessageImage {
                    name: "desktop.jpg".into(),
                    mime_type: "image/jpeg".into(),
                    data_base64,
                });
            }
            let data = boots_stream::providers::Generation {
                provider,
                bot_id: turn.bot.to_string(),
                prompt: request.prompt,
                images,
            };
            timeout(
                Duration::from_secs(15),
                ws.send(Message::Text(serde_json::to_string(&data)?.into())),
            )
            .await??;
            // Closing the socket cancels the local process and prevents a late
            // answer from being mistaken for a different turn's response.
            let reply = tokio::select! {
                _ = request.answer.closed() => return Ok(()),
                reply = timeout(Duration::from_secs(200), receive(ws)) => reply??,
            };
            super::desktop::ensure_access(pool, turn.session, owner, request.shared).await?;
            if reply.is_empty() {
                break;
            }
            let _ = request.answer.send(reply);
        }
    }
}
