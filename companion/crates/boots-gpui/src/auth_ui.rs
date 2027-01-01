//! The first screen: connecting to a server with a code or a new account.

use crate::a11y::{Control, Role};
use crate::{
    app::{BootsApp, PairSubmit, Screen},
    avatars::{Avatar, AvatarMotion, BlobShape},
    icons::{self, IconName as Icon},
    line_input, runtime, theme,
    widgets::{compact_button, error_notice, primary_button},
};
use boots_client::{
    BootsClient,
    auth::{
        AuthError, ServerProbe, candidate_server_urls, looks_like_pairing_code, probe_single,
    },
};
use gpui::{ClipboardItem, Context, FontWeight, Hsla, div, prelude::*, px, rgb};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogLevel {
    Info,
    Ok,
    Err,
}

#[derive(Clone)]
pub(crate) struct AuthLogEntry {
    pub(crate) time: String,
    pub(crate) level: LogLevel,
    pub(crate) message: String,
}

#[derive(Default)]
pub(crate) struct AuthUi {
    pub(crate) testing: bool,
    pub(crate) probe: Option<Result<ServerProbe, AuthError>>,
    pub(crate) error_hint: Option<String>,
    pub(crate) logs: Vec<AuthLogEntry>,
    pub(crate) logs_open: bool,
    pub(crate) seq: u64,
}

