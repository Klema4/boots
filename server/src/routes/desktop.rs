//! A turn answered by a model on the user's computer, over a WebSocket. See `relay.rs` for phones.

use crate::{auth::AuthPrincipal, desktop::Desktop, state::AppState};
use axum::{
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use futures::StreamExt;
use serde_json::json;
use std::time::Duration;
use tokio::time::timeout;

pub(super) async fn upgrade(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Path(session_id): Path<String>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.max_message_size(super::sessions::MAX_MESSAGE_BODY_BYTES)
        .max_frame_size(super::sessions::MAX_MESSAGE_BODY_BYTES)
        .on_upgrade(move |mut ws| async move {
            if let Err(error) = serve(&mut ws, state, auth, session_id).await {
                let frame = json!({"type":"error","message":error.to_string()});
                let _ = timeout(
                    Duration::from_secs(5),
                    ws.send(Message::Text(frame.to_string().into())),
                )
                .await;
            }
        })
}

async fn read(ws: &mut WebSocket) -> anyhow::Result<String> {
    loop {
        match ws.recv().await.transpose()? {
            Some(Message::Text(text)) => return Ok(text.to_string()),
            Some(Message::Ping(_) | Message::Pong(_)) => continue,
            _ => anyhow::bail!("Desktop disconnected"),
        }
    }
}

async fn serve(
    ws: &mut WebSocket,
    state: AppState,
    auth: AuthPrincipal,
    session_id: String,
) -> anyhow::Result<()> {
    let first = timeout(Duration::from_secs(15), read(ws)).await??;
    let body = serde_json::from_str(&first)?;
    let (desktop, mut requests) = Desktop::channel();
    let pool = state.pool.clone();
    let owner = crate::ids::parse_entity_id(&auth.principal_id)?;
    let session = crate::ids::parse_entity_id(&session_id)?;
    let response = super::sessions::run_turn(state, auth, session_id, body, Some(desktop))
        .await
        .map_err(|status| anyhow::anyhow!("Chat unavailable ({status})"))?;
    let mut events = response.into_body().into_data_stream();
    // Polling the reply stream drives the same tool loop and persistence
    // handoff as HTTP. A closed socket drops the loop and the session lock.
    loop {
        let frame = tokio::select! {
            event = events.next() => match event {
                Some(event) => String::from_utf8(event?.to_vec())?,
                None => return Ok(()),
            },
            Some(request) = requests.recv() => {
                ensure_access(&pool, session, owner, request.shared).await?;
                let data = json!({"type":"provider.generate","text":request.prompt,"computer_jpeg":request.screen});
                timeout(Duration::from_secs(15), ws.send(Message::Text(data.to_string().into()))).await??;
                let reply = timeout(Duration::from_secs(200), read(ws)).await??;
                anyhow::ensure!(reply.len() <= 1024 * 1024, "Reply too large");
                // Sharing or archiving a bot while the CLI runs invalidates the turn.
                ensure_access(&pool, session, owner, request.shared).await?;
                let _ = request.answer.send(reply);
                continue;
            }
        };
        timeout(
            Duration::from_secs(15),
            ws.send(Message::Text(frame.into())),
        )
        .await??;
    }
}

pub(super) async fn ensure_access(
    pool: &sqlx::SqlitePool,
    session: uuid::Uuid,
    viewer: uuid::Uuid,
    shared: bool,
) -> anyhow::Result<()> {
    let allowed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sessions JOIN bot_scope ON bot=bot_id
         WHERE id=? AND shared=? AND bot_id IN (SELECT bot FROM bot_access WHERE viewer=?))",
    )
    .bind(session)
    .bind(shared)
    .bind(viewer)
    .fetch_one(pool)
    .await?;
    anyhow::ensure!(allowed, "Chat access changed during generation");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::issue_device_token, ids::new_entity_id};
    use boots_client::{BootsClient, CreateBotRequest, StreamItem};
    use futures::TryStreamExt;

    async fn test_server() -> anyhow::Result<(
        AppState,
        String,
        uuid::Uuid,
        uuid::Uuid,
        tokio::task::JoinHandle<()>,
    )> {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
        crate::db::run_migrations(&pool).await?;
        let mut config = crate::config::Config::from_env()?;
        config.openrouter_api_key = None;
        let state = AppState::new(
            pool.clone(),
            config,
            crate::models::ModelRegistry::load(None)?,
            Default::default(),
        );
        let owner = new_entity_id();
        let other = new_entity_id();
        for user in [owner, other] {
            sqlx::query("INSERT INTO principals(id, created_at) VALUES (?,1)")
                .bind(user)
                .execute(&pool)
                .await?;
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let app = crate::routes::api_v1().with_state(state.clone());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Ok((state, base, owner, other, server))
    }

    #[tokio::test]
    async fn reactions_follow_the_selected_desktop_and_can_be_ignored() -> anyhow::Result<()> {
        let (state, base, owner, _, server) = test_server().await?;
        let api =
            BootsClient::new(&base).with_token(issue_device_token(&state, &owner.to_string())?);
        let bot = api
            .create_bot(&CreateBotRequest {
                name: "Anna".into(),
                ..Default::default()
            })
            .await?;
        let chat = api.create_session(&bot.id).await?;
        let sid = &chat.session_id;
        let turn = api
            .post_desktop_message(
                sid,
                &chat.continuation_token,
                "I did it!",
                vec![],
                |prompt| async move {
                    assert!(prompt.contains("[react:🎉]"));
                    Ok("[react:🎉] Well done!".into())
                },
            )
            .await?;
        let _: Vec<_> = turn.try_collect().await?;
        let page = api.list_messages(sid, 100).await?;
        assert_eq!(page.messages[0].reactions, ["🎉"]);
        assert_eq!(page.messages[1].content, "Well done!");
        let seq = page.messages[1].seq;
        for (emoji, answer, count) in [("❤️", "[ignore]", 2), ("😂", "Thanks!", 3)] {
            let toggle = api.toggle_reaction(sid, seq, emoji).await?;
            assert!(toggle.added);
            let before = api.list_messages(sid, 100).await?;
            let reply = api
                .post_desktop_visual(
                    sid,
                    &before.continuation_token,
                    "",
                    vec![],
                    false,
                    Some((seq, emoji.into())),
                    move |prompt, _| async move {
                        assert!(prompt.contains(&format!("reacted with {emoji}")));
                        assert!(!prompt.contains("Available functions"));
                        Ok(answer.to_string())
                    },
                )
                .await?;
            let _: Vec<_> = reply.try_collect().await?;
            let saved = api.list_messages(sid, 100).await?;
            assert_eq!(saved.messages.len(), count);
            assert!(!api.toggle_reaction(sid, seq, emoji).await?.added);
        }
        let saved = api.list_messages(sid, 100).await?;
        assert_eq!(saved.messages[2].content, "Thanks!");
        assert_eq!(saved.messages[2].role, "assistant");
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn longer_dialogue_streams_in_order_and_stops_at_the_limit() -> anyhow::Result<()> {
        let (state, base, owner, _, server) = test_server().await?;
        let api =
            BootsClient::new(&base).with_token(issue_device_token(&state, &owner.to_string())?);
        let mut bots = Vec::new();
        for name in ["Anna", "Petr"] {
            bots.push(
                api.create_bot(&CreateBotRequest {
                    name: name.into(),
                    instructions: Some(format!("Private {name}")),
                    ..Default::default()
                })
                .await?,
            );
        }
        let peer = uuid::Uuid::parse_str(&bots[1].id)?;
        for (rounds, expected) in [(3, 6), (12, 24), (99, 24)] {
            let chat = api.create_session(&bots[0].id).await?;
            let mut step = 0;
            let stream = api
                .post_desktop_message(
                    &chat.session_id,
                    &chat.continuation_token,
                    "Discuss tea with Petr. Private context.",
                    vec![],
                    move |prompt| {
                        let i = step;
                        step += 1;
                        async move {
                            if i == 0 {
                                assert!(prompt.contains("rounds"));
                                let marker = prompt
                                    .split_once(r#""boots_call":""#)
                                    .unwrap()
                                    .1
                                    .split('"')
                                    .next()
                                    .unwrap();
                                return Ok(json!({"boots_call":marker, "name":"message_bot",
                                "arguments":{"bot_id":peer,"message":"Tea 0","rounds":rounds}})
                                .to_string());
                            }
                            assert!(!prompt.contains("Available functions"));
                            for previous in 0..i {
                                assert!(prompt.contains(&format!("Tea {previous}")));
                            }
                            if i == expected {
                                assert!(prompt.contains("Private context"));
                                return Ok("Summary".into());
                            }
                            assert!(i < expected);
                            assert_eq!(prompt.contains("Private Anna"), i % 2 == 0);
                            assert_eq!(prompt.contains("Private Petr"), i % 2 == 1);
                            assert!(!prompt.contains("Private context"));
                            Ok(format!("Tea {i}"))
                        }
                    },
                )
                .await?;
            let events: Vec<_> = timeout(Duration::from_secs(8), stream.try_collect()).await??;
            let lengths: Vec<_> = events
                .iter()
                .filter_map(|event| match event {
                    StreamItem::DialogueUpdated(d) => Some(d.messages().count()),
                    _ => None,
                })
                .collect();
            assert_eq!(lengths, (2..expected).collect::<Vec<_>>());
            let saved = api.list_messages(&chat.session_id, 100).await?;
            assert_eq!(saved.messages.len(), 2);
            assert_eq!(saved.messages[1].content, "Summary");
            let exchange = saved.messages[1].bot_exchange.as_ref().unwrap();
            assert!(exchange.ok);
            assert_eq!(
                exchange
                    .dialogue
                    .as_ref()
                    .unwrap()
                    .messages()
                    .collect::<Vec<_>>(),
                (0..expected)
                    .map(|i| format!("Tea {i}"))
                    .collect::<Vec<_>>()
            );
        }
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn bot_message_is_isolated_and_persisted() -> anyhow::Result<()> {
        let (state, base, owner, other, server) = test_server().await?;
        let pool = state.pool.clone();
        let client = |id: uuid::Uuid| {
            BootsClient::new(&base).with_token(issue_device_token(&state, &id.to_string()).unwrap())
        };
        let api = client(owner);
        let bot = api
            .create_bot(&CreateBotRequest {
                name: "Anna".into(),
                instructions: Some("Private instructions".into()),
                ..Default::default()
            })
            .await?;
        let chat = api.create_session(&bot.id).await?;
        let peer = api
            .create_bot(&CreateBotRequest {
                name: "Petr".into(),
                instructions: Some("Tea expert".into()),
                ..Default::default()
            })
            .await?;
        client(other)
            .create_bot(&CreateBotRequest {
                name: "Hidden".into(),
                ..Default::default()
            })
            .await?;
        let recipient = uuid::Uuid::parse_str(&peer.id)?;
        let mut round = 0;
        let stream = api.post_desktop_message(&chat.session_id, &chat.continuation_token,
            "Zeptej se Petra na čaj.", vec![], move |prompt| {
                round += 1;
                let id = peer.id.clone();
                async move {
                    match round {
                        1 => {
                            assert!(prompt.contains("message_bot") && prompt.contains(&id));
                            assert!(!prompt.contains("Hidden") && !prompt.contains("Tea expert"));
                            let marker = prompt.split_once(r#""boots_call":""#).unwrap().1.split('"').next().unwrap();
                            Ok(json!({"boots_call":marker,"name":"message_bot","arguments":{"bot_id":id,"message":"Jaký čaj?"}}).to_string())
                        }
                        2 => {
                            assert!(prompt.contains("Tea expert") && prompt.contains("Jaký čaj?"));
                            assert!(!prompt.contains("Private instructions") && !prompt.contains("Zeptej") && !prompt.contains("Available functions"));
                            Ok("Zelený.".into())
                        }
                        3 => {
                            assert!(prompt.contains("Zelený.") && !prompt.contains("Available functions"));
                            Ok("Petr doporučuje zelený čaj.".into())
                        }
                        _ => panic!("unexpected round")
                    }
                }
            }).await?;
        let events: Vec<_> = timeout(Duration::from_secs(8), stream.try_collect()).await??;
        assert!(events.iter().any(
            |e| matches!(e, StreamItem::ToolStarted {connector, ..} if connector == "Anna → Petr")
        ));
        let saved = api.list_messages(&chat.session_id, 100).await?;
        let answer = &saved.messages[1];
        assert_eq!(answer.content, "Petr doporučuje zelený čaj.");
        let exchange = answer.bot_exchange.as_ref().unwrap();
        assert_eq!(exchange.route, "Anna → Petr");
        let d = exchange.dialogue.as_ref().unwrap();
        assert_eq!(d.recipient_id, recipient.to_string());
        assert_eq!(d.message, "Jaký čaj?");
        assert_eq!(d.reply.as_deref(), Some("Zelený."));
        assert!(events.iter().any(|e| matches!(e, StreamItem::ToolStarted { dialogue: Some(live), .. }
            if live.reply.is_none() && live.sent_at == d.sent_at && live.recipient_id == d.recipient_id)));
        assert!(events.iter().any(
            |e| matches!(e, StreamItem::ToolCompleted { dialogue: Some(live), .. }
            if live.reply == d.reply && live.sent_at == d.sent_at)
        ));
        assert!(
            exchange.ok
                && exchange.summary.contains("Jaký čaj?")
                && exchange.summary.contains("Zelený.")
        );
        assert!(events.iter().any(|e| matches!(e, StreamItem::ToolCompleted {summary, ok:true, ..} if summary == &exchange.summary)));
        // A recipient shared after discovery must no longer receive the message.
        let mut dispatched = false;
        let denied = api.post_desktop_message(&chat.session_id, &saved.continuation_token,
            "Zeptej se Petra znovu.", vec![], move |prompt| {
                let db = pool.clone();
                let first = !dispatched;
                dispatched = true;
                async move {
                    if first {
                        assert!(prompt.contains(&recipient.to_string()));
                        sqlx::query("INSERT INTO bot_members(bot_id,member) VALUES (?,?)")
                            .bind(recipient).bind(other).execute(&db).await?;
                        let marker = prompt.split_once(r#""boots_call":""#).unwrap().1.split('"').next().unwrap();
                        Ok(json!({"boots_call":marker,"name":"message_bot","arguments":{"bot_id":recipient,"message":"Again"}}).to_string())
                    } else {
                        assert!(prompt.contains("No message sent") && !prompt.contains("Tea expert"));
                        Ok("Nedostupný.".into())
                    }
                }
            }).await?;
        let events: Vec<_> = denied.try_collect().await?;
        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamItem::ToolCompleted { ok: false, .. }))
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamItem::ToolStarted { .. }))
        );
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn private_desktop_turn_preserves_tools_and_history_without_openrouter()
    -> anyhow::Result<()> {
        let (state, base, owner, other, server) = test_server().await?;
        let pool = state.pool.clone();
        let client = |id: uuid::Uuid| {
            BootsClient::new(&base).with_token(issue_device_token(&state, &id.to_string()).unwrap())
        };
        let api = client(owner);
        let bot = api
            .create_bot(&CreateBotRequest {
                name: "Anna".into(),
                instructions: Some("Private instructions".into()),
                ..Default::default()
            })
            .await?;
        let chat = api.create_session(&bot.id).await?;
        let sid = &chat.session_id;
        let token = &chat.continuation_token;
        let mut round = 0;
        let stream = api.post_desktop_message(sid, token, "Pamatuj si, že mám rád čaj.", vec![], move |prompt| {
            round += 1;
            async move {
                assert!(prompt.contains("Private instructions") && prompt.contains("mám rád čaj"));
                let marker = prompt.split_once(r#""boots_call":""#).unwrap().1.split('"').next().unwrap();
                match round {
                    1 => Ok(json!({"boots_call": marker, "name":"save_memory","arguments":{"content":"Uživatel má rád čaj."}}).to_string()),
                    2 => {
                        assert!(prompt.contains("saved"));
                        Ok(json!({"boots_call":marker, "name":"save_memory","arguments":{"content":"x".repeat(2000)}}).to_string())
                    }
                    3 => {
                        Ok(json!({"boots_call":marker, "name":"ask_user","arguments":{"question":"Jaký čaj?", "options":["Zelený","Černý"],"multiple":false}}).to_string())
                    }
                    _ => panic!("unexpected round")
                }
            }
        }).await?;
        let events: Vec<_> = timeout(Duration::from_secs(8), stream.try_collect()).await??;
        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamItem::ToolCompleted { ok: true, .. }))
        );
        assert!(events.iter().any(|e| matches!(e, StreamItem::Question(_))));
        let saved = client(owner).list_messages(sid, 100).await?;
        assert_eq!(saved.messages.len(), 2);
        assert!(saved.messages[0].tool_results.is_empty());
        let results = &saved.messages[1].tool_results;
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].tool, "save_memory");
        assert_eq!(results[0].summary, "Memory saved");
        assert!(results[0].ok);
        assert_eq!(results[1].summary, "Memory not saved");
        assert!(!results[1].ok);
        assert_eq!(
            saved.messages[1].question.as_ref().unwrap().question,
            "Jaký čaj?"
        );
        assert!(
            matches!(events.last(), Some(StreamItem::TurnCompleted{continuation_token}) if *continuation_token == saved.continuation_token)
        );
        let reject = |_| async { panic!("should not expose the prompt") };
        let stale = api
            .post_desktop_message(sid, token, "stale", vec![], reject)
            .await?;
        assert!(
            stale
                .try_collect::<Vec<_>>()
                .await
                .unwrap_err()
                .to_string()
                .contains("409")
        );
        let next = api
            .post_desktop_message(
                sid,
                &saved.continuation_token,
                "Zelený",
                vec![],
                |prompt| async move {
                    assert!(prompt.contains("Jaký čaj?") && prompt.contains("Zelený / Černý"));
                    Ok("Výborně.".to_owned())
                },
            )
            .await?;
        let _: Vec<_> = next.try_collect().await?;
        let saved = api.list_messages(sid, 100).await?;
        assert_eq!(saved.messages[3].content, "Výborně.");
        let interrupted = api.create_session(&bot.id).await?;
        let failed = api
            .post_desktop_message(
                &interrupted.session_id,
                &interrupted.continuation_token,
                "Incomplete",
                vec![],
                |_| async { anyhow::bail!("Stopped") },
            )
            .await?;
        assert!(failed.try_collect::<Vec<_>>().await.is_err());
        let interrupted_id = uuid::Uuid::parse_str(&interrupted.session_id)?;
        let lock = timeout(
            Duration::from_secs(3),
            state.turn_lock(interrupted_id).lock_owned(),
        )
        .await?;
        let abandoned = api.list_messages(&interrupted.session_id, 100).await?;
        assert_eq!(abandoned.continuation_token, interrupted.continuation_token);
        assert_eq!(abandoned.messages.len(), 1);
        assert_eq!(abandoned.messages[0].role, "user");
        drop(lock);

        let bots = pool.clone();
        let bot_id = uuid::Uuid::parse_str(&bot.id)?;
        let changed = api
            .post_desktop_message(
                &interrupted.session_id,
                &abandoned.continuation_token,
                "Share during reply",
                vec![],
                move |_| {
                    let db = bots.clone();
                    async move {
                        sqlx::query("INSERT INTO bot_members(bot_id,member) VALUES (?,?)")
                            .bind(bot_id)
                            .bind(other)
                            .execute(&db)
                            .await?;
                        Ok("Private response".into())
                    }
                },
            )
            .await?;
        assert!(changed.try_collect::<Vec<_>>().await.is_err());
        assert!(
            api.list_messages(&interrupted.session_id, 100)
                .await?
                .messages
                .iter()
                .all(|m| m.role == "user")
        );
        for (user, model) in [(owner, "model A"), (other, "model B")] {
            let client = client(user);
            let before = client.list_messages(sid, 100).await?;
            let reply = client.post_desktop_message(sid, &before.continuation_token, "Hello", vec![],
                move |prompt| async move {
                    assert!(!prompt.contains("Private instructions"));
                    assert!(!prompt.contains("save_memory"));
                    Ok(model.to_owned())
                }).await?;
            let _: Vec<_> = reply.try_collect().await?;
            let after = api.list_messages(sid, 100).await?;
            assert_eq!(after.messages.last().unwrap().content, model);
            assert_eq!(after.messages[after.messages.len()-2].author_id, Some(user.to_string()));
        }
        let sid_uuid = uuid::Uuid::parse_str(sid)?;
        sqlx::query("DELETE FROM bot_members WHERE bot_id=?").bind(bot_id).execute(&pool).await?;
        assert!(super::ensure_access(&pool, sid_uuid, other, true).await.is_err());
        assert!(super::ensure_access(&pool, sid_uuid, owner, true).await.is_err());
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn phone_can_stop_a_busy_provider_without_queuing_another_chat() -> anyhow::Result<()> {
        use boots_client::providers::{ChatRoute, Provider};
        let (state, base, owner, _, server) = test_server().await?;
        let phone =
            BootsClient::new(&base).with_token(issue_device_token(&state, &owner.to_string())?);
        let bot = phone
            .create_bot(&CreateBotRequest {
                name: "Phone".into(),
                ..Default::default()
            })
            .await?;
        let first = phone.create_session(&bot.id).await?;
        let second = phone.create_session(&bot.id).await?;
        let computer = phone.clone();
        let provider = Provider::Codex;
        let route = Some(ChatRoute::Desktop { provider });
        let (tx, mut started) = tokio::sync::mpsc::channel(1);
        let worker = tokio::spawn(async move {
            computer
                .serve_provider(provider, move |_| {
                    tx.try_send(()).unwrap();
                    std::future::pending()
                })
                .await
        });
        let limit = Duration::from_secs(5);
        timeout(limit, async {
            while phone.providers().await.unwrap().desktop.is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await?;
        let stream = phone
            .post_routed_message(
                &first.session_id,
                &first.continuation_token,
                "first",
                vec![],
                route.clone(),
            )
            .await?;
        assert_eq!(timeout(limit, started.recv()).await?, Some(()));
        assert!(
            phone
                .post_routed_message(
                    &second.session_id,
                    &second.continuation_token,
                    "second",
                    vec![],
                    route
                )
                .await
                .is_err()
        );
        assert!(
            phone
                .list_messages(&second.session_id, 100)
                .await?
                .messages
                .is_empty()
        );
        phone.stop_reply(&first.session_id).await?;
        timeout(limit, stream.try_collect::<Vec<_>>()).await??;
        assert!(timeout(limit, worker).await??.is_err());
        assert!(phone.providers().await?.desktop.is_empty());
        assert!(
            phone
                .list_messages(&first.session_id, 100)
                .await?
                .messages
                .iter()
                .all(|m| m.role == "user")
        );
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn phone_uses_only_its_own_online_computer() -> anyhow::Result<()> {
        use boots_client::providers::{ChatRoute, Provider};
        let (state, base, owner, other, server) = test_server().await?;
        let client = |id: uuid::Uuid| {
            BootsClient::new(&base).with_token(issue_device_token(&state, &id.to_string()).unwrap())
        };
        let phone = client(owner);
        let bot = phone
            .create_bot(&CreateBotRequest {
                name: "Phone".into(),
                ..Default::default()
            })
            .await?;
        sqlx::query("INSERT INTO bot_members(bot_id,member) VALUES (?,?)")
            .bind(bot.id.parse::<uuid::Uuid>()?)
            .bind(other)
            .execute(&state.pool)
            .await?;
        for provider in [
            Provider::Codex,
            Provider::Claude,
            Provider::Antigravity,
            Provider::OpenCode,
            Provider::Copilot,
            Provider::Ollama,
            Provider::LmStudio,
        ] {
            let route = ChatRoute::Desktop { provider };
            let chat = phone.create_session(&bot.id).await?;
            let sid = &chat.session_id;
            let offline = phone
                .post_routed_message(
                    sid,
                    &chat.continuation_token,
                    "offline",
                    vec![],
                    Some(route.clone()),
                )
                .await;
            assert!(offline.is_err());
            assert!(phone.list_messages(sid, 100).await?.messages.is_empty());
            let computer = client(owner);
            let worker = tokio::spawn(async move {
                computer
                    .serve_provider(provider, move |request| async move {
                        assert_eq!(request.provider, provider);
                        assert!(request.prompt.contains("Phone request"));
                        if provider != Provider::Antigravity {
                            assert_eq!(request.images[0].data_base64, "aGk=");
                        }
                        Ok(format!("{provider:?} reply"))
                    })
                    .await
            });
            timeout(Duration::from_secs(3), async {
                while !phone.providers().await.unwrap().desktop.contains(&provider) {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await?;
            assert!(client(other).providers().await?.desktop.is_empty());
            // Both members can read this chat, but only one paired a computer.
            let guest = client(other);
            let page = guest.list_messages(sid, 100).await?;
            let denied = guest.post_routed_message(
                sid, &page.continuation_token, "Use someone else's computer", vec![], Some(route.clone()),
            ).await;
            assert!(denied.is_err());
            assert!(phone.list_messages(sid, 100).await?.messages.is_empty());
            let mut images = vec![boots_client::MessageImage {
                name: "phone.png".into(),
                mime_type: "image/png".into(),
                data_base64: "aGk=".into(),
            }];
            if provider == Provider::Antigravity {
                assert!(
                    phone
                        .post_routed_message(
                            sid,
                            &chat.continuation_token,
                            "photo",
                            images.clone(),
                            Some(route.clone())
                        )
                        .await
                        .is_err()
                );
                images.clear();
            }
            let stream = phone
                .post_routed_message(
                    sid,
                    &chat.continuation_token,
                    "Phone request",
                    images,
                    Some(route.clone()),
                )
                .await?;
            let events = timeout(Duration::from_secs(5), stream.try_collect::<Vec<_>>()).await??;
            assert!(matches!(
                events.last(),
                Some(StreamItem::TurnCompleted { .. })
            ));
            let saved = phone.list_messages(sid, 100).await?;
            assert_eq!(saved.messages[1].content, format!("{provider:?} reply"));
            worker.abort();
        }
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn private_chat_bills_the_explicit_key_and_never_retries_with_the_server_key()
    -> anyhow::Result<()> {
        use crate::routes::multiplayer::call;
        use axum::{http::HeaderMap, routing::post};
        use serde_json::Value;
        let (mut state, _, owner, other, server) = test_server().await?;
        server.abort();
        let token = issue_device_token(&state, &owner.to_string())?;
        let app = crate::routes::api_v1().with_state(state.clone());
        let bot = call(&app, "POST", "bots", &token, json!({"name":"Private"}), 200).await;
        let id = bot["id"].as_str().unwrap();
        let (seen, mut requests) = tokio::sync::mpsc::unbounded_channel();
        let fixture = axum::Router::new().route(
            "/",
            post(
                move |headers: HeaderMap, axum::Json(body): axum::Json<Value>| async move {
                    let bearer = headers["authorization"].to_str().unwrap().to_string();
                    seen.send((bearer, body["model"].clone())).unwrap();
                    if body["model"] == "personal/failed" {
                        return (
                            axum::http::StatusCode::UNAUTHORIZED,
                            "private diagnostics".to_owned(),
                        );
                    }
                    let delta = json!({"choices":[{"delta":{"content":"fixture answer"}}]});
                    (
                        axum::http::StatusCode::OK,
                        format!("data: {delta}\n\ndata: [DONE]\n\n"),
                    )
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        state.test_chat_endpoint = Some(format!("http://{}/", listener.local_addr()?));
        let fixture = tokio::spawn(async move { axum::serve(listener, fixture).await.unwrap() });
        let secret = "sk-or-personal-fixture";
        call(
            &app,
            "POST",
            "models/keys",
            &token,
            json!({"key":secret,"label":"Test"}),
            204,
        )
        .await;
        let info = call(&app, "GET", "models/providers", &token, Value::Null, 200).await;
        let key_id = &info["keys"][0]["id"];
        state.global_models.write().await.allowed_models = vec!["server/only".to_owned()];
        for (model, configured) in [
            ("personal/one", false),
            ("personal/failed", true),
            ("server/only", true),
        ] {
            if configured {
                std::sync::Arc::make_mut(&mut state.config).openrouter_api_key =
                    Some("server-fixture".into());
            }
            let app = crate::routes::api_v1().with_state(state.clone());
            let session = call(&app, "POST", "sessions", &token, json!({"bot_id":id}), 200).await;
            let path = format!("sessions/{}", session["session_id"].as_str().unwrap());
            let (route, expected) = if model == "server/only" {
                (json!({"source":"server","model":model}), "server-fixture")
            } else {
                (
                    json!({"source":"personal","key_id":key_id,"model":model}),
                    secret,
                )
            };
            let body = json!({"route":route,"continuation_token":session["continuation_token"],"message":"Hello"});
            call(&app, "POST", &format!("{path}/routed"), &token, body, 200).await;
            assert_eq!(
                requests.try_recv()?,
                (format!("Bearer {expected}"), json!(model))
            );
            assert!(requests.try_recv().is_err());
            let saved = call(
                &app,
                "GET",
                &format!("{path}/messages"),
                &token,
                Value::Null,
                200,
            )
            .await;
            assert!(!saved.to_string().contains(secret));
            assert!(!saved.to_string().contains("private diagnostics"));
            let reply = saved["messages"][1]["content"].as_str().unwrap();
            if model == "personal/failed" {
                assert!(reply.contains("OpenRouter request failed"));
            } else {
                assert_eq!(reply, "fixture answer");
            }
        }
        let session = call(&app, "POST", "sessions", &token, json!({"bot_id":id}), 200).await;
        sqlx::query("INSERT INTO bot_members(bot_id,member) VALUES (?,?)")
            .bind(id.parse::<uuid::Uuid>()?)
            .bind(other)
            .execute(&state.pool)
            .await?;
        for (route, status) in [
            (json!({"source":"personal","key_id":key_id,"model":"personal/one"}), 403),
            (json!({"source":"desktop","provider":"Claude"}), 503),
        ] {
            call(&app,"POST",&format!("sessions/{}/routed",session["session_id"].as_str().unwrap()),&token,
                json!({"route":route,"continuation_token":session["continuation_token"],"message":"Hello"}),status).await;
        }
        assert!(requests.try_recv().is_err());
        fixture.abort();
        Ok(())
    }
    #[tokio::test]
    #[ignore = "send a synthetic private chat to Kilo Free without credentials"]
    async fn kilo_free_chat_through_boots() -> anyhow::Result<()> {
        use boots_client::providers::ChatRoute;
        let (state, base, user, _, server) = test_server().await?;
        let token = issue_device_token(&state, &user.to_string())?;
        let client = BootsClient::new(base).with_token(token.clone());
        let bot = client
            .create_bot(&CreateBotRequest {
                name: "Test".into(),
                ..Default::default()
            })
            .await?;
        client
            .connect_provider("kilo-free", "Free", "", None, false)
            .await?;
        let key = client.providers().await?.keys.remove(0);
        let models = client.key_models(&key.id).await?;
        assert!(!models.is_empty() && models.iter().all(|id| id.ends_with(":free")));
        let model = std::env::var("BOOTS_TEST_KILO_MODEL")
            .unwrap_or_else(|_| "liquid/lfm-3-1.7b:free".to_owned());
        assert!(
            models.contains(&model),
            "Set BOOTS_TEST_KILO_MODEL to an available free model"
        );
        let chat = client.create_session(&bot.id).await?;
        let route = ChatRoute::Personal {
            key_id: key.id,
            model: model.clone(),
        };
        let app = crate::routes::api_v1().with_state(state);
        crate::routes::multiplayer::call(
            &app,
            "POST",
            &format!("sessions/{}/routed", chat.session_id),
            &token,
            json!({"continuation_token":chat.continuation_token,
                "message":"Reply with the single word BOOTS_OK.", "route":route}),
            200,
        )
        .await;
        let history = client.list_messages(&chat.session_id, 10).await?;
        assert_eq!(history.messages.len(), 2);
        assert!(history.messages[1].content.contains("BOOTS_OK"));
        println!(
            "Verified a saved reply from {model} ({} free models)",
            models.len()
        );
        server.abort();
        Ok(())
    }

    #[tokio::test]
    async fn connected_api_keys_route_private_turns_without_exposing_credentials()
    -> anyhow::Result<()> {
        use crate::routes::multiplayer::call;
        use axum::{http::HeaderMap, routing::post};
        use boots_client::providers::ChatRoute;
        use serde_json::Value;

        let (mut state, base, user, other, server) = test_server().await?;
        let token = issue_device_token(&state, &user.to_string())?;
        let peer = issue_device_token(&state, &other.to_string())?;
        let client = BootsClient::new(base).with_token(token.clone());
        let bot = client
            .create_bot(&CreateBotRequest {
                name: "Private".into(),
                ..Default::default()
            })
            .await?;
        let secret = "private-key-for-fixtures";
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        state.test_chat_endpoint = Some(format!("http://{}/", listener.local_addr()?));
        let (send, mut seen) = tokio::sync::mpsc::unbounded_channel();
        let reply = move |headers: HeaderMap, axum::Json(body): axum::Json<Value>| async move {
            let events = if body["input"].is_array() {
                vec![
                    json!({"type": "response.output_text.delta", "delta": "hi"}),
                    json!({"type": "response.completed"}),
                ]
            } else if body["system"].is_string() {
                vec![
                    json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"hi"}}),
                    json!({"type": "message_stop"}),
                ]
            } else {
                vec![json!({"choices":[{"delta":{"content":"hi"},"finish_reason":"stop"}]})]
            };
            send.send((headers, body)).unwrap();
            events
                .iter()
                .map(|e| format!("data: {e}\n\n"))
                .collect::<String>()
        };
        let fixture = axum::Router::new().route("/", post(reply));
        let fixture = tokio::spawn(async move { axum::serve(listener, fixture).await.unwrap() });
        let app = crate::routes::api_v1().with_state(state.clone());
        for provider in ["kilo", "openai", "anthropic", "sonar"] {
            client
                .connect_provider(provider, provider, secret, None, true)
                .await?;
            let info = client.providers().await?;
            let key = info.keys.iter().find(|k| k.provider == provider).unwrap();
            assert!(!serde_json::to_string(&info)?.contains(secret));
            let models_path = format!("models/keys/{}/models", key.id);
            call(&app, "GET", &models_path, &peer, Value::Null, 404).await;
            if provider == "sonar" {
                assert!(
                    client
                        .key_models(&key.id)
                        .await?
                        .contains(&"sonar".to_string())
                );
            }
            let chat = client.create_session(&bot.id).await?;
            let route = ChatRoute::Personal {
                key_id: key.id.clone(),
                model: "example".into(),
            };
            let turn = json!({
                "continuation_token": chat.continuation_token,
                "message": "Tell me what you can do",
                "route": route,
            });
            let path = format!("sessions/{}/routed", chat.session_id);
            call(&app, "POST", &path, &token, turn, 200).await;
            let (headers, body) = seen.try_recv()?;
            assert_eq!(body["model"], "example");
            assert!(body["stream"] == true);
            assert!(!body.to_string().contains(secret));
            assert_eq!(body.get("tools").is_some(), provider != "sonar");
            if provider == "anthropic" {
                assert_eq!(headers["x-api-key"], secret);
                assert!(headers.get("authorization").is_none());
            } else {
                assert_eq!(headers["authorization"], format!("Bearer {secret}"));
            }
            let history = client.list_messages(&chat.session_id, 10).await?;
            assert_eq!(history.messages[1].content, "hi");
            assert!(seen.try_recv().is_err());
        }
        let host = "https://example.org/private-base/v1";
        client
            .connect_provider("custom", "Example", secret, Some(host), false)
            .await?;
        let info = client.providers().await?;
        assert!(!serde_json::to_string(&info)?.contains(host));
        assert_eq!(info.keys.len(), 5);
        let enc: Vec<String> = sqlx::query_scalar("SELECT secret_enc FROM openrouter_keys")
            .fetch_all(&state.pool)
            .await?;
        assert_eq!(enc.len(), 5);
        assert!(enc.iter().all(|v| !v.contains(host) && !v.contains(secret)));
        assert!(
            client
                .connect_provider("kilo", "Wrong", secret, Some(host), true)
                .await
                .is_err()
        );
        assert_eq!(
            call(&app, "GET", "models/providers", &token, Value::Null, 200).await["keys"],
            json!([])
        );
        assert_eq!(
            call(
                &app,
                "GET",
                "models/providers?multi=true",
                &peer,
                Value::Null,
                200
            )
            .await["keys"],
            json!([])
        );
        fixture.abort();
        server.abort();
        Ok(())
    }
}
