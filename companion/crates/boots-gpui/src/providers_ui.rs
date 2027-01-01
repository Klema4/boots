//! Model providers in Settings and the choice of a model for a chat.

mod picker;
mod router;

use crate::a11y::{Control, Role};
use crate::{
    app::{BootsApp, SettingsTab},
    icons::{self, IconName},
    line_input::LineInput,
    providers::{Provider, Selection, Status, validate_model},
    runtime, theme,
    widgets::{compact_button, panel},
};
use gpui::{AnimationExt, ClipboardItem, Context, Entity, FontWeight, Hsla, div, prelude::*, px};
use std::collections::HashMap;

pub(crate) struct ProviderSettings {
    pub picker: picker::Picker,
    pub router: router::RouterUi,
    relays: HashMap<Provider, runtime::LiveConnection>,
    choices: tokio::sync::watch::Sender<HashMap<String, Selection>>,
    status: HashMap<Provider, Status>,
    model: Entity<LineInput>,
}

impl ProviderSettings {
    pub fn new(cx: &mut Context<BootsApp>) -> Self {
        let model = cx.new(|cx| LineInput::new("", "Provider default", cx));
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            status: HashMap::new(),
            picker: picker::Picker::default(),
            router: router::RouterUi::new(cx),
            relays: Default::default(),
            choices: tokio::sync::watch::channel(HashMap::new()).0,
            model,
        }
    }
}

fn mark(provider: Option<Provider>) -> IconName {
    match provider {
        None => IconName::Server,
        Some(Provider::OpenCode | Provider::Copilot) => IconName::Code,
        Some(Provider::Ollama | Provider::LmStudio) => IconName::Cpu,
        Some(Provider::Codex) => IconName::BrandOpenai,
        Some(Provider::Claude) => IconName::BrandClaude,
        Some(Provider::Antigravity) => IconName::BrandGoogleGemini,
    }
}

impl BootsApp {
    pub(crate) fn desktop_selection(&self) -> Option<&Selection> {
        self.prefs.providers.get(self.provider_choice()?)
    }

    fn provider_choice(&self) -> Option<&str> {
        let bot = self.selected_bot()?;
        Some(self.prefs.choice_for(&bot.id, bot.owned && !bot.shared))
    }

    pub(crate) fn remember_provider(&mut self) {
        if let Some(bot) = self.selected_bot().filter(|b| b.owned && !b.shared) {
            let id = bot.id.clone();
            self.prefs.remember_choice(&id);
        }
        self.sync_phone_providers();
        self.prefs.save();
    }

    pub(crate) fn server_available(&self) -> bool {
        self.provider_settings.router.info.as_ref().is_some_and(|i| i.server)
    }

    pub(crate) fn needs_provider(&self) -> bool {
        self.desktop_selection().is_none() && match self.router_selection() {
            Some(boots_client::providers::ChatRoute::Personal { key_id, .. }) =>
                !self.selected_bot().is_some_and(|b| b.owned && !b.shared) ||
                self.provider_settings.router.info.as_ref().is_some_and(|info| !info.keys.iter().any(|k| &k.id == key_id)),
            _ => !self.server_available(),
        }
    }

    pub(crate) fn refresh_providers(&mut self, cx: &mut Context<Self>) {
        self.refresh_router(true, cx);
        let model = self
            .desktop_selection()
            .map(|p| p.model.clone())
            .unwrap_or_default();
        self.provider_settings
            .model
            .update(cx, |f, cx| f.set_content(model, cx));
        for provider in Provider::ALL {
            self.check_provider(provider, false, cx);
        }
    }

