//! Loads bots, chats and messages from the server and signs out.

use super::*;

/// Messages from the server. Pictures that are already on the screen are left out.
pub(super) struct MessagePage {
    messages: boots_client::SessionMessagesResponse,
    images: std::collections::HashMap<i64, Vec<ChatImage>>,
}

impl BootsApp {
    pub(crate) fn start_load_bots(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        self.bots_request += 1;
        let request = self.bots_request;
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        cx.spawn(async move |this, cx| {
            match runtime::run(async move { client.list_bots().await }).await {
                Ok(bots) => {
                    let _ = this.update(cx, |app, cx| {
                        if request != app.bots_request
                            || app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref()
                        {
                            return;
                        }
                        app.bots = bots;
                        app.sync_groups();
                        app.load_members(cx);
                        app.load_chat_count(cx);
                        let valid = app
                            .selected_bot_id
                            .as_deref()
                            .is_some_and(|id| app.bots.iter().any(|b| b.id == id));
                        if !valid {
                            if matches!(app.overlay, Overlay::Bot(_)) {
                                app.overlay = Overlay::None;
                            }
                            app.session_id = None;
                            app.continuation_token = None;
                            app.messages.clear();
                            app.sessions.clear();
                            app.reset_memory(cx);
                            app.reply_preview = None;
                            app.attachments.clear();
                            app.composer_field.update(cx, |f, cx| f.clear(cx));
                            app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                        }
                        app.refresh_computer(cx);
                        app.status_line = "Ready.".into();
                        // Reloading permissions must not discard a draft on the settings tab.
                        if !matches!(app.overlay, Overlay::Bot(_)) {
                            app.sync_edit_fields_from_selected_bot(cx);
                        }
                        app.sync_composer_theme(cx);
                        if let Some(id) = app.selected_bot_id.clone() {
                            app.load_sessions_for_bot(&id, app.session_id.is_none(), cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Failed to load bots: {e}").into();
                        app.show_error(format!("Failed to load bots: {e}"), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn load_chat_count(&self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else { return };
        cx.spawn(async move |this, cx| {
            if let Ok(all) = runtime::run(async move { client.list_sessions(None).await }).await {
                let _ = this.update(cx, |app, cx| {
                    app.all_sessions_count = all.len();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The server lists only the newest 50 chats of all bots.
    pub(crate) fn chat_count(&self) -> String {
        match self.all_sessions_count {
            count @ 0..50 => count.to_string(),
            _ => "50+".into(),
        }
    }

    pub(super) fn load_sessions_for_bot(
        &mut self,
        bot_id: &str,
        auto_open_latest: bool,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = bot_id.to_string();
        let req_seq = self.session_request_seq;
        cx.spawn(async move |this, cx| {
            let id = bot_id.clone();
            match runtime::run(async move { client.list_sessions(Some(&id)).await }).await {
                Ok(sessions) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.selected_bot_id.as_deref() != Some(bot_id.as_str()) {
                            return;
                        }
                        if auto_open_latest && app.session_request_seq != req_seq {
                            return;
                        }
                        let remembered_id = app
                            .last_session_by_bot
                            .get(&bot_id)
                            .filter(|rid| sessions.iter().any(|s| &s.id == *rid))
                            .cloned();
                        let latest_non_empty = sessions
                            .iter()
                            .find(|s| s.message_count > 0)
                            .map(|s| s.id.clone());
                        let fallback_id = sessions.first().map(|s| s.id.clone());
                        let target_id = remembered_id.or(latest_non_empty).or(fallback_id);
                        app.sessions = sessions;
                        if auto_open_latest {
                            if let Some(sid) = target_id {
                                app.open_existing_session(&sid, cx);
                            } else {
                                app.create_new_session_for_bot(&bot_id, cx);
                            }
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.selected_bot_id.as_deref() != Some(bot_id.as_str()) {
                            return;
                        }
                        if auto_open_latest && app.session_request_seq != req_seq {
                            return;
                        }
                        app.status_line = format!("Failed to load chats: {e}").into();
                        app.show_error(format!("Failed to load chats: {e}"), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(super) fn apply_messages(&mut self, page: MessagePage) {
        let MessagePage { messages: resp, mut images } = page;
        let same_chat = self.session_id.as_ref() == Some(&resp.session_id);
        self.turn_motion = None;
        self.has_older = resp.has_more;
        let mut previous: std::collections::HashMap<_, _> = std::mem::take(&mut self.messages)
            .into_iter()
            .filter_map(|line| Some((line.seq?, line)))
            .collect();
        self.session_id = Some(resp.session_id);
        self.continuation_token = Some(resp.continuation_token);
        self.messages = resp
            .messages
            .into_iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .map(|m| {
                let role = if m.role == "user" { Role::User } else { Role::Assistant };
                // Preserve local choices, expanded tool details and decoded images on live updates.
                if same_chat && let Some(mut line) = previous.remove(&m.seq)
                    && line.role == role && line.text == m.content {
                    line.author = m.author;
                    line.routine = m.routine;
                    line.reactions = m.reactions;
                    if let Some(images) = images.remove(&m.seq) {
                        line.images = images;
                    }
                    return line;
                }
                ChatLine {
                    author: m.author,
                    routine: m.routine,
                    choices: m.question.map(Choices::new),
                    seq: Some(m.seq),
                    role,
                    text: m.content,
                    images: images.remove(&m.seq).unwrap_or_default(),
                    reactions: m.reactions,
                    dialogue: m.bot_exchange.as_ref().and_then(|e| e.transcript(m.created_at)),
                    tool_calls: m.tool_results.into_iter().map(|result| ToolActivity {
                        connector: result.connector,
                        tool: result.tool,
                        summary: result.summary,
                        done: true,
                        ok: result.ok,
                    }).chain(m.bot_exchange.into_iter().map(|exchange| ToolActivity {
                        connector: exchange.route,
                        tool: "message_bot".into(),
                        summary: exchange.summary,
                        done: true,
                        ok: exchange.ok,
                    })).collect(),
                    tools_expanded: false,
                }
            })
            .collect();
        // Refresh the preview when a new remote answer arrives.
        if let Some(bot) = self.bots.iter_mut().find(|b| Some(&b.id) == self.selected_bot_id.as_ref())
            && (same_chat || bot.last_reply_preview.is_none())
            && let Some(line) = self.messages.iter().rev().find(|line| {
                line.role == Role::Assistant && !line.text.trim().is_empty()
            })
        {
            bot.last_reply_preview = Some(theme::truncate_preview(&line.text, 100));
        }
    }

    /// Messages of a chat with their pictures decoded, all away from the UI thread.
    pub(super) fn message_page(
        &self,
        client: BootsClient,
        session: String,
        limit: usize,
    ) -> impl Future<Output = anyhow::Result<MessagePage>> + Send + use<> {
        let shown: std::collections::HashSet<i64> = self
            .messages
            .iter()
            .filter(|line| !line.images.is_empty() && self.session_id.as_ref() == Some(&session))
            .filter_map(|line| line.seq)
            .collect();
        async move {
            let mut messages = client.list_messages(&session, limit).await?;
            let images = messages
                .messages
                .iter_mut()
                .filter(|message| !message.images.is_empty() && !shown.contains(&message.seq))
                .map(|message| (message.seq, chat_images_from_records(std::mem::take(&mut message.images))))
                .collect();
            Ok(MessagePage { messages, images })
        }
    }

    pub(super) fn message_limit(&self) -> usize {
        // A live update must not hide messages the user has already loaded.
        self.messages.len().max(MESSAGE_PAGE)
    }

    pub(super) fn load_older_messages(&mut self, cx: &mut Context<Self>) {
        let (Ok(client), Some(session)) = (self.client(), self.session_id.clone()) else {
            return;
        };
        if self.streaming {
            return;
        }
        let limit = self.messages.len() + MESSAGE_PAGE;
        let request = self.session_request_seq;
        let first = self.messages.first().and_then(|line| line.seq);
        let page = self.message_page(client, session, limit);
        cx.spawn(async move |this, cx| {
            let page = runtime::run(page).await;
            let _ = this.update(cx, |app, cx| {
                if app.streaming || app.session_request_seq != request {
                    return;
                }
                match page {
                    Ok(page) => {
                        app.apply_messages(page);
                        app.react_menu_idx = None;
                        app.more_menu_idx = None;
                        // Keep the message the user was reading in place.
                        if let Some(row) = app.messages.iter().position(|line| line.seq == first) {
                            app.scroll_to_message(row, cx);
                        }
                    }
                    Err(e) => app.show_error(format!("Failed to load messages: {e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn stop_server_reply(&mut self, cx: &mut Context<Self>) {
        let (Ok(client), Some(session)) = (self.client(), self.session_id.clone()) else {
            return;
        };
        // The stream then ends normally with the text written so far.
        cx.spawn(async move |this, cx| {
            if let Err(e) = runtime::run(async move { client.stop_reply(&session).await }).await {
                let _ = this.update(cx, |app, cx| {
                    if app.streaming {
                        app.show_error(format!("Could not stop the reply: {e}"), cx);
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn open_existing_session(&mut self, session_id: &str, cx: &mut Context<Self>) {
        if self.streaming {
            self.show_toast("Wait for current reply to finish", cx);
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.session_request_seq = self.session_request_seq.wrapping_add(1);
        let req_seq = self.session_request_seq;
        let expected_bot_id = self.selected_bot_id.clone();
        let page = self.message_page(client, session_id.to_string(), MESSAGE_PAGE);
        cx.spawn(async move |this, cx| {
            match runtime::run(page).await {
                Ok(resp) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id != expected_bot_id
                        {
                            return;
                        }
                        if let Some(bid) = expected_bot_id {
                            app.last_session_by_bot.insert(bid, resp.messages.session_id.clone());
                        }
                        app.apply_messages(resp);
                        app.react_menu_idx = None;
                        app.more_menu_idx = None;
                        app.reply_preview = None;
                        app.status_line = "Ready.".into();
                        app.follow_chat();
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id != expected_bot_id
                        {
                            return;
                        }
                        app.show_error(format!("Failed to load messages: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn create_new_session_for_bot(&mut self, bot_id: &str, cx: &mut Context<Self>) {
        if self.streaming {
            self.show_toast("Wait for current reply to finish", cx);
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.session_request_seq = self.session_request_seq.wrapping_add(1);
        let req_seq = self.session_request_seq;
        let bot_id = bot_id.to_string();
        // Show the empty chat at once. Messages can be sent when the server knows it.
        let previous = self.session_id.take();
        self.continuation_token = None;
        self.messages.clear();
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::save({
                let bot_id = bot_id.clone();
                async move { client.create_session(&bot_id).await }
            }).await {
                Ok(session) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id.as_deref() != Some(bot_id.as_str())
                        {
                            return;
                        }
                        app.last_session_by_bot
                            .insert(bot_id.clone(), session.session_id.clone());
                        app.session_id = Some(session.session_id.clone());
                        app.continuation_token = Some(session.continuation_token.clone());
                        app.messages.clear();
                        app.status_line = "Ready.".into();
                        app.load_sessions_for_bot(&bot_id, false, cx);
                        app.all_sessions_count = app.all_sessions_count.saturating_add(1);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id.as_deref() != Some(bot_id.as_str())
                        {
                            return;
                        }
                        if let Some(previous) = previous {
                            app.open_existing_session(&previous, cx);
                        }
                        app.status_line = format!("Session error: {e}").into();
                        app.show_error(format!("Session error: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn delete_session_by_id(&mut self, session_id: String, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = self.selected_bot_id.clone();
        self.sessions.retain(|s| s.id != session_id);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (api, id) = (client.clone(), session_id.clone());
            match runtime::save(async move { api.delete_session(&id).await }).await {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        let was_active = app.session_id.as_ref() == Some(&session_id);
                        app.sessions.retain(|s| s.id != session_id);
                        app.last_session_by_bot.retain(|_, v| v != &session_id);
                        app.all_sessions_count = app.all_sessions_count.saturating_sub(1);
                        if was_active {
                            app.session_request_seq = app.session_request_seq.wrapping_add(1);
                            app.finish_reply();
                            app.session_id = None;
                            app.continuation_token = None;
                            app.messages.clear();
                            if let Some(next_id) = app
                                .sessions
                                .iter()
                                .find(|s| s.message_count > 0)
                                .or_else(|| app.sessions.first())
                                .map(|s| s.id.clone())
                            {
                                app.open_existing_session(&next_id, cx);
                            } else if let Some(bot_id) = app.selected_bot_id.clone() {
                                app.create_new_session_for_bot(&bot_id, cx);
                            }
                        }
                        app.show_toast("Chat deleted", cx);
                        cx.notify();
                    });
                    if let Some(id) = bot_id
                        && let Ok(updated) = runtime::run(async move { client.get_bot(&id).await }).await
                    {
                        let _ = this.update(cx, |app, cx| {
                            if let Some(bot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                                bot.last_reply_preview = updated.last_reply_preview;
                                cx.notify();
                            }
                        });
                    }
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("Delete failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn sign_out(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = boots_pairing::clear_paired() {
            self.show_error(format!("Failed to clear credentials: {e}"), cx);
            return;
        }
        self.auth_ui.reset();
        self.stop_speaking();
        self.finish_reply();
        self.live_task = None;
        self.removal = None;
        self.prefs.last_provider_bot = None;
        self.prefs.server_defaults.clear();
        self.prefs.providers.clear();
        self.prefs.routes.clear();
        self.prefs.phone_providers.clear();
        self.provider_settings = crate::providers_ui::ProviderSettings::new(cx);
        self.prefs.save();
        self.close_desktop(cx);
        self.photo = None;
        self.creds = None;
        self.phone = None;
        self.routines.reset();
        self.instructions_seq += 1;
        self.instructions_state = InstructionsState::Idle;
        self.instructions_field.update(cx, |field, cx| field.clear(cx));
        self.bots.clear();
        self.members.clear();
        self.updates.dismissed_server = None;
        self.runner_ui = Default::default();
        self.computer = Default::default();
        self.sharing = crate::members_ui::SharingUi::new(cx);
        self.avatar = "👤".into();
        self.sessions.clear();
        self.messages.clear();
        self.selected_bot_id = None;
        self.session_id = None;
        self.continuation_token = None;
        self.last_session_by_bot.clear();
        self.session_request_seq = self.session_request_seq.wrapping_add(1);
        self.settings_view = None;
        self.reset_memory(cx);
        self.vault = None;
        self.unread_bots.clear();
        self.connectors.clear();
        self.connector_catalog.clear();
        self.google_oauth_status = None;
        self.connector_override_google_oauth = false;
        self.connector_fetch = None;
        self.connector_error = None;
        self.close_connector_form(cx);
        self.overlay = Overlay::None;
        self.bot_profile_open = false;
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.reply_preview = None;
        self.attachments.clear();
        self.react_menu_idx = None;
        self.more_menu_idx = None;
        self.presence = Presence::default();
        self.screen = Screen::Pairing;
        self.status_line = "Signed out. Enter your server URL and a pairing code.".into();
        cx.notify();
    }
}
