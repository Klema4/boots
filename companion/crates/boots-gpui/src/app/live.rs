//! Keeps the app in step with changes made on other devices.

use super::*;

impl BootsApp {
    pub(crate) fn watch_shared(&mut self, cx: &mut Context<Self>) {
        use boots_client::LiveEvent;
        use futures::StreamExt;
        let Ok(client) = self.client() else { return };
        self.sync_phone_providers();
        self.refresh_router(false, cx);
        let (events, connection) = runtime::live_events(client.clone());
        let (tx, missed) = futures::channel::mpsc::channel(1);
        self.routines.chat_refresh = Some(tx);
        let mut events = futures::stream::select(events, missed);
        self.live_task = Some(cx.spawn(async move |this, cx| {
            let _connection = connection;
            while let Some(event) = events.next().await {
                if matches!(event, LiveEvent::Providers | LiveEvent::Sync) {
                    if this
                        .update(cx, |app, cx| {
                            if !matches!(app.overlay, Overlay::Settings(SettingsTab::Models)) {
                                app.refresh_router(false, cx);
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                    if event == LiveEvent::Providers { continue; }
                }
                if event == LiveEvent::Routines {
                    if this.update(cx, |app, cx| app.refresh_routines(cx)).is_err() {
                        break;
                    }
                    continue;
                }
                let Ok((bot, sid, seq, sending, token, page)) = this.update(cx, |app, _| {
                    (
                        app.selected_bot_id.clone(),
                        app.session_id.clone(),
                        app.session_request_seq,
                        app.streaming,
                        app.continuation_token.clone(),
                        app.session_id.clone().map(|id| app.message_page(client.clone(), id, app.message_limit())),
                    )
                }) else {
                    break;
                };
                let sync = event == LiveEvent::Sync;
                let mut refresh_bots = sync || event == LiveEvent::Bots;
                let mut refresh_sessions = sync;
                let mut refresh_messages = sync || event == LiveEvent::Members;
                if let LiveEvent::Chat {
                    bot_id,
                    session_id,
                    deleted,
                } = &event
                {
                    if bot.as_ref() == Some(bot_id) {
                        refresh_sessions = true;
                        refresh_messages = !deleted && sid.as_ref() == Some(session_id);
                        refresh_bots = sid.as_ref() != Some(session_id);
                    } else {
                        refresh_bots = true;
                    }
                }
                let c = client.clone();
                let selected = bot.clone();
                let current = sid.clone();
                // Serialize snapshots so a slower request cannot overwrite a newer event.
                let snapshot = runtime::run(async move {
                    let bots = async {
                        anyhow::Ok(if refresh_bots { Some(c.list_bots().await?) } else { None })
                    };
                    let chats = async {
                        let sessions = if refresh_sessions && let Some(id) = selected {
                            Some(c.list_sessions(Some(&id)).await?)
                        } else {
                            None
                        };
                        let messages = if refresh_messages
                            && !sending
                            && let (Some(id), Some(page)) = (current, page)
                            && sessions
                                .as_ref()
                                .is_none_or(|rows| rows.iter().any(|s| s.id == id))
                        {
                            Some(page.await?)
                        } else {
                            None
                        };
                        anyhow::Ok((sessions, messages))
                    };
                    let (bots, (sessions, messages)) = futures::try_join!(bots, chats)?;
                    Ok((bots, sessions, messages))
                })
                .await;
                let Ok((bots, sessions, messages)) = snapshot else {
                    let _ = this.update(cx, |app, cx| app.start_load_bots(cx));
                    continue;
                };
                if this
                    .update(cx, |app, cx| {
                        if matches!(
                            event,
                            LiveEvent::Members | LiveEvent::Bots | LiveEvent::Sync
                        ) {
                            app.load_members(cx);
                        }
                        if let Some(bots) = bots {
                            let revoked = app
                                .selected_bot_id
                                .as_ref()
                                .is_some_and(|id| !bots.iter().any(|b| &b.id == id));
                            app.bots = bots;
                            app.sync_groups();
                            app.bots_request += 1;
                            if app.overlay == Overlay::Vault && app.vault.as_ref().is_some_and(|v| !app.bots.iter().any(|b| b.id==v.bot && b.owned && !b.shared)) {
                                app.vault = None;
                                app.overlay=Overlay::None;
                            }
                            if app.overlay == Overlay::Memory && !app.bots.iter().any(|b| b.id==app.memory.bot) {
                                app.reset_memory(cx);
                                app.overlay=Overlay::None;
                            }
                            if revoked || (app.selected_bot_id.is_none() && !app.bots.is_empty()) {
                                app.session_request_seq += 1;
                                app.finish_reply();
                                app.session_id = None;
                                app.continuation_token = None;
                                app.messages.clear();
                                app.sessions.clear();
                                app.stop_speaking();
                                app.reset_memory(cx);
                                app.overlay = Overlay::None;
                                app.bot_profile_open = false;
                                app.reply_preview = None;
                                app.attachments.clear();
                                app.composer_field.update(cx, |field, cx| field.clear(cx));
                                app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                                app.refresh_computer(cx);
                                app.sync_edit_fields_from_selected_bot(cx);
                                app.sync_composer_theme(cx);
                                if let Some(id) = app.selected_bot_id.clone() {
                                    app.load_sessions_for_bot(&id, true, cx);
                                }
                                cx.notify();
                                return;
                            }
                        }
                        cx.notify();
                        if app.selected_bot_id != bot
                            || app.session_request_seq != seq
                            || app.session_id != sid
                        {
                            return;
                        }
                        if let Some(sessions) = sessions {
                            let missing = sid
                                .as_ref()
                                .is_some_and(|id| !sessions.iter().any(|s| &s.id == id));
                            app.sessions = sessions;
                            if missing {
                                app.finish_reply();
                                app.session_request_seq += 1;
                                app.session_id = None;
                                app.continuation_token = None;
                                app.messages.clear();
                                if let Some(next) = app.sessions.first().map(|s| s.id.clone()) {
                                    app.open_existing_session(&next, cx);
                                } else if let Some(id) = bot {
                                    app.create_new_session_for_bot(&id, cx);
                                }
                                return;
                            }
                        }
                        if let Some(resp) = messages
                            && !app.streaming
                            && app.continuation_token == token
                        {
                            app.apply_messages(resp);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
}
