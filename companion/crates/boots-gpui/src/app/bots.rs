//! Creating, editing, pinning and removing bots, and details of the selected one.

use super::*;

impl BootsApp {
    pub(crate) fn toggle_pin_bot(&mut self, bot_id: String, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .prefs
            .pinned_bot_ids
            .iter()
            .position(|id| id == &bot_id)
        {
            self.prefs.pinned_bot_ids.remove(pos);
            self.show_toast("Bot unpinned", cx);
        } else {
            self.prefs.pinned_bot_ids.push(bot_id);
            self.show_toast("Bot pinned", cx);
        }
        self.prefs.save();
        cx.notify();
    }

    pub(crate) fn open_create_bot_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.create_name_field.update(cx, |f, cx| f.clear(cx));
        self.create_instructions_field
            .update(cx, |f, cx| f.clear(cx));
        self.create_shape = BlobShape::named("drop");
        self.create_color_hex = DEFAULT_BOT_COLOR;
        self.overlay = Overlay::CreateBot;
        window.focus(&self.create_name_field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    pub(crate) fn submit_create_bot(&mut self, cx: &mut Context<Self>) {
        if self.creating_bot {
            return;
        }
        let name = self.create_name_field.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.show_error("Enter a name for your bot", cx);
            return;
        }
        let instructions_raw = self
            .create_instructions_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        let req = CreateBotRequest {
            name,
            instructions: (!instructions_raw.is_empty()).then_some(instructions_raw),
            accent_color: Some(self.create_color_hex.to_string()),
            avatar_shape: Some(self.create_shape.as_slug().to_string()),
            ..Default::default()
        };
        let Ok(client) = self.client() else {
            return;
        };
        self.creating_bot = true;
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::run(async move { client.create_bot(&req).await }).await {
                Ok(bot) => {
                    let _ = this.update(cx, |app, cx| {
                        let new_id = bot.id.clone();
                        let new_name = bot.name.clone();
                        if !app.bots.iter().any(|b| b.id == new_id) { app.bots.push(bot); }
                        app.sync_groups();
                        app.creating_bot = false;
                        if app.overlay == Overlay::CreateBot && !app.streaming {
                            app.overlay = Overlay::None;
                            app.bot_action(new_id, BotAction::Open, cx);
                        } else {
                            app.unread_bots.insert(new_id);
                        }
                        app.show_toast(format!("Created {new_name}"), cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.creating_bot = false;
                        app.show_error(format!("Create bot failed: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn sync_edit_fields_from_selected_bot(&mut self, cx: &mut Context<Self>) {
        let Some(bot) = self.selected_bot().cloned() else {
            return;
        };
        let idx = self.selected_bot_index();
        self.edit_name_field
            .update(cx, |f, cx| f.set_content(bot.name.clone(), cx));
        self.edit_instructions_field
            .update(cx, |f, cx| f.set_content(bot.instructions.clone(), cx));
        self.edit_chat_model_field.update(cx, |f, cx| {
            f.set_content(bot.chat_model.clone().unwrap_or_default(), cx)
        });
        self.edit_sub_model_field.update(cx, |f, cx| {
            f.set_content(bot.sub_agent_model.clone().unwrap_or_default(), cx)
        });
        self.edit_shape = BlobShape::from_bot(bot.avatar_shape.as_deref(), &bot.id, idx);
        self.edit_color_hex = theme::bot_accent_hex_for_index(idx, bot.accent_color.as_deref());
    }

    pub(crate) fn set_active_bot_shape(&mut self, shape: BlobShape, cx: &mut Context<Self>) {
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let Some(bot_idx) = self.bots.iter().position(|b| b.id == bot_id) else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        let prev_shape = self.bots[bot_idx].avatar_shape.clone();
        let slug = shape.as_slug().to_string();
        self.edit_shape = shape;
        self.bots[bot_idx].avatar_shape = Some(slug.clone());
        self.shape_patch_seq = self.shape_patch_seq.wrapping_add(1);
        let seq = self.shape_patch_seq;
        cx.notify();

        let req = UpdateBotRequest {
            avatar_shape: Some(slug),
            ..Default::default()
        };
        cx.spawn(
            async move |this, cx| match runtime::save({
                let bot_id = bot_id.clone();
                async move { client.update_bot(&bot_id, &req).await }
            }).await {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.shape_patch_seq != seq {
                            return;
                        }
                        if updated.avatar_shape.is_none() {
                            if let Some(slot) = app.bots.iter_mut().find(|b| b.id == bot_id) {
                                slot.avatar_shape = prev_shape.clone();
                            }
                            if app.selected_bot_id.as_deref() == Some(bot_id.as_str()) {
                                let idx = app.selected_bot_index();
                                app.edit_shape =
                                    BlobShape::from_bot(prev_shape.as_deref(), &bot_id, idx);
                            }
                            app.show_toast("Restart boots-server to save avatar shape", cx);
                            cx.notify();
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                            slot.avatar_shape = updated.avatar_shape.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(updated.id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_shape = BlobShape::from_bot(
                                updated.avatar_shape.as_deref(),
                                &updated.id,
                                idx,
                            );
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.shape_patch_seq != seq {
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == bot_id) {
                            slot.avatar_shape = prev_shape.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(bot_id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_shape =
                                BlobShape::from_bot(prev_shape.as_deref(), &bot_id, idx);
                        }
                        app.show_error(format!("Failed to save avatar shape: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn set_active_bot_color(&mut self, hex: &'static str, cx: &mut Context<Self>) {
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let Some(bot_idx) = self.bots.iter().position(|b| b.id == bot_id) else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        let prev_color = self.bots[bot_idx].accent_color.clone();
        self.edit_color_hex = hex.to_string();
        self.bots[bot_idx].accent_color = Some(hex.to_string());
        self.color_patch_seq = self.color_patch_seq.wrapping_add(1);
        let seq = self.color_patch_seq;
        self.sync_composer_theme(cx);
        cx.notify();

        let req = UpdateBotRequest {
            accent_color: Some(hex.to_string()),
            ..Default::default()
        };
        cx.spawn(
            async move |this, cx| match runtime::save({
                let bot_id = bot_id.clone();
                async move { client.update_bot(&bot_id, &req).await }
            }).await {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.color_patch_seq != seq {
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                            slot.accent_color = updated.accent_color.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(updated.id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_color_hex = theme::bot_accent_hex_for_index(
                                idx,
                                updated.accent_color.as_deref(),
                            );
                            app.sync_composer_theme(cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.color_patch_seq != seq {
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == bot_id) {
                            slot.accent_color = prev_color.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(bot_id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_color_hex =
                                theme::bot_accent_hex_for_index(idx, prev_color.as_deref());
                            app.sync_composer_theme(cx);
                        }
                        app.show_error(format!("Failed to save color: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn save_active_bot(&mut self, cx: &mut Context<Self>) {
        if self.saving_bot {
            return;
        }
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let name = self.edit_name_field.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.show_error("Bot name cannot be empty", cx);
            return;
        }
        let instructions = self
            .edit_instructions_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        let req = UpdateBotRequest {
            name: Some(name),
            instructions: (!instructions.is_empty()).then_some(instructions),
            chat_model: Some(
                self.edit_chat_model_field
                    .read(cx)
                    .text()
                    .trim()
                    .to_string(),
            ),
            sub_agent_model: Some(self.edit_sub_model_field.read(cx).text().trim().to_string()),
            accent_color: Some(self.edit_color_hex.clone()),
            avatar_shape: Some(self.edit_shape.as_slug().to_string()),
        };
        let Ok(client) = self.client() else {
            return;
        };
        self.saving_bot = true;
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::save({
                let bot_id = bot_id.clone();
                async move { client.update_bot(&bot_id, &req).await }
            }).await {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        let shape_missing = updated.avatar_shape.is_none();
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                            *slot = updated;
                        }
                        app.saving_bot = false;
                        app.sync_edit_fields_from_selected_bot(cx);
                        app.sync_composer_theme(cx);
                        if shape_missing {
                            app.show_toast(
                                "Bot updated (restart boots-server to save avatar shape)",
                                cx,
                            );
                        } else {
                            app.show_toast("Bot updated", cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.saving_bot = false;
                        app.show_error(format!("Update failed: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn confirm_remove_bot(
        &mut self,
        bot_id: String,
        permanent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bot_menu = None;
        cx.notify();
        if self.streaming || self.saving_bot {
            self.show_toast("Wait for the current reply or save to finish", cx);
            return;
        }
        let Some(bot) = self.bots.iter().find(|b| b.id == bot_id && b.owned) else {
            return;
        };
        let focus = cx.focus_handle();
        self.removal = Some(BotRemoval {
            id: bot_id,
            name: bot.name.clone(),
            permanent,
            previous_focus: window.focused(cx),
            focus: focus.clone(),
        });
        window.focus(&focus, cx);
    }

    pub(crate) fn dismiss_removal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.removal.take().and_then(|r| r.previous_focus) {
            window.focus(&previous, cx);
        }
        cx.notify();
    }

    pub(crate) fn remove_confirmed_bot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = &self.removal else { return };
        let bot_id = request.id.clone();
        let permanent = request.permanent;
        let valid = self.bots.iter().any(|b| b.id == bot_id && b.owned && b.name == request.name);
        self.dismiss_removal(window, cx);
        if !valid || self.streaming || self.saving_bot {
            self.show_error("Bot state changed. Please try again.", cx);
            return;
        }
        let Ok(client) = self.client() else {
            self.show_error("Could not connect to the server", cx);
            return;
        };
        let verb = if permanent { "Delete" } else { "Archive" };
        cx.spawn(async move |this, cx| {
            let id = bot_id.clone();
            let result = runtime::save(async move {
                if permanent {
                    client.delete_bot(&id).await
                } else {
                    client.archive_bot(&id).await
                }
            })
            .await;
            match result {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.bots.retain(|b| b.id != bot_id);
                        app.prefs.pinned_bot_ids.retain(|id| id != &bot_id);
                        if app.prefs.last_provider_bot.as_ref() == Some(&bot_id) {
                            app.prefs.last_provider_bot = None;
                        }
                        app.prefs.server_defaults.remove(&bot_id);
                        app.prefs.providers.remove(&bot_id);
                        app.prefs.routes.remove(&bot_id);
                        app.sync_phone_providers();
                        app.groups_mut().remove(&bot_id);
                        app.prefs.save();
                        app.last_session_by_bot.remove(&bot_id);
                        app.show_toast(if permanent { "Bot deleted" } else { "Bot archived" }, cx);
                        if app.selected_bot_id.as_ref() != Some(&bot_id) {
                            cx.notify();
                            return;
                        }
                        app.bot_profile_open = false;
                        app.overlay = Overlay::None;
                        app.attachments.clear();
                        app.reply_preview = None;
                        app.stop_speaking();
                        app.session_request_seq = app.session_request_seq.wrapping_add(1);
                        app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                        app.refresh_computer(cx);
                        app.messages.clear();
                        app.sessions.clear();
                        app.finish_reply();
                        app.session_id = None;
                        app.continuation_token = None;
                        if let Some(next_id) = app.selected_bot_id.clone() {
                            app.sync_edit_fields_from_selected_bot(cx);
                            app.sync_composer_theme(cx);
                            app.load_sessions_for_bot(&next_id, true, cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("{verb} failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn selected_bot_index(&self) -> usize {
        self.selected_bot_id
            .as_ref()
            .and_then(|id| self.bots.iter().position(|b| &b.id == id))
            .unwrap_or(0)
    }

    pub(crate) fn selected_bot(&self) -> Option<&Bot> {
        self.selected_bot_id
            .as_ref()
            .and_then(|id| self.bots.iter().find(|b| &b.id == id))
    }

    pub(crate) fn selected_bot_name(&self) -> SharedString {
        self.selected_bot()
            .map(|b| b.label().into())
            .unwrap_or_else(|| "Boots".into())
    }

    pub(crate) fn selected_bot_instructions(&self) -> String {
        self.selected_bot()
            .map(|b| b.instructions.clone())
            .unwrap_or_default()
    }

    pub(crate) fn selected_bot_raw_accent(&self) -> gpui::Hsla {
        let idx = self.selected_bot_index();
        let hex = self.selected_bot().and_then(|b| b.accent_color.as_deref());
        theme::bot_accent_for_index(idx, hex)
    }

    pub(crate) fn effective_accent(&self) -> gpui::Hsla {
        theme::accent_from_mode(self.selected_bot_raw_accent(), self.prefs.accent_mode)
    }

    pub(crate) fn selected_bot_shape(&self) -> BlobShape {
        let idx = self.selected_bot_index();
        let (id, shape_opt) = self
            .selected_bot()
            .map(|b| (b.id.as_str(), b.avatar_shape.as_deref()))
            .unwrap_or(("", None));
        BlobShape::from_bot(shape_opt, id, idx)
    }

    pub(crate) fn effective_chat_model(&self) -> String {
        if let Some(selection) = self.desktop_selection() {
            let label = selection.provider.label();
            return if selection.model.is_empty() {
                label.to_owned()
            } else {
                format!("{label} · {}", selection.model)
            };
        }
        if self.needs_provider() {
            return "Choose a provider".into();
        }
        match self.router_selection() {
            Some(boots_client::providers::ChatRoute::Server { model }) => model.clone(),
            Some(boots_client::providers::ChatRoute::Personal { key_id, model }) => {
                if let Some(info) = &self.provider_settings.router.info
                    && let Some(key) = info.keys.iter().find(|k| &k.id == key_id)
                {
                    format!(
                        "{} · {} · {model}",
                        info.provider_name(&key.provider),
                        key.label
                    )
                } else {
                    format!("Personal · {model}")
                }
            }
            _ => self.server_chat_model(),
        }
    }

    pub(crate) fn server_chat_model(&self) -> String {
        if let Some(m) = self.selected_bot().and_then(|b| b.chat_model.clone())
            && self.provider_settings.router.allowed(&m)
        {
            return m;
        }
        if let Some(m) = self
            .settings_view
            .as_ref()
            .and_then(|v| v.effective_global.get("chat"))
        {
            return m.clone();
        }
        "Server default".into()
    }

    pub(crate) fn sync_composer_theme(&mut self, cx: &mut Context<Self>) {
        let name = self.selected_bot_name();
        let accent = self.effective_accent();
        let hint = if self.reply_preview.is_some() {
            "Reply…".to_string()
        } else if self.prefs.send_with_cmd_enter {
            format!("Message {name} ({} to send)", line_input::SEND_KEYS)
        } else {
            format!("Message {name}")
        };
        self.composer_field.update(cx, |field, cx| {
            field.set_placeholder(hint, cx);
            field.set_caret_color(accent, cx);
        });
    }

    pub(super) fn bot_preview(&self, bot: &Bot) -> String {
        if self.streaming && self.selected_bot_id.as_ref() == Some(&bot.id)
            && let Some(line) = self.messages.last()
            && line.role == Role::Assistant && !line.text.trim().is_empty()
        {
            return theme::truncate_preview(&line.text, 100);
        }
        theme::truncate_preview(bot.last_reply_preview.as_deref().unwrap_or_default(), 100)
    }

    pub(super) fn pinned_bots_list(&self) -> Vec<(usize, &Bot)> {
        self.prefs.pinned_bot_ids.iter()
            .filter_map(|pid| self.bots.iter().enumerate().find(|(_, b)| &b.id == pid))
            .take(3)
            .collect()
    }
}
