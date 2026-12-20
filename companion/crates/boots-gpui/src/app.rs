use gpui::{
    AnyElement, App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, size,
};
use gpui_platform::application;

use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Pairing,
    Main,
}

pub struct BootsApp {
    screen: Screen,
    server_url: SharedString,
    pairing_code: SharedString,
    status_line: SharedString,
    bots_placeholder: Vec<SharedString>,
    chat_placeholder: SharedString,
}

impl BootsApp {
    fn new() -> Self {
        let paired = boots_pairing::load_paired().ok().flatten().is_some();
        Self {
            screen: if paired { Screen::Main } else { Screen::Pairing },
            server_url: "https://your-domain.example".into(),
            pairing_code: String::new().into(),
            status_line: "Enter your server URL and pairing code from setup.".into(),
            bots_placeholder: vec!["Boots (default)".into()],
            chat_placeholder: "Chat will appear here after pairing.".into(),
        }
    }
}

impl Render for BootsApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> AnyElement {
        if self.screen == Screen::Pairing {
            self.render_pairing_root().into_any_element()
        } else {
            self.render_main().into_any_element()
        }
    }
}

impl BootsApp {
    fn render_pairing_root(&self) -> impl IntoElement {
        div()
            .size_full()
            .bg(theme::bg())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .text_color(theme::muted())
            .child(
                div()
                    .text_xl()
                    .text_color(gpui::white())
                    .child("Pair with your Boots server"),
            )
            .child(
                div()
                    .max_w(px(480.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().child("Server URL (placeholder — wire input in next milestone)"))
                    .child(
                        div()
                            .p_2()
                            .bg(theme::surface())
                            .rounded_md()
                            .child(self.server_url.clone()),
                    )
                    .child(div().child("Pairing code"))
                    .child(
                        div()
                            .p_2()
                            .bg(theme::surface())
                            .rounded_md()
                            .child(if self.pairing_code.is_empty() {
                                "XXXXXX".into()
                            } else {
                                self.pairing_code.clone()
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(
                                "After server setup, enter your HTTPS URL and the 6-character code from `boots-server setup`.",
                            ),
                    )
                    .child(div().text_sm().child(self.status_line.clone())),
            )
    }

    fn render_main(&self) -> impl IntoElement {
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
            .children(self.bots_placeholder.iter().map(|name| {
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme::bg())
                    .text_color(gpui::white())
                    .child(name.clone())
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
                    .text_color(gpui::white())
                    .child("Boots"),
            )
            .child(
                div()
                    .flex_1()
                    .p_4()
                    .text_color(theme::muted())
                    .child(self.chat_placeholder.clone()),
            )
            .child(
                div()
                    .p_3()
                    .border_t_1()
                    .border_color(theme::surface())
                    .child("Message composer (stub)"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .p_2()
                    .child(
                        "Settings (stub): global chat model, sub-agent model, per-bot overrides — coming soon.",
                    ),
            );

        let right_rail = div()
            .w(px(48.))
            .h_full()
            .bg(theme::surface())
            .flex()
            .items_start()
            .justify_center()
            .p_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .child("…"),
            );

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(theme::bg())
            .child(sidebar)
            .child(chat)
            .child(right_rail)
    }
}

pub fn init(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1100.), px(720.0)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        |_, cx| cx.new(|_| BootsApp::new()),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

#[allow(dead_code)]
fn _app_ref() {
    let _ = application;
}