impl AuthUi {
    pub(crate) fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        self.logs.push(AuthLogEntry {
            time,
            level,
            message: message.into(),
        });
        if self.logs.len() > 40 {
            let excess = self.logs.len() - 40;
            self.logs.drain(0..excess);
        }
    }

    pub(crate) fn format_logs(&self) -> String {
        self.logs
            .iter()
            .map(|entry| {
                let mark = match entry.level {
                    LogLevel::Info => "•",
                    LogLevel::Ok => "✓",
                    LogLevel::Err => "✗",
                };
                format!("[{}] {} {}", entry.time, mark, entry.message)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(crate) fn reset(&mut self) {
        self.testing = false;
        self.probe = None;
        self.error_hint = None;
        self.logs.clear();
        self.logs_open = false;
        self.seq = self.seq.wrapping_add(1);
    }
}

fn describe_secret_redacted(secret: &str, register: bool) -> String {
    let trimmed = secret.trim();
    if register {
        if trimmed.is_empty() {
            "no password".into()
        } else {
            format!("password: {} chars, redacted", trimmed.chars().count())
        }
    } else {
        format!("code: {} chars, redacted", trimmed.chars().count())
    }
}

fn scheme_label(url: &str) -> &'static str {
    if url.starts_with("https://") {
        "HTTPS"
    } else {
        "HTTP"
    }
}

fn handshake_failure_summary(url: &str, err: &AuthError) -> String {
    let scheme = scheme_label(url);
    let reason = err.summary.trim_end_matches('.');
    format!("{scheme} handshake failed: {reason}.")
}

impl BootsApp {
    pub(crate) fn test_server_connection(&mut self, cx: &mut Context<Self>) {
        if self.pairing || self.auth_ui.testing {
            return;
        }
        let raw = self.url_field.read(cx).text().trim().to_string();
        self.auth_ui.seq = self.auth_ui.seq.wrapping_add(1);
        let seq = self.auth_ui.seq;
        self.auth_ui.error_hint = None;
        self.pairing_error = false;

        let candidates = match candidate_server_urls(&raw) {
            Ok(urls) => urls,
            Err(msg) => {
                self.auth_ui.log(LogLevel::Err, format!("Invalid address \"{raw}\": {msg}"));
                self.auth_ui.probe = Some(Err(AuthError {
                    summary: msg.clone(),
                    hint: Some("Example: https://boots.example.com or 10.0.0.5:8080".into()),
                    detail: "invalid server address".into(),
                }));
                self.pairing_error = true;
                self.status_line = msg.into();
                self.auth_ui.error_hint =
                    Some("Example: https://boots.example.com or 10.0.0.5:8080".into());
                self.auth_ui.logs_open = true;
                cx.notify();
                return;
            }
        };

        self.auth_ui.testing = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            for (idx, url) in candidates.iter().enumerate() {
                let scheme = scheme_label(url);
                let url_for_ui = url.clone();
                let still_current = this
                    .update(cx, |app, cx| {
                        if app.auth_ui.seq != seq {
                            return false;
                        }
                        app.status_line = format!("Trying {scheme} handshake…").into();
                        app.auth_ui.log(
                            LogLevel::Info,
                            format!("Trying {scheme} handshake ({url_for_ui})…"),
                        );
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !still_current {
                    return;
                }

                let target = url.clone();
                let step = runtime::run(async move { Ok(probe_single(&target).await) }).await;
                let has_next = idx + 1 < candidates.len();
                let done = this
                    .update(cx, |app, cx| {
                        if app.auth_ui.seq != seq {
                            return true;
                        }
                        match step {
                            Ok(Ok(probe)) => {
                                app.auth_ui.testing = false;
                                app.auth_ui.log(
                                    LogLevel::Ok,
                                    format!(
                                        "{scheme} handshake succeeded — Boots Server {} ({} ms)",
                                        probe.version, probe.latency_ms
                                    ),
                                );
                                app.status_line = format!(
                                    "Connected to Boots Server {} ({} ms).",
                                    probe.version, probe.latency_ms
                                )
                                .into();
                                app.pairing_error = false;
                                app.auth_ui.error_hint = None;
                                app.auth_ui.probe = Some(Ok(probe));
                                cx.notify();
                                true
                            }
                            Ok(Err(err)) => {
                                app.auth_ui.log(
                                    LogLevel::Err,
                                    format!("{scheme} handshake failed: {}", err.detail),
                                );
                                if !has_next {
                                    app.auth_ui.testing = false;
                                    app.pairing_error = true;
                                    app.status_line =
                                        handshake_failure_summary(url, &err).into();
                                    app.auth_ui.error_hint = err.hint.clone();
                                    app.auth_ui.probe = Some(Err(err));
                                    app.auth_ui.logs_open = true;
                                    cx.notify();
                                    true
                                } else {
                                    cx.notify();
                                    false
                                }
                            }
                            Err(e) => {
                                app.auth_ui.testing = false;
                                app.auth_ui.log(LogLevel::Err, e.to_string());
                                app.pairing_error = true;
                                app.status_line = e.to_string().into();
                                app.auth_ui.logs_open = true;
                                cx.notify();
                                true
                            }
                        }
                    })
                    .unwrap_or(true);
                if done {
                    return;
                }
            }
        })
        .detach();
    }

    pub(crate) fn pair(&mut self, cx: &mut Context<Self>) {
        if self.pairing {
            return;
        }
        let raw_url = self.url_field.read(cx).text().trim().to_string();
        let code = self.code_field.read(cx).text().to_string();
        let register = self.register;
        self.auth_ui.error_hint = None;

        let candidates = match candidate_server_urls(&raw_url) {
            Ok(urls) => urls,
            Err(msg) => {
                self.pairing_error = true;
                self.status_line = msg.clone().into();
                self.auth_ui.error_hint =
                    Some("Example: https://boots.example.com or 10.0.0.5:8080".into());
                self.auth_ui
                    .log(LogLevel::Err, format!("Invalid address \"{raw_url}\": {msg}"));
                self.auth_ui.logs_open = true;
                cx.notify();
                return;
            }
        };

        if !register && code.trim().len() < 4 {
            self.pairing_error = true;
            self.status_line = "Enter an invitation or pairing code.".into();
            self.auth_ui.error_hint = Some(
                "Run boots-server pair on your server (or ~/boots/boots pair) to get a one-time code."
                    .into(),
            );
            cx.notify();
            return;
        }

        self.auth_ui.seq = self.auth_ui.seq.wrapping_add(1);
        let seq = self.auth_ui.seq;
        self.auth_ui.testing = false;
        self.pairing_error = false;
        self.pairing = true;
        let secret_note = describe_secret_redacted(&code, register);
        cx.notify();

        cx.spawn(async move |this, cx| {
            // 1. Live HTTPS -> HTTP handshake probing
            let mut found_probe: Option<ServerProbe> = None;
            for (idx, url) in candidates.iter().enumerate() {
                let scheme = scheme_label(url);
                let url_for_ui = url.clone();
                let still_current = this
                    .update(cx, |app, cx| {
                        if app.auth_ui.seq != seq {
                            return false;
                        }
                        app.status_line = format!("Trying {scheme} handshake…").into();
                        app.auth_ui.log(
                            LogLevel::Info,
                            format!("Trying {scheme} handshake ({url_for_ui})…"),
                        );
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !still_current {
                    return;
                }

                let target = url.clone();
                let step = runtime::run(async move { Ok(probe_single(&target).await) }).await;
                let has_next = idx + 1 < candidates.len();
                match step {
                    Ok(Ok(probe)) => {
                        let ok = this
                            .update(cx, |app, cx| {
                                if app.auth_ui.seq != seq {
                                    return false;
                                }
                                app.auth_ui.log(
                                    LogLevel::Ok,
                                    format!(
                                        "{scheme} handshake succeeded — Boots Server {} ({} ms)",
                                        probe.version, probe.latency_ms
                                    ),
                                );
                                app.auth_ui.probe = Some(Ok(probe.clone()));
                                app.status_line = if register {
                                    "Creating account…"
                                } else {
                                    "Verifying code…"
                                }
                                .into();
                                let ep = if register {
                                    "/v1/pairing/request"
                                } else {
                                    "/v1/pairing/complete"
                                };
                                app.auth_ui.log(
                                    LogLevel::Info,
                                    format!("POST {}{ep} ({secret_note})", probe.url),
                                );
                                cx.notify();
                                true
                            })
                            .unwrap_or(false);
                        if !ok {
                            return;
                        }
                        found_probe = Some(probe);
                        break;
                    }
                    Ok(Err(err)) => {
                        let stop = this
                            .update(cx, |app, cx| {
                                if app.auth_ui.seq != seq {
                                    return true;
                                }
                                app.auth_ui.log(
                                    LogLevel::Err,
                                    format!("{scheme} handshake failed: {}", err.detail),
                                );
                                if !has_next {
                                    app.pairing = false;
                                    app.pairing_error = true;
                                    app.status_line =
                                        handshake_failure_summary(url, &err).into();
                                    app.auth_ui.error_hint = err.hint.clone();
                                    app.auth_ui.probe = Some(Err(err));
                                    app.auth_ui.logs_open = true;
                                    cx.notify();
                                    true
                                } else {
                                    cx.notify();
                                    false
                                }
                            })
                            .unwrap_or(true);
                        if stop {
                            return;
                        }
                    }
                    Err(e) => {
                        let _ = this.update(cx, |app, cx| {
                            if app.auth_ui.seq != seq {
                                return;
                            }
                            app.pairing = false;
                            app.auth_ui.log(LogLevel::Err, e.to_string());
                            app.pairing_error = true;
                            app.status_line = e.to_string().into();
                            app.auth_ui.logs_open = true;
                            cx.notify();
                        });
                        return;
                    }
                }
            }

            let Some(probe) = found_probe else {
                return;
            };

            // 2. Authenticate against the working URL
            let auth_url = probe.url.clone();
            let outcome = runtime::run(async move {
                let client = BootsClient::new(&auth_url);
                let complete = match client.authenticate(&code, register).await {
                    Ok(c) => c,
                    Err(e) => return Ok(Err(e)),
                };
                let creds = boots_pairing::save_paired(&auth_url, complete.device_token)
                    .map_err(|e| AuthError {
                        summary: "Paired with server, but failed to save credentials locally.".into(),
                        hint: Some("Check your OS keychain / local permissions and try again.".into()),
                        detail: e.to_string(),
                    });
                Ok(creds)
            })
            .await;

            let _ = this.update(cx, |app, cx| {
                if app.auth_ui.seq != seq {
                    return;
                }
                app.pairing = false;
                match outcome {
                    Ok(Ok(creds)) => {
                        app.auth_ui.log(
                            LogLevel::Ok,
                            format!(
                                "{} succeeded ({secret_note})",
                                if register { "Registration" } else { "Pairing" }
                            ),
                        );
                        app.creds = Some(creds);
                        app.watch_shared(cx);
                        app.screen = Screen::Main;
                        app.register = false;
                        app.auth_ui.reset();
                        app.code_field.update(cx, |f, cx| f.clear(cx));
                        app.status_line = "Paired. Loading bots…".into();
                        app.start_load_bots(cx);
                        app.refresh_routines(cx);
                        app.fetch_model_settings(cx);
                        app.fetch_connectors(cx);
                    }
                    Ok(Err(err)) => {
                        app.auth_ui.log(LogLevel::Err, err.detail.clone());
                        app.pairing_error = true;
                        app.status_line = err.summary.into();
                        app.auth_ui.error_hint = err.hint;
                        app.auth_ui.logs_open = true;
                    }
                    Err(e) => {
                        app.auth_ui.log(LogLevel::Err, e.to_string());
                        app.pairing_error = true;
                        app.status_line = e.to_string().into();
                        app.auth_ui.logs_open = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_pairing_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let url_field = self.url_field.clone();
        let code_field = self.code_field.clone();
        let raw_url = url_field.read(cx).text().trim().to_string();
        let code_text = code_field.read(cx).text();
        let accent = theme::accent_primary();
        let busy = self.pairing || self.auth_ui.testing;
        let looks_like_code_on_register =
            self.register && looks_like_pairing_code(&code_text);

        let mode_segment = |id: &'static str, label: &'static str, active: bool, target_register: bool| {
            div()
                .id(id)
                .readable(Role::Tab, label)
                .aria_selected(active)
                .flex_1()
                .text_center()
                .rounded_full()
                .px(px(12.))
                .py(px(7.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active {
                    theme::user_bubble_text()
                } else {
                    theme::text_secondary()
                })
                .bg(if active {
                    theme::accent_surface(accent)
                } else {
                    theme::surface_recessed()
                })
                .when(!active && !busy, |el| {
                    el.control(Role::Tab, label).cursor_pointer()
                        .hover(|s| {
                            s.bg(theme::hover_strong())
                                .text_color(theme::text_primary())
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.register = target_register;
                            app.pairing_error = false;
                            app.auth_ui.error_hint = None;
                            app.status_line = if target_register {
                                "Leave the password blank if the server doesn't require one."
                            } else {
                                "Enter a one-time code from boots-server pair or an invitation."
                            }
                            .into();
                            cx.notify();
                        }))
                })
                .child(label)
        };

        let server_status_row: Option<gpui::AnyElement> =
            if let Some(Ok(probe)) = &self.auth_ui.probe {
                Some(
                    div()
                        .pl(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(theme::pr_open_green())
                        .child(div().size(px(6.)).rounded_full().bg(theme::pr_open_green()))
                        .child(format!(
                            "Boots Server {} · {} ms ({})",
                            probe.version, probe.latency_ms, probe.url
                        ))
                        .into_any_element(),
                )
            } else {
                None
            };

        let logs_count = self.auth_ui.logs.len();
        let logs_open = self.auth_ui.logs_open;
        let log_section: Option<gpui::AnyElement> = if logs_count > 0 {
            let formatted = self.auth_ui.format_logs();
            let mut entries = div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(10.))
                .rounded(theme::radius_md())
                .bg(theme::code_block_bg())
                .border_1()
                .border_color(theme::border_card());
            for entry in &self.auth_ui.logs {
                let (mark, color): (&'static str, Hsla) = match entry.level {
                    LogLevel::Info => ("•", theme::text_muted()),
                    LogLevel::Ok => ("✓", theme::pr_open_green()),
                    LogLevel::Err => ("✗", theme::danger_text()),
                };
                entries = entries.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(theme::text_faint())
                                .child(entry.time.clone()),
                        )
                        .child(div().flex_shrink_0().text_color(color).child(mark))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_color(if entry.level == LogLevel::Err {
                                    theme::danger_text()
                                } else {
                                    theme::text_secondary()
                                })
                                .child(entry.message.clone()),
                        ),
                );
            }
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .pt(px(4.))
                    .border_t_1()
                    .border_color(theme::border_card())
                    .child(
                        div()
                            .id("auth-log-toggle")
                            .button("Connection log")
                            .aria_expanded(self.auth_ui.logs_open)
                            .flex()
                            .items_center()
                            .justify_between()
                            .py(px(4.))
                            .px(px(4.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::surface_card_hover()))
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.auth_ui.logs_open = !app.auth_ui.logs_open;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(12.5))
                                    .text_color(theme::text_secondary())
                                    .child(icons::icon(
                                        Icon::Terminal2,
                                        15.,
                                        theme::text_secondary(),
                                    ))
                                    .child(format!("Connection log ({logs_count})")),
                            )
                            .child(icons::chevron(
                                Icon::ChevronRight,
                                logs_open,
                                14.,
                                theme::text_muted(),
                            )),
                    )
                    .when(logs_open, |el| {
                        el.child(entries).child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(6.))
                                .child(compact_button(
                                    "auth-log-clear",
                                    "Clear",
                                    None,
                                    true,
                                    cx.listener(|app, _, _, cx| {
                                        app.auth_ui.logs.clear();
                                        app.auth_ui.logs_open = false;
                                        cx.notify();
                                    }),
                                ))
                                .child(compact_button(
                                    "auth-log-copy",
                                    "Copy log",
                                    None,
                                    true,
                                    cx.listener(move |app, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            formatted.clone(),
                                        ));
                                        app.show_toast("Connection log copied", cx);
                                    }),
                                )),
                        )
                    })
                    .into_any_element(),
            )
        } else {
            None
        };

        div()
            .id("pairing-scroll")
            .size_full()
            .overflow_y_scroll()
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
                    .mb(px(20.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(Avatar::new(
                        BlobShape::named("cloud"),
                        rgb(0xf4f4f5).into(),
                        42.,
                        AvatarMotion::Idle,
                    ))
                    .child(Avatar::new(
                        BlobShape::named("hexagon"),
                        accent,
                        56.,
                        AvatarMotion::Active,
                    ))
                    .child(Avatar::new(
                        BlobShape::named("rounded_square"),
                        rgb(0x2086ff).into(),
                        42.,
                        AvatarMotion::Idle,
                    )),
            )
            .child(
                div()
                    .w_full()
                    .max_w(theme::pairing_card_width())
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(22.))
                    .rounded(px(18.))
                    .bg(theme::surface_card())
                    .border_1()
                    .border_color(theme::border_card())
                    // Clear segmented mode switcher at top
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .p(px(4.))
                            .rounded_full()
                            .bg(theme::surface_recessed())
                            .child(mode_segment(
                                "mode-code",
                                "Connect with code",
                                !self.register,
                                false,
                            ))
                            .child(mode_segment(
                                "mode-register",
                                "Create account",
                                self.register,
                                true,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .line_height(px(24.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(if self.register {
                                        "Create an account"
                                    } else {
                                        "Connect to Boots"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(theme::text_secondary())
                                    .child(if self.register {
                                        "Join a server with public registration enabled."
                                    } else {
                                        "Use a code from boots-server pair or an invitation from an admin."
                                    }),
                            ),
                    )
                    // Server input + Test connection button
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .pl(px(14.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(theme::text_secondary())
                                            .child("Server"),
                                    )
                                    .child(compact_button(
                                        "auth-test-server",
                                        if self.auth_ui.testing {
                                            "Testing…"
                                        } else {
                                            "Test connection"
                                        },
                                        None,
                                        !busy && !raw_url.is_empty(),
                                        cx.listener(|app, _, _, cx| {
                                            app.test_server_connection(cx);
                                        }),
                                    )),
                            )
                            .child(url_field)
                            .children(server_status_row),
                    )
                    // Code or password input
                    .child(line_input::labeled_field(
                        if self.register {
                            "Server password (if required)"
                        } else {
                            "Pairing or invitation code"
                        },
                        code_field,
                    ))
                    // Smart hint if user pasted a pairing code on the Register tab
                    .when(looks_like_code_on_register, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .p(px(12.))
                                .rounded(theme::radius_md())
                                .bg(theme::surface_recessed())
                                .border_1()
                                .border_color(theme::border_subtle())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .text_size(px(12.5))
                                        .text_color(rgb(0xffbf67))
                                        .child(icons::icon(
                                            Icon::AlertCircle,
                                            16.,
                                            rgb(0xffbf67).into(),
                                        ))
                                        .child("That looks like a pairing code from boots-server pair."),
                                )
                                .child(
                                    div().flex().justify_end().child(compact_button(
                                        "switch-to-code",
                                        "Switch to Connect with code",
                                        Some(accent),
                                        !busy,
                                        cx.listener(|app, _, _, cx| {
                                            app.register = false;
                                            app.pairing_error = false;
                                            app.auth_ui.error_hint = None;
                                            app.status_line =
                                                "Ready — click Connect to pair with this code."
                                                    .into();
                                            cx.notify();
                                        }),
                                    )),
                                ),
                        )
                    })
                    .child(primary_button(
                        if self.pairing {
                            if self.register {
                                "Creating account…"
                            } else {
                                "Connecting…"
                            }
                        } else if self.register {
                            "Create account"
                        } else {
                            "Connect"
                        },
                        accent,
                        !busy,
                        cx.listener(|this, _, _, cx| {
                            this.pair(cx);
                        }),
                    ))
                    .when(self.pairing_error, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(error_notice(self.status_line.clone()))
                                .when_some(self.auth_ui.error_hint.clone(), |inner, hint| {
                                    inner.child(
                                        div()
                                            .px(px(6.))
                                            .text_size(px(12.))
                                            .line_height(px(17.))
                                            .text_color(theme::text_secondary())
                                            .child(hint),
                                    )
                                }),
                        )
                    })
                    .when(!self.pairing_error && !self.status_line.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(px(theme::CAPTION))
                                .text_center()
                                .text_color(theme::text_secondary())
                                .child(self.status_line.clone()),
                        )
                    })
                    .children(log_section),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secrets_in_auth_log_notes() {
        let secret = "E88E9C19761CF56936E4BFED5CF8BB75";
        let note = describe_secret_redacted(secret, false);
        assert!(!note.contains(secret));
        assert!(note.contains("32 chars"));
        assert!(note.contains("redacted"));

        let pw = "super-secret-pw";
        let pw_note = describe_secret_redacted(pw, true);
        assert!(!pw_note.contains(pw));
        assert!(pw_note.contains("redacted"));
        assert_eq!(describe_secret_redacted("", true), "no password");
    }
}
