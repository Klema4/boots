//! Settings, model choices, instructions and saved prompts.

use super::*;

impl BootsApp {
    pub(crate) fn prepare_modal(&mut self) {
        self.bot_menu = None;
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.react_menu_idx = None;
        self.more_menu_idx = None;
        self.hovered_pinned_bot_id = None;
        self.resize_drag = None;
    }

    pub(crate) fn open_settings(
        &mut self,
        tab: SettingsTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prepare_modal();
        self.display_name_field.update(cx, |f, cx| {
            f.set_content(self.prefs.display_name.clone(), cx)
        });
        self.overlay = Overlay::Settings(tab);
        self.sharing.confirm_registration = false;
        if tab == SettingsTab::Account {
            self.load_members(cx);
        }
        if tab == SettingsTab::Computers {
            self.open_computers(cx);
        }
        if tab == SettingsTab::Models {
            self.refresh_providers(cx);
        }
        if self.instructions_state != InstructionsState::Saving {
            self.instructions_state = InstructionsState::Idle;
            if tab == SettingsTab::Account {
                self.load_instructions(cx);
            }
        }
        window.focus(&self.settings_focus, cx);
        self.fetch_model_settings(cx);
        cx.notify();
    }

    pub(crate) fn open_bot_profile(&mut self, cx: &mut Context<Self>) {
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.sync_edit_fields_from_selected_bot(cx);
        self.bot_profile_open = true;
        self.bot_profile_tab = BotProfileTab::Overview;
        self.fetch_connectors(cx);
        if let Some(id) = self.selected_bot_id.clone() {
            self.load_sessions_for_bot(&id, false, cx);
        }
        cx.notify();
    }

    pub(crate) fn fetch_model_settings(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(
            async move |this, cx| match runtime::run(async move { client.get_model_settings().await }).await {
                Ok(view) => {
                    let chat = view.global.chat_model.clone().unwrap_or_default();
                    let sub = view.global.sub_agent_model.clone().unwrap_or_default();
                    let _ = this.update(cx, |app, cx| {
                        app.settings_chat_field
                            .update(cx, |field, cx| field.set_content(chat, cx));
                        app.settings_sub_field
                            .update(cx, |field, cx| field.set_content(sub, cx));
                        app.settings_view = Some(view);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Settings load failed: {e}").into();
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn save_model_settings(&mut self, cx: &mut Context<Self>) {
        let Some(mut view) = self.settings_view.clone() else {
            return;
        };
        let chat = self.settings_chat_field.read(cx).text().trim().to_string();
        let sub = self.settings_sub_field.read(cx).text().trim().to_string();
        view.global.chat_model = (!chat.is_empty()).then_some(chat);
        view.global.sub_agent_model = (!sub.is_empty()).then_some(sub);
        let patch = view.global;
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            match runtime::save(async move { client.patch_model_settings(patch).await }).await {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        app.settings_view = Some(updated);
                        app.show_toast("Model settings saved", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("Save failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_one_model_for_all(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.settings_view.as_mut() {
            view.global.use_one_model_for_all = !view.global.use_one_model_for_all;
            cx.notify();
        }
    }

    pub(crate) fn check_server_health(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        self.health_status = Some("Checking…".into());
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::run(async move { client.health().await }).await {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.health_status = Some("Online".into());
                        app.show_toast("Connected", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.health_status = Some(format!("Offline: {e}").into());
                        app.show_error(format!("Couldn't reach server: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn load_instructions(&mut self, cx: &mut Context<Self>) {
        if !matches!(
            self.instructions_state,
            InstructionsState::Idle | InstructionsState::Failed
        ) {
            return;
        }
        let Ok(client) = self.client() else { return };
        self.instructions_state = InstructionsState::Loading;
        self.instructions_seq += 1;
        let seq = self.instructions_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { client.get_custom_instructions().await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.instructions_seq != seq
                    || app.instructions_state != InstructionsState::Loading
                {
                    return;
                }
                match result {
                    Ok(text) => {
                        app.instructions_field
                            .update(cx, |field, cx| field.set_content(text, cx));
                        app.instructions_state = InstructionsState::Ready;
                    }
                    Err(_) => app.instructions_state = InstructionsState::Failed,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_instructions(&mut self, cx: &mut Context<Self>) {
        if self.instructions_state != InstructionsState::Ready {
            return;
        }
        let Ok(client) = self.client() else { return };
        let text = self.instructions_field.read(cx).text();
        let cleared = text.trim().is_empty();
        let seq = self.instructions_seq;
        self.instructions_state = InstructionsState::Saving;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result =
                runtime::run(async move { client.save_custom_instructions(&text).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.instructions_seq != seq {
                    return;
                }
                app.instructions_state = InstructionsState::Ready;
                match result {
                    Ok(()) if cleared => app.show_toast("Custom instructions cleared", cx),
                    Ok(()) => app.show_toast("Custom instructions saved", cx),
                    Err(_) => app.show_error("Couldn’t save custom instructions. Try again.", cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_display_name(&mut self, cx: &mut Context<Self>) {
        let name = self.display_name_field.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.show_error("Display name cannot be empty", cx);
            return;
        }
        self.update_members(
            None,
            serde_json::json!({"name":name,"avatar":self.avatar}),
            cx,
        );
    }

    pub(super) fn save_new_prompt(&mut self, cx: &mut Context<Self>) {
        let title = self.prompt_title_field.read(cx).text().trim().to_string();
        let body = self.prompt_body_field.read(cx).text().trim().to_string();
        if title.is_empty() || body.is_empty() {
            self.show_error("Enter both a title and prompt text", cx);
            return;
        }
        let id = format!("p-{}", chrono::Utc::now().timestamp_millis());
        self.prefs
            .saved_prompts
            .insert(0, SavedPrompt { id, title, body });
        self.prefs.save();
        self.prompt_title_field.update(cx, |f, cx| f.clear(cx));
        self.prompt_body_field.update(cx, |f, cx| f.clear(cx));
        self.adding_prompt = false;
        self.show_toast("Prompt saved", cx);
        cx.notify();
    }

    pub(super) fn delete_prompt(&mut self, id: String, cx: &mut Context<Self>) {
        self.prefs.saved_prompts.retain(|p| p.id != id);
        self.prefs.save();
        cx.notify();
    }
}
