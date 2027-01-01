//! The open chat: sending, streaming, reactions and scrolling.

use super::*;

impl BootsApp {
    pub(super) fn refresh_chat(&mut self) {
        if let (Some(tx), Some(bot_id), Some(session_id)) = (
            &mut self.routines.chat_refresh, self.selected_bot_id.clone(), self.session_id.clone(),
        ) {
            let _ = tx.try_send(boots_client::LiveEvent::Chat { bot_id, session_id, deleted: false });
        }
    }

    pub(super) fn toggle_message_reaction(&mut self, idx: usize, emoji: &'static str, cx: &mut Context<Self>) {
        self.react_menu_idx = None;
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        let Some(line) = self.messages.get_mut(idx) else {
            return;
        };
        let Some(seq) = line.seq else {
            self.show_toast("Message is still saving…", cx);
            cx.notify();
            return;
        };
        let assistant = line.role == Role::Assistant;
        // Optimistic toggle
        if let Some(pos) = line.reactions.iter().position(|r| r == emoji) {
            line.reactions.remove(pos);
        } else {
            line.reactions.push(emoji.to_string());
        }
        cx.notify();

        let Ok(client) = self.client() else {
            return;
        };
        let request = self.session_request_seq;
        let continuation = self.continuation_token.clone();
        let selection = self.desktop_selection().cloned();
        let route = self.router_selection().cloned();
        let saved = client.clone();
        let sid = session_id.clone();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { saved.toggle_reaction(&sid, seq, emoji).await }).await;
            let turn = this.update(cx, |app, cx| {
                if app.session_request_seq != request || app.session_id.as_ref() != Some(&session_id) {
                    return None;
                }
                let resp = match result {
                    Ok(resp) => resp,
                    Err(error) => {
                        app.refresh_chat();
                        app.show_error(format!("Reaction failed: {error}"), cx);
                        return None;
                    }
                };
                let target = app.messages.iter_mut().find(|m| m.seq == Some(resp.seq))?;
                target.reactions = resp.reactions;
                cx.notify();
                if !assistant || !resp.added || app.streaming || app.needs_provider() || app.continuation_token != continuation {
                    return None;
                }
                let token = continuation?;
                let desktop = selection.is_some();
                let (events, worker) = runtime::reply_events(
                    client, session_id, token, String::new(), vec![], selection, route,
                    Some((seq, emoji.to_owned())),
                );
                app.streaming = true;
                app.desktop_turn = desktop.then_some(worker);
                Some(events)
            });
            let Ok(Some(mut events)) = turn else { return };
            // A reaction can be ignored. Never insert an empty assistant bubble
            // or disturb an unsent draft while waiting for the decision.
            use futures::StreamExt;
            while let Some(event) = events.next().await {
                let token = match event {
                    Ok(StreamItem::TurnCompleted { continuation_token }) => Some(continuation_token),
                    Err(_) => None,
                    _ => continue,
                };
                let _ = this.update(cx, |app, cx| {
                    if app.session_request_seq == request && app.streaming {
                        app.finish_reply();
                        if token.is_some() { app.continuation_token = token; }
                        app.refresh_chat();
                        cx.notify();
                    }
                });
                break;
            }
        })
        .detach();
    }

    pub(super) fn chat_bar(&self) -> crate::scrollbar::Bar {
        crate::scrollbar::Bar::new(&self.chat_scroll, theme::TOOLBAR_HEIGHT)
    }

    pub(super) fn on_root_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = &self.chat_drag {
            match (drag, event.pressed_button) {
                (ChatDrag::Thumb(grab), Some(MouseButton::Left)) => {
                    self.chat_bar().drag(event.position.y.as_f32(), *grab);
                }
                (ChatDrag::Pan { start, offset }, Some(MouseButton::Middle)) => {
                    let next = (*offset + event.position.y - *start).clamp(-self.chat_scroll.max_offset().y, px(0.));
                    self.chat_scroll.set_offset(point(px(0.), next));
                }
                _ => self.chat_drag = None,
            }
            cx.notify();
            return;
        }
        let Some(drag) = self.resize_drag else {
            return;
        };
        let dx = event.position.x.as_f32() - drag.start_x;
        match drag.side {
            ResizeSide::Left => {
                self.prefs.sidebar_width =
                    (drag.start_width + dx).clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
            }
            ResizeSide::Right => {
                self.prefs.right_rail_width =
                    (drag.start_width - dx).clamp(MIN_RIGHT_RAIL_WIDTH, MAX_RIGHT_RAIL_WIDTH);
            }
        }
        cx.notify();
    }

    pub(super) fn on_root_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.resize_drag.take().is_some() {
            self.prefs.save();
            cx.notify();
        }
    }

    pub(crate) fn chat_at_bottom(&self) -> bool {
        self.chat_scroll.max_offset().y + self.chat_scroll.offset().y <= px(2.)
    }

    pub(super) fn pending_choices(&self) -> Option<&Choices> {
        self.messages.last()?.choices.as_ref()
    }

    pub(super) fn finish_reply(&mut self) {
        self.streaming = false;
        if let Some(worker) = self.desktop_turn.take() {
            worker.abort();
        }
    }

    pub(crate) fn send_message(&mut self, cx: &mut Context<Self>) {
        if self.streaming || self.overlay != Overlay::None || self.photo.is_some() {
            return;
        }
        let raw_text = self.composer_field.read(cx).text().trim().to_string();
        let raw_text = match self.pending_choices() {
            Some(q) => q.answer(&raw_text),
            None => raw_text,
        };
        if raw_text.is_empty() && self.attachments.is_empty() {
            return;
        }
        let Some(session_id) = self.session_id.clone() else {
            self.show_toast("Still connecting…", cx);
            return;
        };
        let Some(continuation) = self.continuation_token.clone() else {
            self.show_toast("Start a new chat to continue", cx);
            return;
        };
        let Ok(client) = self.client() else {
            self.show_error("Not connected", cx);
            return;
        };
        let request = self.session_request_seq;
        let selection = self.desktop_selection().cloned();
        if let Some(selection) = &selection {
            if selection.provider == crate::providers::Provider::Antigravity
                && self.attachments.iter().any(|a| matches!(a.kind, AttachmentKind::Image { .. }))
            {
                self.show_error("Antigravity supports text only. Remove images or switch provider.", cx);
                return;
            }
        }
        let desktop = selection.is_some();
        let route = self.router_selection().cloned();
        if self.needs_provider() {
            if !self.provider_settings.picker.open {
                self.toggle_picker(cx);
            }
            let hint = if self.selected_bot().is_some_and(|bot| bot.shared) {
                "Choose an available model for this shared chat."
            } else {
                "Choose a model or add a provider in Provider settings."
            };
            self.show_toast(hint, cx);
            return;
        }
        self.remember_provider();
        let mut retry_files = Some(self.attachments.clone());
        let mut payload = String::new();
        if let Some(quote) = self.reply_preview.take() {
            let short = theme::truncate_preview(&quote, 220);
            payload.push_str(&format!("> {short}\n\n"));
        }
        let mut outgoing_images: Vec<MessageImage> = Vec::new();
        let mut local_images: Vec<ChatImage> = Vec::new();
        for file in self.attachments.drain(..) {
            match file.kind {
                AttachmentKind::Text { content } => {
                    payload.push_str(&format!("[File: {}]\n```\n{}\n```\n\n", file.name, content));
                }
                AttachmentKind::Image {
                    mime_type,
                    data_base64,
                    preview,
                } => {
                    outgoing_images.push(MessageImage {
                        name: file.name.clone(),
                        mime_type,
                        data_base64,
                    });
                    local_images.push(ChatImage { preview });
                }
            }
        }
        if !raw_text.is_empty() {
            payload.push_str(&raw_text);
        }
        let text = {
            let t = payload.trim().to_string();
            if t.is_empty() && !outgoing_images.is_empty() {
                PLACEHOLDER_IMAGE_TEXT.to_string()
            } else {
                t
            }
        };

        let next_seq = self
            .messages
            .iter()
            .filter_map(|m| m.seq)
            .max()
            .unwrap_or(0)
            + 1;

        self.composer_field.update(cx, |field, cx| field.clear(cx));
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.react_menu_idx = None;
        self.more_menu_idx = None;
        self.sync_composer_theme(cx);
        self.messages.push(ChatLine {
            author: self.members.iter().find(|m| m.me).map(|m| m.label()),
            routine: None,
            choices: None,
            seq: Some(next_seq),
            role: Role::User,
            text: text.clone(),
            images: local_images,
            reactions: Vec::new(),
            dialogue: None,
            tool_calls: Vec::new(),
            tools_expanded: false,
        });
        self.messages.push(ChatLine::assistant(Some(next_seq + 1)));
        self.turn_motion = Some(crate::motion::Turn::new(cx.background_executor().now()));
        self.streaming = true;
        self.chat_scroll.scroll_to_bottom();
        cx.notify();

        let (events, worker) = runtime::reply_events(
            client,
            session_id,
            continuation,
            text,
            outgoing_images,
            selection,
            route,
            None,
        );
        self.desktop_turn = desktop.then_some(worker);
        cx.spawn(async move |this, cx| {
            use futures::StreamExt;
            let mut batches = events.ready_chunks(64);
            while let Some(batch) = batches.next().await {
                let keep_reading = this.update(cx, |app, cx| {
                    if request != app.session_request_seq || !app.streaming {
                        return false;
                    }
                    let follow = app.chat_at_bottom();
                    for event in batch {
                        match event {
                            Ok(StreamItem::TurnCompleted { continuation_token }) => {
                                app.continuation_token = Some(continuation_token);
                                app.finish_reply();
                                app.refresh_chat();
                                if let Some(id) = app.selected_bot_id.clone() {
                                    if let Some(line) = app.messages.last()
                                        && line.role == Role::Assistant && !line.text.trim().is_empty()
                                        && let Some(bot) = app.bots.iter_mut().find(|bot| bot.id == id)
                                    {
                                        bot.last_reply_preview = Some(theme::truncate_preview(&line.text, 100));
                                    }
                                    app.unread_bots.insert(id.clone());
                                    app.load_sessions_for_bot(&id, false, cx);
                                }
                                break;
                            }
                            Err(error) => {
                                app.finish_reply();
                                if app.composer_field.read(cx).text().is_empty() {
                                    if app.attachments.is_empty() && let Some(files) = retry_files.take() {
                                        app.attachments = files;
                                    }
                                    app.composer_field.update(cx, |f, cx| {
                                        f.set_content(raw_text.clone(), cx)
                                    });
                                }
                                if let Some(sid) = app.session_id.clone() {
                                    app.open_existing_session(&sid, cx);
                                }
                                app.show_error(format!("Reply failed: {error}"), cx);
                                break;
                            }
                            Ok(StreamItem::MessageBreak) => {
                                if let Some(line) = app.messages.last_mut() {
                                    line.text.truncate(line.text.trim_end().len());
                                    let next = line.seq.map(|n| n + 1);
                                    app.messages.push(ChatLine::assistant(next));
                                    app.turn_motion = None;
                                }
                            }
                            Ok(event) => {
                                if let StreamItem::ToolCompleted { tool, ok: true, .. } = &event
                                {
                                    match tool.as_str() {
                                        "manage_routines" => app.refresh_routines(cx),
                                        "computer" => app.refresh_computer(cx),
                                        "save_memory" if app.overlay == Overlay::Memory => {
                                            app.refresh_memory(cx)
                                        }
                                        _ => {}
                                    }
                                }
                                if let Some(line) = app.messages.last_mut() {
                                    let updated = matches!(&event, StreamItem::DialogueUpdated(_) | StreamItem::ToolCompleted { dialogue: Some(_), .. });
                                    line.apply_delta(event);
                                    if updated && let Some(view) = &app.exchange_view
                                        && view.index + 1 == app.messages.len()
                                        && view.scroll.max_offset().y + view.scroll.offset().y <= px(3.)
                                    {
                                        view.scroll.scroll_to_bottom();
                                    }
                                }
                            }
                        }
                    }
                    if follow {
                        app.chat_scroll.scroll_to_bottom();
                    }
                    cx.notify();
                    app.streaming
                });
                if !matches!(keep_reading, Ok(true)) {
                    return;
                }
                // Yield to input and painting even when hundreds of tokens are already buffered.
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
            let _ = this.update(cx, |app, cx| {
                if app.session_request_seq == request && app.streaming {
                    app.finish_reply();
                    app.show_error("Reply interrupted", cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn copy_conversation(&mut self, cx: &mut Context<Self>) {
        if self.messages.is_empty() {
            self.show_toast("Nothing to copy yet", cx);
            return;
        }
        let bot_name = self.selected_bot_name();
        let transcript = self
            .messages
            .iter()
            .map(|m| {
                let who = if m.role == Role::User {
                    m.author.as_deref().unwrap_or(&self.prefs.display_name)
                } else {
                    bot_name.as_ref()
                };
                format!("{who}: {}", m.text)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        cx.write_to_clipboard(ClipboardItem::new_string(transcript));
        self.show_toast("Conversation copied", cx);
    }

    pub(crate) fn draft_routine(
        &mut self,
        edit: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.streaming
            || !self.composer_field.read(cx).content.is_empty()
            || !self.attachments.is_empty()
            || self.reply_preview.is_some()
        {
            self.show_toast("Finish your current message first", cx);
            return;
        }
        let text = if let Some((bot, title)) = edit {
            self.overlay = Overlay::None;
            if self.selected_bot_id.as_ref() != Some(&bot) {
                self.bot_action(bot, BotAction::Open, cx)
            }
            format!("Update my routine “{title}” — ")
        } else {
            "Create a routine — ".into()
        };
        self.prepare_modal();
        self.insert_prompt(text, window, cx);
    }

    pub(super) fn insert_prompt(&mut self, prompt: String, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.composer_field.read(cx).focus_handle(cx);
        self.composer_field
            .update(cx, |f, cx| f.set_content(prompt, cx));
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.bot_profile_open = false;
        window.focus(&focus, cx);
        cx.notify();
    }
}
