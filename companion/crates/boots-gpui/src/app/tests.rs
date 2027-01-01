//! Draws the real app in memory, without a window, a server or saved settings.

use super::*;
use gpui::{TestAppContext, VisualTestContext};

pub(super) const REPLY: &str = "Here is what I found, **step by step**:\n\n\
    1. The `worker` keeps one connection open and reuses it for each request.\n\
    2. Requests time out after *30 seconds*, see [the docs](https://example.com/docs).\n\n\
    ```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n\n\
    - Keep the queue short\n- Retry with a delay\n\nLet me know if you want me to change it.";

fn bot(index: usize) -> Bot {
    serde_json::from_value(serde_json::json!({
        "id": format!("bot-{index}"),
        "name": format!("Bot {index}"),
        "instructions": "Help with the project.",
        "last_reply_preview": "All tests passed, the release is ready to ship.",
    }))
    .unwrap()
}

fn session(index: usize) -> SessionSummary {
    serde_json::from_value(serde_json::json!({
        "id": format!("session-{index}"),
        "bot_id": "bot-0",
        "title": format!("Chat {index}"),
        "message_count": 12,
        "continuation_token": "token",
        "created_at": 1_700_000_000,
    }))
    .unwrap()
}

/// The main screen with this many messages, as if they came from a server.
pub(super) fn sample(messages: usize, cx: &mut Context<BootsApp>) -> BootsApp {
    let mut app = BootsApp::new(UiPrefs::default(), None, cx);
    app.screen = Screen::Main;
    app.bots = (0..12).map(bot).collect();
    app.sessions = (0..8).map(session).collect();
    app.selected_bot_id = Some("bot-0".into());
    app.session_id = Some("session-0".into());
    app.messages = (0..messages)
        .map(|index| {
            let mut line = ChatLine::assistant(Some(index as i64));
            if index % 2 == 0 {
                line.role = Role::User;
                line.text = format!("Question {index}: how does the worker talk to the server?");
            } else {
                line.text = REPLY.into();
            }
            line
        })
        .collect();
    app
}

pub(super) fn open(messages: usize, cx: &mut TestAppContext) -> (Entity<BootsApp>, &mut VisualTestContext) {
    cx.update(startup::install);
    cx.add_window_view(|_, cx| sample(messages, cx))
}

#[gpui::test]
fn main_screen_draws_with_and_without_messages(cx: &mut TestAppContext) {
    let (app, cx) = open(0, cx);
    cx.run_until_parked();
    app.update(cx, |app, cx| {
        app.messages = vec![ChatLine::assistant(Some(1))];
        app.messages[0].text = REPLY.into();
        cx.notify();
    });
    cx.run_until_parked();
    app.read_with(cx, |app, _| assert_eq!(app.messages.len(), 1));
}

/// The app with real fonts and icons, as it looks on a Mac.
#[cfg(target_os = "macos")]
fn headless(
    size: gpui::Size<gpui::Pixels>,
    build: impl FnOnce(&mut Context<BootsApp>) -> BootsApp,
) -> (gpui::HeadlessAppContext, gpui::WindowHandle<BootsApp>) {
    let mut cx = gpui::HeadlessAppContext::with_platform(
        Arc::new(gpui_platform_apple::AppleTextSystem::new()),
        Arc::new(crate::TablerAssetSource),
        gpui_platform::current_headless_renderer,
    );
    cx.update(startup::install);
    let window = cx.open_window(size, |_, cx| cx.new(build)).unwrap();
    cx.run_until_parked();
    (cx, window)
}

/// Saves a picture of the main screen to the path in `BOOTS_SCREENSHOT`.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "writes a picture"]
fn screenshot() {
    let path = std::env::var("BOOTS_SCREENSHOT").expect("BOOTS_SCREENSHOT is the output path");
    let (mut cx, window) = headless(gpui::size(px(1280.), px(800.)), |cx| sample(6, cx));
    cx.capture_screenshot(window.into()).unwrap().save(path).unwrap();
}

/// Prints how long one frame of a streamed reply takes. Run it optimized:
/// `cargo test --release -p boots-gpui frame_cost -- --ignored --nocapture`
#[cfg(target_os = "macos")]
#[test]
#[ignore = "measures speed"]
fn frame_cost() {
    for (messages, panels) in [(20, true), (80, true), (320, true), (80, false)] {
        let (mut cx, window) = headless(gpui::size(px(1440.), px(900.)), |cx| {
            let mut app = sample(messages, cx);
            app.prefs.right_rail_open = panels;
            app.prefs.sidebar_open = panels;
            app
        });
        let mut frames = Vec::new();
        for frame in 0..220 {
            cx.update(|cx| {
                window.update(cx, |app, _, cx| {
                    if let Some(line) = app.messages.last_mut() {
                        line.text.push_str(" word");
                    }
                    cx.notify();
                })
            })
            .unwrap();
            let took = cx
                .update_window(window.into(), |_, window, cx| {
                    let started = std::time::Instant::now();
                    window.draw(cx).clear(cx);
                    started.elapsed()
                })
                .unwrap();
            if frame >= 20 {
                frames.push(took);
            }
        }
        frames.sort();
        println!(
            "{messages} messages, panels {}: median {:.2} ms, p95 {:.2} ms",
            if panels { "open" } else { "closed" },
            frames[100].as_secs_f64() * 1000.,
            frames[190].as_secs_f64() * 1000.,
        );
    }
}