    fn check_provider(&mut self, provider: Provider, login: bool, cx: &mut Context<Self>) {
        let statuses = &mut self.provider_settings.status;
        if matches!(
            statuses.get(&provider),
            Some(Status::SigningIn | Status::Checking)
        ) {
            return;
        }
        if !self.provider_settings.picker.open {
            self.provider_settings.picker.invalidate(provider);
        }
        statuses.insert(
            provider,
            if login {
                Status::SigningIn
            } else {
                Status::Checking
            },
        );
        cx.notify();
        cx.spawn(async move |this, cx| {
            let status = runtime::run(async move {
                if login {
                    if provider.login().await.is_err() && provider == Provider::Copilot {
                        return Ok(Status::SignedOut);
                    }
                }
                Ok(provider.status().await)
            })
            .await
            .unwrap_or(Status::Failed("Sign-in check interrupted"));
            let _ = this.update(cx, |app, cx| {
                app.provider_settings.status.insert(provider, status);
                if login && app.provider_settings.picker.open {
                    app.load_catalog(provider, cx);
                }
                if login && !matches!(status, Status::Ready(_)) {
                    app.show_toast(
                        "Copy the login command, run it in Terminal, then refresh.",
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_provider(&mut self, provider: Option<Provider>, cx: &mut Context<Self>) {
        let model =
            if provider.is_some() && provider == self.desktop_selection().map(|s| s.provider) {
                self.provider_settings
                    .model
                    .read(cx)
                    .text()
                    .trim()
                    .to_owned()
            } else {
                String::new()
            };
        self.save_provider(provider, model, None, cx);
    }

    fn save_provider(
        &mut self,
        provider: Option<Provider>,
        model: String,
        effort: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(bot) = self.selected_bot() else {
            return;
        };
        if self.streaming {
            return;
        }
        let id = bot.id.clone();
        if let Some(provider) = provider {
            if let Err(e) = validate_model(&model) {
                self.show_error(e.to_string(), cx);
                return;
            }
            self.prefs.server_defaults.remove(&id);
            self.prefs.routes.remove(&id);
            self.prefs.providers.insert(
                id,
                Selection {
                    provider,
                    model: model.clone(),
                    effort,
                },
            );
        } else {
            if !self.server_available() { return; }
            self.prefs.providers.remove(&id);
            self.prefs.routes.remove(&id);
            self.prefs.server_defaults.insert(id);
        }
        self.provider_settings
            .model
            .update(cx, |f, cx| f.set_content(model, cx));
        self.remember_provider();
        cx.notify();
    }

    pub(crate) fn render_providers(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let selection = self.desktop_selection();
        let bot = self.selected_bot();
        let has_bot = bot.is_some();
        let title = match bot {
            Some(bot) => format!("Chat provider for {}", bot.label()),
            None => "Chat provider".into(),
        };
        let active = selection.map(|s| s.provider);
        let note = if self.needs_provider() && has_bot {
            "Choose a desktop model or connect a provider below to start chatting.".into()
        } else if self.router_selection().is_some() {
            format!(
                "Selected in the model picker · {}",
                self.effective_chat_model()
            )
        } else {
            match (has_bot, active) {
                (false, _) => "Select a bot to choose a model.".into(),
                (true, _) if bot.is_some_and(|b| b.shared) => "Your choice only applies to your messages. Your provider receives shared chat history. Everyone in this chat can see the replies.".into(),
                (true, None) => "Use your subscription on this device. Your provider receives chat context and tool results. Boots saves chats on your server.".into(),
                (true, Some(p)) => format!(
                    "{} receives chat context and tool results. Your server stores chats and runs scheduled tasks.{}",
                    p.label(),
                    if p == Provider::Antigravity { " Antigravity supports text only." } else { "" },
                ),
            }
        };

        let mut rows = panel();
        for provider in self.server_available().then_some(None).into_iter().chain(Provider::ALL.map(Some)) {
            let selected = active == provider && self.router_selection().is_none();
            rows = rows.child(self.provider_row(provider, selected, has_bot, accent, cx));
            if let Some(selection) = selection.filter(|_| selected && has_bot) {
                rows = rows.child(self.provider_model(selection, accent, cx));
            }
        }

        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .pt(px(10.))
                    .pb(px(5.))
                    .pl(px(14.))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(theme::CAPTION))
                            .text_color(theme::text_secondary())
                            .child(title),
                    )
                    .child(provider_action(
                        "refresh-providers",
                        IconName::Refresh,
                        "Refresh",
                        cx.listener(|app, _, _, cx| {
                            app.refresh_router(true, cx);
                            for provider in Provider::ALL {
                                app.check_provider(provider, false, cx);
                            }
                        }),
                    )),
            )
            .child(rows)
            .child(
                div()
                    .pt(px(9.))
                    .px(px(14.))
                    .text_size(px(theme::CAPTION))
                    .line_height(px(18.))
                    .text_color(theme::text_secondary())
                    .child(note),
            )
            .child(self.phone_settings(accent, cx))
    }

    fn provider_row(
        &self,
        provider: Option<Provider>,
        selected: bool,
        has_bot: bool,
        accent: Hsla,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let name = provider.map(Provider::label).unwrap_or("Boots server");
        let status = provider.map(|p| {
            self.provider_settings
                .status
                .get(&p)
                .copied()
                .unwrap_or(Status::Checking)
        });
        let description = match status {
            None => self.server_chat_model(),
            Some(Status::Ready(info)) => info.to_owned(),
            Some(Status::Missing) if provider == Some(Provider::Ollama) => {
                "Start Ollama on port 11434 and load a model".into()
            }
            Some(Status::Missing) if provider == Some(Provider::LmStudio) => {
                "Start LM Studio on port 1234 and load a model".into()
            }
            Some(Status::Missing) => "CLI not installed".into(),
            Some(Status::SigningIn) => "Finish sign-in in your browser".into(),
            Some(Status::Failed(reason)) => reason.into(),
            Some(Status::SignedOut) => "Signed out".into(),
            Some(Status::Checking) => "Checking…".into(),
        };
        let ready = matches!(status, None | Some(Status::Ready(_)));
        let selectable = ready && !selected && !self.streaming && (provider.is_none() || has_bot);

        div()
            .id(format!("choose-{name}"))
            .readable(Role::RadioButton, name)
            .aria_selected(selected)
            .aria_description(description.clone())
            .px(px(14.))
            .py(px(11.))
            .flex()
            .items_center()
            .gap(px(12.))
            .when(provider.is_some(), |el| {
                el.border_t_1().border_color(theme::border_card())
            })
            .when(selectable, |el| {
                el.cursor_pointer()
                    .control(Role::RadioButton, name)
                    .hover(|s| s.bg(theme::surface_card_hover()))
                    .on_click(cx.listener(move |app, _, _, cx| app.select_provider(provider, cx)))
            })
            .child(icons::icon(mark(provider), 22., theme::text_primary()))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(theme::LABEL))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .child(name),
                    )
                    .child(
                        div()
                            .when(!matches!(status, Some(Status::Failed(_))), |el| {
                                el.truncate()
                            })
                            .text_size(px(theme::CAPTION))
                            .line_height(px(18.))
                            .text_color(if matches!(status, Some(Status::Failed(_))) {
                                theme::danger_text()
                            } else {
                                theme::text_secondary()
                            })
                            .child(description),
                    ),
            )
            .when(ready && provider == Some(Provider::OpenCode), |el| {
                el.child(provider_action(
                    "opencode-login",
                    IconName::Copy,
                    "Copy login",
                    cx.listener(|app, _, _, cx| {
                        cx.stop_propagation();
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            Provider::OpenCode.terminal_login(),
                        ));
                        app.show_toast("Run the command in Terminal, then refresh.", cx);
                    }),
                ))
            })
            .when(ready && provider == Some(Provider::Copilot), |el| {
                el.child(compact_button(
                    "copilot-login",
                    "Sign in",
                    None,
                    true,
                    cx.listener(|app, _, _, cx| {
                        cx.stop_propagation();
                        app.check_provider(Provider::Copilot, true, cx);
                    }),
                ))
            })
            .when_some(provider.zip(status).filter(|_| !ready), |el, (p, state)| {
                el.child(Self::provider_setup(p, state, cx))
            })
            .when(selected || ready, |el| {
                el.child(provider_indicator(selected, selectable, accent))
            })
    }

    fn provider_setup(provider: Provider, status: Status, cx: &Context<Self>) -> impl IntoElement {
        let action = match status {
            Status::Missing => Some("Install guide"),
            Status::SignedOut => Some("Sign in"),
            Status::Failed(_) => Some("Retry"),
            _ => None,
        };
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .when(
                matches!(status, Status::SignedOut | Status::SigningIn),
                |el| {
                    el.child(provider_action(
                        format!("copy-login-{}", provider.label()),
                        IconName::Copy,
                        "Copy command",
                        cx.listener(move |app, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                provider.terminal_login(),
                            ));
                            app.show_toast(
                                "Login command copied. Run it in Terminal, then refresh.",
                                cx,
                            );
                        }),
                    ))
                },
            )
            .when_some(action, |el, label| {
                el.child(compact_button(
                    format!("setup-{}", provider.label()),
                    label,
                    None,
                    true,
                    cx.listener(move |app, _, _, cx| match status {
                        Status::Missing => cx.open_url(provider.install_url()),
                        Status::SignedOut => app.check_provider(provider, true, cx),
                        Status::Failed(_) => app.check_provider(provider, false, cx),
                        _ => {}
                    }),
                ))
            })
    }

    fn provider_model(
        &self,
        selection: &Selection,
        accent: Hsla,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let provider = selection.provider;
        let model = self.provider_settings.model.read(cx).content.trim();
        let error = validate_model(model).err();
        let can_apply = !self.streaming && model != selection.model && error.is_none();
        let field = div()
            .pl(px(48.))
            .pr(px(14.))
            .pb(px(if error.is_some() { 5. } else { 14. }))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(theme::CAPTION))
                    .text_color(theme::text_secondary())
                    .child("Model on this device"),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .child(self.provider_settings.model.clone()),
            )
            .child(compact_button(
                "save-provider-model",
                "Apply",
                Some(accent),
                can_apply,
                cx.listener(move |app, _, _, cx| app.select_provider(Some(provider), cx)),
            ));
        div()
            .flex()
            .flex_col()
            .child(field)
            .when_some(error, |el, error| {
                el.child(
                    div()
                        .pl(px(48.))
                        .pb(px(10.))
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::danger_text())
                        .child(error.to_string()),
                )
            })
    }
}

fn provider_indicator(selected: bool, selectable: bool, accent: Hsla) -> impl IntoElement {
    let circle = div().flex_shrink_0().size(px(19.)).rounded_full();
    if selected {
        circle
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::accent_surface(accent))
            .child(icons::icon(IconName::Check, 14., theme::user_bubble_text()))
            .with_animation("provider-selected", crate::motion::fade(150), |el, t| {
                el.opacity(t)
            })
            .into_any_element()
    } else {
        circle
            .border_1()
            .border_color(if selectable {
                theme::text_muted()
            } else {
                theme::border_focus()
            })
            .into_any_element()
    }
}

fn provider_action(
    id: impl Into<gpui::SharedString>,
    icon: IconName,
    label: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex_shrink_0()
        .h(px(28.))
        .px(px(8.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(theme::CAPTION))
        .text_color(theme::text_secondary())
        .cursor_pointer()
        .button(label)
        .hover(|s| s.bg(theme::hover_strong()))
        .on_click(on_click)
        .child(icons::icon(icon, 15., theme::text_secondary()))
        .child(label)
}
