use anyhow::Context as _;
use boots_client::{Bot, BootsClient, ModelSettingsView, StreamItem};
use boots_credentials::StoredCredentials;
use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, KeyDownEvent, SharedString, StatefulInteractiveElement,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;

use crate::theme;
use crate::widgets::{button, handle_line_key, line_input};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Pairing,
    Main,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    User,
    Assistant,
}

#[derive(Clone)]
struct ChatLine {
    role: Role,
    text: String,
}

pub struct BootsApp {
    screen: Screen,
    creds: Option<StoredCredentials>,
    url_input: String,
    code_input: String,
    composer_input: String,
    settings_chat_input: String,
    status_line: SharedString,
    bots: Vec<Bot>,
    selected_bot_id: Option<String>,
    session_id: Option<String>,
    continuation_token: Option<String>,
    messages: Vec<ChatLine>,
    streaming: bool,
    settings_view: Option<ModelSettingsView>,
    url_focus: FocusHandle,
    code_focus: FocusHandle,
    composer_focus: FocusHandle,
    settings_chat_focus: FocusHandle,
}

impl BootsApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let creds = boots_pairing::load_paired().ok().flatten();
        let paired = creds.is_some();
        let screen = if paired { Screen::Main } else { Screen::Pairing };
        let mut app = Self {
            screen,
            creds,
            url_input: "http://127.0.0.1:8080".to_string(),
            code_input: String::new(),
            composer_input: String::new(),
            settings_chat_input: String::new(),
            status_line: if paired {
                "Loading bots…".into()
            } else {
                "Enter your server URL and the 6-character pairing code from setup.".into()
            },
            bots: Vec::new(),
            selected_bot_id: None,
            session_id: None,
            continuation_token: None,
            messages: Vec::new(),
            streaming: false,
            settings_view: None,
            url_focus: cx.focus_handle(),
            code_focus: cx.focus_handle(),
            composer_focus: cx.focus_handle(),
            settings_chat_focus: cx.focus_handle(),
        };
        if app.creds.is_some() {
            app.start_load_bots(cx);
        }
        app
    }

    fn client(&self) -> anyhow::Result<BootsClient> {
        let creds = self.creds.as_ref().context("not paired")?;
        Ok(BootsClient::new(&creds.base_url).with_token(&creds.device_token))
    }

    fn start_load_bots(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            match client.list_bots().await {
                Ok(bots) => {
                    let _ = this.update(cx, |app, cx| {
                        app.bots = bots;
                        if app.selected_bot_id.is_none() {
                            app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                        }
                        app.status_line = "Select a bot and send a message.".into();
                        if let Some(id) = app.selected_bot_id.clone() {
                            app.open_session_for_bot(&id, cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Failed to load bots: {e}").into();
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn pair(&mut self, cx: &mut Context<Self>) {
        let url = self.url_input.trim().to_string();
        let code = self.code_input.trim().to_uppercase();
        if url.is_empty() || code.len() < 4 {
            self.status_line = "Enter a server URL and pairing code.".into();
            cx.notify();
            return;
        }
        self.status_line = "Pairing…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = boots_pairing::pair_with_code(&url, &code).await;
            let _ = this.update(cx, |app, cx| {
                match result {
                    Ok(creds) => {
                        app.creds = Some(creds);
                        app.screen = Screen::Main;
                        app.status_line = "Paired. Loading bots…".into();
                        app.start_load_bots(cx);
                    }
                    Err(e) => {
                        app.status_line = format!("Pairing failed: {e}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_bot(&mut self, bot_id: String, cx: &mut Context<Self>) {
        if self.streaming {
            return;
        }
        self.selected_bot_id = Some(bot_id.clone());
        self.messages.clear();
        self.session_id = None;
        self.continuation_token = None;
        self.open_session_for_bot(&bot_id, cx);
        cx.notify();
    }

    fn open_session_for_bot(&mut self, bot_id: &str, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = bot_id.to_string();
        cx.spawn(async move |this, cx| {
            match client.create_session(&bot_id).await {
                Ok(session) => {
                    let _ = this.update(cx, |app, cx| {
                        app.session_id = Some(session.session_id);
                        app.continuation_token = Some(session.continuation_token);
                        app.status_line = "Ready.".into();
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Session error: {e}").into();
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn send_message(&mut self, cx: &mut Context<Self>) {
        if self.streaming {
            return;
        }
        let text = self.composer_input.trim().to_string();
        if text.is_empty() {
            return;
        }
        let session_id = match &self.session_id {
            Some(id) => id.clone(),
            None => {
                self.status_line = "No active session yet.".into();
                cx.notify();
                return;
            }
        };
        let continuation = match &self.continuation_token {
            Some(t) => t.clone(),
            None => {
                self.status_line = "Missing continuation token.".into();
                cx.notify();
                return;
            }
        };

        self.composer_input.clear();
        self.messages.push(ChatLine {
            role: Role::User,
            text: text.clone(),
        });
        self.messages.push(ChatLine {
            role: Role::Assistant,
            text: String::new(),
        });
        self.streaming = true;
        self.status_line = "Assistant is typing…".into();
        cx.notify();

        let Ok(client) = self.client() else {
            self.streaming = false;
            return;
        };

        cx.spawn(async move |this, cx| {
            let stream_result = client
                .post_message_stream(&session_id, &continuation, &text)
                .await;
            let mut stream = match stream_result {
                Ok(s) => s,
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.streaming = false;
                        app.status_line = format!("Send failed: {e}").into();
                        cx.notify();
                    });
                    return;
                }
            };

            use futures::StreamExt;
            while let Some(item) = stream.next().await {
                match item {
                    Ok(StreamItem::TextDelta(delta)) => {
                        let _ = this.update(cx, |app, cx| {
                            if let Some(last) = app.messages.last_mut() {
                                if last.role == Role::Assistant {
                                    last.text.push_str(&delta);
                                }
                            }
                            cx.notify();
                        });
                    }
                    Ok(StreamItem::TurnCompleted { continuation_token }) => {
                        let _ = this.update(cx, |app, cx| {
                            app.continuation_token = Some(continuation_token);
                            app.streaming = false;
                            app.status_line = "Ready.".into();
                            cx.notify();
                        });
                        break;
                    }
                    Err(e) => {
                        let _ = this.update(cx, |app, cx| {
                            app.streaming = false;
                            app.status_line = format!("Stream error: {e}").into();
                            cx.notify();
                        });
                        break;
                    }
                }
            }
            let _ = this.update(cx, |app, cx| {
                if app.streaming {
                    app.streaming = false;
                    app.status_line = "Stream ended.".into();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::Settings;
        self.status_line = "Loading model settings…".into();
        cx.notify();
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            match client.get_model_settings().await {
                Ok(view) => {
                    let chat = view
                        .global
                        .chat_model
                        .clone()
                        .unwrap_or_else(|| "—".into());
                    let _ = this.update(cx, |app, cx| {
                        app.settings_chat_input = chat;
                        app.settings_view = Some(view);
                        app.status_line =
                            "Edit global chat model and save (requires device token).".into();
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Settings load failed: {e}").into();
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(mut view) = self.settings_view.clone() else {
            return;
        };
        let chat = self.settings_chat_input.trim();
        if chat.is_empty() || chat == "—" {
            view.global.chat_model = None;
        } else {
            view.global.chat_model = Some(chat.to_string());
        }
        let patch = view.global.clone();
        let Ok(client) = self.client() else {
            self.status_line =
                "PATCH requires a paired device token; showing read-only values.".into();
            cx.notify();
            return;
        };
        self.status_line = "Saving…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            match client.patch_model_settings(patch).await {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        app.settings_view = Some(updated);
                        app.status_line = "Settings saved.".into();
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!(
                            "Save failed (need valid device auth): {e}. Values remain read-only."
                        )
                        .into();
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn selected_bot_name(&self) -> SharedString {
        self.selected_bot_id
            .as_ref()
            .and_then(|id| self.bots.iter().find(|b| &b.id == id))
            .map(|b| b.name.clone().into())
            .unwrap_or_else(|| "Boots".into())
    }
}

impl Render for BootsApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.screen {
            Screen::Pairing => self.render_pairing(window, cx).into_any_element(),
            Screen::Main => self.render_main(window, cx).into_any_element(),
            Screen::Settings => self.render_settings(window, cx).into_any_element(),
        }
    }
}

impl BootsApp {
    fn render_pairing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(theme::bg())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .text_color(theme::on_surface())
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::on_surface())
                    .child("Pair with your Boots server"),
            )
            .child(
                div()
                    .max_w(px(480.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(line_input(
                        "Server base URL",
                        self.url_input.clone(),
                        &self.url_focus,
                        window,
                        cx.listener(|this, event: &KeyDownEvent, _, cx| {
                            handle_line_key(event, &mut this.url_input);
                            cx.notify();
                        }),
                    ))
                    .child(line_input(
                        "Pairing code",
                        self.code_input.clone(),
                        &self.code_focus,
                        window,
                        cx.listener(|this, event: &KeyDownEvent, _, cx| {
                            handle_line_key(event, &mut this.code_input);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::muted())
                            .child(
                                "Use the URL and pairing code from `boots-server setup` (HTTP is fine for local dev).",
                            ),
                    )
                    .child(button(
                        "Pair device",
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.pair(cx);
                        }),
                    ))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::muted())
                            .child(self.status_line.clone()),
                    ),
            )
    }

    fn render_main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected_bot_id.clone();
        let sidebar = div()
            .w(px(260.))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::surface())
            .border_r_1()
            .border_color(gpui::black())
            .p_3()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::white())
                    .child("Bots"),
            )
            .children(self.bots.iter().map(|bot| {
                let active = selected.as_deref() == Some(bot.id.as_str());
                let bot_id = bot.id.clone();
                div()
                    .id(bot.id.clone())
                    .p_2()
                    .rounded_md()
                    .bg(if active {
                        theme::accent()
                    } else {
                        theme::bg()
                    })
                    .text_color(gpui::white())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_bot(bot_id.clone(), cx);
                    }))
                    .child(bot.name.clone())
            }));

        let messages = self.messages.clone();
        let chat_body = div()
            .id("chat-messages")
            .flex_1()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .children(messages.iter().map(|line| {
                let color = if line.role == Role::User {
                    theme::accent()
                } else {
                    theme::muted()
                };
                let label = if line.role == Role::User {
                    "You"
                } else {
                    "Assistant"
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(color)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_color(gpui::white())
                            .child(line.text.clone()),
                    )
            }));

        let chat = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::bg())
            .child(
                div()
                    .p_3()
                    .border_b_1()
                    .border_color(theme::surface())
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .text_color(gpui::white())
                            .child(self.selected_bot_name()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::muted())
                            .child(self.status_line.clone()),
                    ),
            )
            .child(chat_body)
            .child(
                div()
                    .p_3()
                    .border_t_1()
                    .border_color(theme::surface())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(line_input(
                        "Message",
                        self.composer_input.clone(),
                        &self.composer_focus,
                        window,
                        cx.listener(|this, event: &KeyDownEvent, _, cx| {
                            if event.keystroke.key == "enter" {
                                this.send_message(cx);
                                return;
                            }
                            handle_line_key(event, &mut this.composer_input);
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        if self.streaming {
                            "Streaming…"
                        } else {
                            "Send"
                        },
                        !self.streaming,
                        cx.listener(|this, _, _, cx| {
                            this.send_message(cx);
                        }),
                    )),
            );

        let right_rail = div()
            .w(px(56.))
            .h_full()
            .bg(theme::surface())
            .flex()
            .flex_col()
            .items_center()
            .p_2()
            .gap_2()
            .child(button(
                "Set",
                false,
                cx.listener(|this, _, _, cx| {
                    this.open_settings(cx);
                }),
            ));

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme::bg())
            .child(sidebar)
            .child(chat)
            .child(right_rail)
    }

    fn render_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let effective = self
            .settings_view
            .as_ref()
            .map(|v| {
                v.effective_global
                    .iter()
                    .map(|(k, val)| format!("{k}: {val}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_else(|| "No settings loaded.".to_string());

        div()
            .size_full()
            .bg(theme::bg())
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .text_color(gpui::white())
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(div().text_xl().child("Model settings"))
                    .child(button(
                        "Back",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.screen = Screen::Main;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme::muted())
                    .child(self.status_line.clone()),
            )
            .child(line_input(
                "Global chat model",
                self.settings_chat_input.clone(),
                &self.settings_chat_focus,
                window,
                cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    handle_line_key(event, &mut this.settings_chat_input);
                    cx.notify();
                }),
            ))
            .child(button(
                "Save global chat model",
                true,
                cx.listener(|this, _, _, cx| {
                    this.save_settings(cx);
                }),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::muted())
                            .child("Effective roles (read-only)"),
                    )
                    .child(
                        div()
                            .id("settings-effective")
                            .p_3()
                            .rounded_md()
                            .bg(theme::surface())
                            .text_sm()
                            .overflow_y_scroll()
                            .max_h(px(320.))
                            .child(effective),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(
                        "GET /v1/settings/models is public; PATCH requires your paired device token.",
                    ),
            )
    }
}

pub fn init(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1100.), px(720.0)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(640.), px(480.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Boots".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        |_, cx| cx.new(|cx| BootsApp::new(cx)),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

#[allow(dead_code)]
fn _app_ref() {
    let _ = application;
}