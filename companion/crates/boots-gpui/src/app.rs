use anyhow::Context as _;
use boots_client::{Bot, BootsClient, ModelSettingsView, StreamItem};
use boots_credentials::StoredCredentials;
use gpui::{
    App, Bounds, Context, Entity, IntoElement, KeyBinding, SharedString, StatefulInteractiveElement,
    TitlebarOptions, Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
};
use gpui_platform::application;

use crate::line_input::{self, LineInput};
use crate::runtime;
use crate::theme;
use crate::widgets::{
    activity_row, bot_list_row, chat_bubble, chat_header, composer_bar, ghost_button,
    pinned_bot_circle, primary_button, profile_footer, rail_header, rail_tabs, sidebar_toolbar,
};

actions!(boots_app, [FormTab, FormTabPrev, SendMessage, PairSubmit]);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Pairing,
    Main,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RightRailTab {
    Activity,
    Library,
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
    url_field: Entity<LineInput>,
    code_field: Entity<LineInput>,
    composer_field: Entity<LineInput>,
    settings_chat_field: Entity<LineInput>,
    status_line: SharedString,
    bots: Vec<Bot>,
    selected_bot_id: Option<String>,
    session_id: Option<String>,
    continuation_token: Option<String>,
    messages: Vec<ChatLine>,
    streaming: bool,
    settings_view: Option<ModelSettingsView>,
    right_rail_tab: RightRailTab,
}

