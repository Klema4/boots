//! One WebSocket per linked application. It subscribes only to messages, so Discord sends no
//! lists of servers, channels or members and an idle connection costs almost nothing.

use super::{Link, chat};
use anyhow::{Context, Result};
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, value::RawValue};
use std::{sync::Arc, time::Duration};
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

const GUILD_MESSAGES: u64 = 1 << 9;
const DIRECT_MESSAGES: u64 = 1 << 12;
const MESSAGE_CONTENT: u64 = 1 << 15;

#[derive(Deserialize)]
struct Frame<'a> {
    op: u8,
    s: Option<u64>,
    #[serde(borrow)]
    t: Option<&'a str>,
    #[serde(borrow)]
    d: Option<&'a RawValue>,
}

/// What is needed to continue after a short disconnection without losing messages.
struct Session {
    id: String,
    url: String,
    seq: u64,
}

enum End {
    Reconnect,
    /// Trying again cannot help.
    Refused(&'static str),
    ContentRefused,
}

fn jitter() -> f64 {
    rand::random::<f64>()
}

pub(super) async fn run(link: Arc<Link>, mut content: bool) {
    let mut session = None;
    let mut failures = 0u32;
    loop {
        let started = Instant::now();
        match connection(&link, &mut session, content).await {
            Ok(End::Reconnect) => {}
            Ok(End::ContentRefused) => {
                content = false;
                link.status.note("Discord does not allow this app to read all messages. Turn on Message Content Intent on its Bot page.");
            }
            Ok(End::Refused(reason)) => {
                tracing::warn!(reason, "discord connection refused");
                link.status.set(false, Some(reason));
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "discord connection failed");
                link.status.set(false, Some("Discord cannot be reached. Boots keeps trying."));
            }
        }
        failures = if started.elapsed() > Duration::from_secs(60) {
            0
        } else {
            failures + 1
        };
        let wait = 2f64.powi(failures.min(8) as i32) * (0.5 + jitter() / 2.);
        sleep(Duration::from_secs_f64(wait)).await;
    }
}

async fn connection(link: &Arc<Link>, session: &mut Option<Session>, content: bool) -> Result<End> {
    let url = match session {
        Some(session) => session.url.clone(),
        None => link.api.get("/gateway/bot").await?["url"]
            .as_str()
            .context("no gateway address")?
            .to_owned(),
    };
    let config = WebSocketConfig::default()
        .read_buffer_size(8 * 1024)
        .write_buffer_size(0)
        .max_message_size(Some(4 << 20))
        .max_frame_size(Some(4 << 20));
    let address = format!("{}/?v=10&encoding=json", url.trim_end_matches('/'));
    let (mut socket, _) = timeout(
        Duration::from_secs(15),
        connect_async_with_config(address, Some(config), true),
    )
    .await??;

    let mut beat = Duration::from_secs(45);
    let mut next_beat = Instant::now() + beat;
    let mut acknowledged = true;
    loop {
        let received = tokio::select! {
            received = socket.next() => received,
            () = tokio::time::sleep_until(next_beat) => {
                if !acknowledged {
                    // Dropping the socket without a close code keeps the session alive.
                    return Ok(End::Reconnect);
                }
                acknowledged = false;
                next_beat = Instant::now() + beat;
                let seq = session.as_ref().map(|s| s.seq);
                socket.send(Message::text(json!({"op": 1, "d": seq}).to_string())).await?;
                continue;
            }
        };
        let text = match received {
            Some(Ok(Message::Text(text))) => text,
            Some(Ok(Message::Close(frame))) => {
                return Ok(match frame.map(|f| u16::from(f.code)) {
                    Some(4004) => End::Refused("Discord no longer accepts the Bot Token. Connect the app again with a new one."),
                    Some(4014) if content => End::ContentRefused,
                    Some(4010..=4014) => End::Refused("Discord refused the connection."),
                    Some(4007 | 4009) => {
                        *session = None;
                        End::Reconnect
                    }
                    _ => End::Reconnect,
                });
            }
            Some(Ok(_)) => {
                socket.flush().await?;
                continue;
            }
            Some(Err(_)) | None => return Ok(End::Reconnect),
        };
        let Ok(frame) = serde_json::from_str::<Frame>(&text) else {
            continue;
        };
        if let (Some(seq), Some(session)) = (frame.s, session.as_mut()) {
            session.seq = seq;
        }
        let data = frame.d.map_or("null", RawValue::get);
        match frame.op {
            10 => {
                #[derive(Deserialize)]
                struct Hello {
                    heartbeat_interval: u64,
                }
                let hello: Hello = serde_json::from_str(data)?;
                beat = Duration::from_millis(hello.heartbeat_interval.max(1000));
                next_beat = Instant::now() + beat.mul_f64(jitter());
                let token = link.api.token();
                let greeting = match session {
                    Some(s) => json!({"op": 6, "d": {"token": token, "session_id": s.id, "seq": s.seq}}),
                    None => json!({"op": 2, "d": {
                        "token": token,
                        "intents": GUILD_MESSAGES | DIRECT_MESSAGES | if content { MESSAGE_CONTENT } else { 0 },
                        "properties": {"os": std::env::consts::OS, "browser": "boots", "device": "boots"},
                    }}),
                };
                socket.send(Message::text(greeting.to_string())).await?;
            }
            11 => acknowledged = true,
            1 => next_beat = Instant::now(),
            7 => return Ok(End::Reconnect),
            9 => {
                if data != "true" {
                    *session = None;
                }
                sleep(Duration::from_secs_f64(1. + 4. * jitter())).await;
                return Ok(End::Reconnect);
            }
            0 => match frame.t {
                Some("READY") => {
                    #[derive(Deserialize)]
                    struct Ready {
                        session_id: String,
                        resume_gateway_url: String,
                        user: Id,
                        application: Id,
                    }
                    #[derive(Deserialize)]
                    struct Id {
                        id: String,
                    }
                    let ready: Ready = serde_json::from_str(data)?;
                    if ready.application.id != link.application {
                        return Ok(End::Refused("The Bot Token was replaced with one of another app. Turn the chat off and on again."));
                    }
                    let _ = link.me.set(ready.user.id);
                    *session = Some(Session {
                        id: ready.session_id,
                        url: ready.resume_gateway_url,
                        seq: frame.s.unwrap_or(0),
                    });
                    link.status.set(true, None);
                }
                Some("RESUMED") => link.status.set(true, None),
                Some("MESSAGE_CREATE") => {
                    if let Some(event) = chat::relevant(link, data) {
                        tokio::spawn(chat::message(link.clone(), event));
                    }
                }
                Some("INTERACTION_CREATE") => {
                    if let Ok(event) = serde_json::from_str(data) {
                        tokio::spawn(chat::interaction(link.clone(), event));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}
