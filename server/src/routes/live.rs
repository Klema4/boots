//! Tells connected apps what has changed, over a WebSocket.

use crate::{
    auth::verify_device_token,
    ids::{now_unix, parse_entity_id},
    state::AppState,
};
use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
};
use boots_stream::LiveEvent;
use std::{collections::HashSet, sync::Arc, time::Duration};
use tokio::{sync::broadcast, time};
use uuid::Uuid;

#[derive(Clone)]
pub(crate) struct Notice {
    // None is reserved for server-wide changes.
    recipients: Option<Arc<HashSet<Uuid>>>,
    event: LiveEvent,
}

impl AppState {
    pub fn notify_all(&self, event: LiveEvent) {
        let _ = self.live.send(Notice {
            recipients: None,
            event,
        });
    }
    pub fn notify_users(&self, recipients: Vec<Uuid>, event: LiveEvent) {
        let _ = self.live.send(Notice {
            recipients: Some(Arc::new(recipients.into_iter().collect())),
            event,
        });
    }
    pub async fn notify_bot(&self, bot: Uuid, event: LiveEvent) {
        if self.live.receiver_count() == 0 {
            return;
        }
        // One lookup per change, regardless of how many devices are connected.
        let rows = sqlx::query_as::<_, (Uuid, bool)>(
            "SELECT owner_principal_id,is_global FROM bots WHERE id=?1
             UNION ALL SELECT member,0 FROM bot_members WHERE bot_id=?1",
        )
        .bind(bot)
        .fetch_all(&self.pool)
        .await;
        match rows {
            Ok(rows) if rows.first().is_some_and(|r| r.1) => self.notify_all(event),
            Ok(rows) => self.notify_users(rows.into_iter().map(|r| r.0).collect(), event),
            Err(e) => {
                tracing::warn!(%e,"live audience lookup failed");
                self.notify_all(LiveEvent::Sync);
            }
        }
    }
    pub async fn chat_changed(&self, bot: Uuid, session: Uuid, deleted: bool) {
        self.notify_bot(
            bot,
            LiveEvent::Chat {
                bot_id: bot.to_string(),
                session_id: session.to_string(),
                deleted,
            },
        )
        .await;
    }
}

pub(super) async fn upgrade(
    State(state): State<AppState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let (viewer, expires) = authenticated_device(&state, &headers).await?;
    // Subscribe before the initial snapshot so writes during reconnect aren't lost.
    let rx = state.live.subscribe();
    Ok(ws
        // Clients send almost nothing here. The default takes 128 kB for each open app.
        .read_buffer_size(1024)
        .max_message_size(1024)
        .max_frame_size(1024)
        .on_upgrade(move |socket| serve(socket, viewer, expires, rx)))
}

pub(super) async fn authenticated_device(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(Uuid, i64), StatusCode> {
    let token = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_device_token(state, token).map_err(|_| StatusCode::UNAUTHORIZED)?;
    let viewer = parse_entity_id(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?;
    if claims.exp <= now_unix()
        || sqlx::query("SELECT 1 FROM principals WHERE id=?")
            .bind(viewer)
            .fetch_optional(&state.pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .is_none()
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok((viewer, claims.exp))
}

async fn serve(
    mut socket: WebSocket,
    viewer: Uuid,
    expires: i64,
    mut rx: broadcast::Receiver<Notice>,
) {
    let mut heartbeat = time::interval(Duration::from_secs(25));
    heartbeat.set_missed_tick_behavior(time::MissedTickBehavior::Delay);
    heartbeat.tick().await;
    let mut waiting = false;
    let mut next = Some(LiveEvent::Sync);
    loop {
        if now_unix() >= expires {
            break;
        }
        let frame = if let Some(event) = next.take() {
            Message::Text(
                serde_json::to_string(&event)
                    .expect("serializable event")
                    .into(),
            )
        } else {
            tokio::select! {
                incoming=socket.recv()=>match incoming{
                    Some(Ok(Message::Pong(_)))=>{waiting=false;continue}
                    Some(Ok(Message::Ping(_)))=>continue,
                    _=>break,
                },
                _=heartbeat.tick()=>{
                    if waiting {break}
                    waiting=true;
                    Message::Ping(Default::default())
                }
                notice=rx.recv()=>{
                    match notice {
                        Ok(n) if n.recipients.as_ref().is_none_or(|users|users.contains(&viewer))=>next=Some(n.event),
                        Ok(_)=>{},
                        Err(broadcast::error::RecvError::Lagged(_))=>{rx=rx.resubscribe();next=Some(LiveEvent::Sync);}
                        Err(_)=>break,
                    }
                    continue;
                }
            }
        };
        if !matches!(
            time::timeout(Duration::from_secs(10), socket.send(frame)).await,
            Ok(Ok(()))
        ) {
            break;
        }
    }
}