impl BootsApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let creds = boots_pairing::load_paired().ok().flatten();
        let paired = creds.is_some();
        let screen = if paired { Screen::Main } else { Screen::Pairing };
        let mut app = Self {
            screen,
            creds,
            url_field: cx.new(|cx| {
                LineInput::new(
                    "http://127.0.0.1:8080",
                    "https://your-server.example",
                    cx,
                )
            }),
            code_field: cx.new(LineInput::pairing_code),
            composer_field: cx.new(|cx| LineInput::composer("Message", cx)),
            settings_chat_field: cx.new(|cx| LineInput::new("", "Global chat model", cx)),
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
            right_rail_tab: RightRailTab::Activity,
        };
        if app.creds.is_some() {
            app.start_load_bots(cx);
        }
        app
    }

    fn on_form_tab(&mut self, _: &FormTab, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_next(cx);
    }

    fn on_form_tab_prev(&mut self, _: &FormTabPrev, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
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
            match runtime::block_on(client.list_bots()) {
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
                        app.update_composer_placeholder(cx);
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
        let url = self.url_field.read(cx).text().trim().to_string();
        let code = self.code_field.read(cx).text().trim().to_uppercase();
        if url.is_empty() || code.len() < 4 {
            self.status_line = "Enter a server URL and pairing code.".into();
            cx.notify();
            return;
        }
        self.status_line = "Pairing…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::block_on(boots_pairing::pair_with_code(&url, &code));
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
        self.update_composer_placeholder(cx);
        cx.notify();
    }

    fn open_session_for_bot(&mut self, bot_id: &str, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = bot_id.to_string();
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.create_session(&bot_id)) {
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
        let text = self.composer_field.read(cx).text().trim().to_string();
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

        self.composer_field.update(cx, |field, cx| field.clear(cx));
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
            let stream_result =
                runtime::block_on(client.post_message_stream(&session_id, &continuation, &text));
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
            while let Some(item) = runtime::block_on(stream.next()) {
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
            match runtime::block_on(client.get_model_settings()) {
                Ok(view) => {
                    let chat = view
                        .global
                        .chat_model
                        .clone()
                        .unwrap_or_else(|| "—".into());
                    let _ = this.update(cx, |app, cx| {
                        app.settings_chat_field
                            .update(cx, |field, cx| field.set_content(chat, cx));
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
        let chat = self.settings_chat_field.read(cx).text();
        let chat = chat.trim();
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
            match runtime::block_on(client.patch_model_settings(patch)) {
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

    fn selected_bot_accent(&self) -> gpui::Hsla {
        self.selected_bot_id
            .as_ref()
            .and_then(|id| self.bots.iter().find(|b| &b.id == id))
            .map(|b| theme::bot_accent(b.accent_color.as_deref()))
            .unwrap_or_else(theme::accent_primary)
    }

    fn update_composer_placeholder(&mut self, cx: &mut Context<Self>) {
        let name = self.selected_bot_name();
        let placeholder = format!("Message to {name}");
        self.composer_field.update(cx, |field, cx| {
            field.set_placeholder(placeholder, cx);
        });
    }

    fn bot_preview(&self, bot: &Bot) -> String {
        if self.selected_bot_id.as_deref() == Some(bot.id.as_str()) {
            if let Some(last) = self.messages.last() {
                return theme::truncate_preview(&last.text, 42);
            }
        }
        theme::truncate_preview(&bot.instructions, 42)
    }
}

impl Render for BootsApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.screen {
            Screen::Pairing => self.render_pairing(window, cx).into_any_element(),
            Screen::Main => self.render_main(cx).into_any_element(),
            Screen::Settings => self.render_settings(cx).into_any_element(),
        }
    }
}

impl BootsApp {
    fn render_pairing(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let url_field = self.url_field.clone();
        let code_field = self.code_field.clone();
        div()
            .size_full()
            .bg(theme::app_bg())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p_6()
            .text_color(theme::text_primary())
            .on_action(cx.listener(Self::on_form_tab))
            .on_action(cx.listener(Self::on_form_tab_prev))
            .on_action(cx.listener(|this, _: &PairSubmit, _, cx| {
                this.pair(cx);
            }))
            .child(
                div()
                    .w_full()
                    .max_w(theme::pairing_card_width())
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .rounded(theme::radius_lg())
                    .bg(theme::panel_bg())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child("Pair with Boots"),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(theme::text_secondary())
                                    .child("Connect this device to your server."),
                            ),
                    )
                    .child(line_input::labeled_field("Server URL", url_field))
                    .child(line_input::labeled_field("Pairing code", code_field))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::text_muted())
                            .child(
                                "Use the URL and code from `boots-server setup`. HTTP is fine for local dev.",
                            ),
                    )
                    .child(primary_button(
                        "Pair device",
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.pair(cx);
                        }),
                    ))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::text_muted())
                            .child(self.status_line.clone()),
                    ),
            )
    }

    fn render_main(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected_bot_id.clone();
        let composer_field = self.composer_field.clone();
        let streaming = self.streaming;
        let activity_tab = self.right_rail_tab == RightRailTab::Activity;

        let sidebar = div()
            .w(theme::sidebar_width())
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::sidebar_bg())
            .border_r_1()
            .border_color(theme::border_subtle())
            .child(div().px_3().pt_4().pb_2().child(sidebar_toolbar()))
            .when(!self.bots.is_empty(), |col| {
                col.child(
                    div()
                        .px_3()
                        .py_2()
                        .flex()
                        .flex_row()
                        .gap_3()
                        .children(self.bots.iter().take(4).map(|bot| {
                            let active = selected.as_deref() == Some(bot.id.as_str());
                            let bot_id = bot.id.clone();
                            let name = bot.name.clone();
                            let accent = theme::bot_accent(bot.accent_color.as_deref());
                            pinned_bot_circle(
                                name,
                                accent,
                                active,
                                cx.listener(move |this, _, _, cx| {
                                    this.select_bot(bot_id.clone(), cx);
                                }),
                            )
                        })),
                )
            })
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::text_muted())
                    .child("Workspace"),
            )
            .child(
                div()
                    .id("bot-list-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px_2()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(self.bots.iter().map(|bot| {
                        let active = selected.as_deref() == Some(bot.id.as_str());
                        let bot_id = bot.id.clone();
                        let name = bot.name.clone();
                        let preview = self.bot_preview(bot);
                        let accent = theme::bot_accent(bot.accent_color.as_deref());
                        bot_list_row(
                            name,
                            preview,
                            accent,
                            active,
                            cx.listener(move |this, _, _, cx| {
                                this.select_bot(bot_id.clone(), cx);
                            }),
                        )
                    })),
            )
            .child(profile_footer());

        let messages = self.messages.clone();
        let chat_body = div()
            .id("chat-messages")
            .flex_1()
            .overflow_y_scroll()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .when(messages.is_empty(), |el| {
                el.child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .text_color(theme::text_muted())
                        .child("Send a message to start the conversation."),
                )
            })
            .children(messages.iter().map(|line| {
                chat_bubble(line.role == Role::User, line.text.clone())
            }));

        let bot_name = self.selected_bot_name();
        let accent = self.selected_bot_accent();
        let status = self.status_line.clone();
        let chat = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::chat_bg())
            .on_action(cx.listener(|this, _: &SendMessage, _, cx| {
                this.send_message(cx);
            }))
            .child(chat_header(
                bot_name,
                accent,
                cx.listener(|this, _, _, cx| {
                    this.open_settings(cx);
                }),
            ))
            .child(
                div()
                    .px_5()
                    .pb_1()
                    .text_size(px(12.))
                    .text_color(theme::text_muted())
                    .child(status),
            )
            .child(chat_body)
            .child(composer_bar(
                composer_field,
                streaming,
                cx.listener(|this, _, _, cx| {
                    this.send_message(cx);
                }),
            ));

        let right_rail = div()
            .w(theme::right_rail_width())
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::sidebar_bg())
            .border_l_1()
            .border_color(theme::border_subtle())
            .p_4()
            .gap_3()
            .child(rail_header())
            .child(rail_tabs(
                activity_tab,
                cx.listener(|this, _, _, cx| {
                    this.right_rail_tab = RightRailTab::Activity;
                    cx.notify();
                }),
                cx.listener(|this, _, _, cx| {
                    this.right_rail_tab = RightRailTab::Library;
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .id("rail-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(activity_tab, |panel| {
                        panel
                            .child(activity_row("Merged PR #853"))
                            .child(activity_row("Session started"))
                            .child(activity_row("Model settings viewed"))
                            .child(
                                div()
                                    .pt_2()
                                    .text_size(px(12.))
                                    .text_color(theme::text_muted())
                                    .cursor_pointer()
                                    .child("Show more"),
                            )
                    })
                    .when(!activity_tab, |panel| {
                        panel.child(
                            div()
                                .text_size(px(13.))
                                .text_color(theme::text_secondary())
                                .child("Saved prompts and files will appear here."),
                        )
                    }),
            );

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme::app_bg())
            .child(sidebar)
            .child(chat)
            .child(right_rail)
    }

    fn render_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let settings_chat_field = self.settings_chat_field.clone();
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
            .bg(theme::app_bg())
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .text_color(theme::text_primary())
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Model settings"),
                    )
                    .child(ghost_button(
                        "Back to chat",
                        cx.listener(|this, _, _, cx| {
                            this.screen = Screen::Main;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme::text_secondary())
                    .child(self.status_line.clone()),
            )
            .child(line_input::labeled_field(
                "Global chat model",
                settings_chat_field,
            ))
            .child(primary_button(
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
                            .text_size(px(13.))
                            .text_color(theme::text_muted())
                            .child("Effective roles (read-only)"),
                    )
                    .child(
                        div()
                            .id("settings-effective")
                            .p_3()
                            .rounded(theme::radius_lg())
                            .bg(theme::panel_bg())
                            .border_1()
                            .border_color(theme::border_subtle())
                            .text_size(px(13.))
                            .overflow_y_scroll()
                            .max_h(px(320.))
                            .child(effective),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::text_muted())
                    .child(
                        "GET /v1/settings/models is public; PATCH requires your paired device token.",
                    ),
            )
    }
}

pub fn init(cx: &mut App) {
    line_input::register_line_input_bindings(cx);
    cx.bind_keys([
        KeyBinding::new("tab", FormTab, None),
        KeyBinding::new("shift-tab", FormTabPrev, None),
        KeyBinding::new("enter", SendMessage, Some("ComposerInput")),
        KeyBinding::new("enter", PairSubmit, Some("PairingInput")),
    ]);

    let bounds = Bounds::centered(None, size(px(1200.), px(780.0)), cx);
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