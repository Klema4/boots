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
    app.sync_groups();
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
    cx.add_window_view(|window, cx| {
        startup::watch_window(window, cx);
        sample(messages, cx)
    })
}

/// The field with keyboard focus, or a place in a dialog.
fn focused(app: &Entity<BootsApp>, cx: &mut VisualTestContext) -> &'static str {
    cx.update(|window, cx| {
        let app = app.read(cx);
        let is = |field: &Entity<LineInput>| field.read(cx).focus_handle(cx).is_focused(window);
        if is(&app.composer_field) {
            "message"
        } else if is(&app.search_field) {
            "search"
        } else if app.dialog_focus.contains_focused(window, cx) {
            "dialog"
        } else if window.focused(cx).is_some() {
            "other"
        } else {
            "nothing"
        }
    })
}

#[gpui::test]
fn app_shortcuts_work_without_focus(cx: &mut TestAppContext) {
    let (app, cx) = open(2, cx);
    let main = |key: &str| line_input::Platform::CURRENT.main(key);
    assert_eq!(focused(&app, cx), "nothing");
    cx.simulate_keystrokes(&main("b"));
    assert!(!app.read_with(cx, |app, _| app.prefs.sidebar_open));
    cx.simulate_keystrokes(&main("f"));
    assert!(app.read_with(cx, |app, _| app.prefs.sidebar_open && app.search_open));
    assert_eq!(focused(&app, cx), "search");
    cx.simulate_keystrokes(&main(","));
    assert!(app.read_with(cx, |app, _| matches!(app.overlay, Overlay::Settings(_))));
    assert_eq!(focused(&app, cx), "dialog");
}

#[gpui::test]
fn tab_stays_in_a_dialog_and_comes_back(cx: &mut TestAppContext) {
    let (app, cx) = open(2, cx);
    cx.simulate_keystrokes(&line_input::Platform::CURRENT.main(","));
    for key in ["tab", "shift-tab"] {
        for _ in 0..40 {
            cx.simulate_keystrokes(key);
            assert_eq!(focused(&app, cx), "dialog");
        }
    }
    cx.simulate_keystrokes("escape");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(app.read_with(cx, |app, _| app.overlay == Overlay::None));
    assert_eq!(focused(&app, cx), "message");
}

/// What a screen reader gets, one line for each element.
fn spoken(cx: &mut VisualTestContext) -> Vec<(String, serde_json::Value)> {
    fn walk(value: &serde_json::Value, found: &mut Vec<(String, serde_json::Value)>) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(role) = map.get("role").and_then(|role| role.as_str()) {
                    found.push((role.to_owned(), value.clone()));
                }
                map.values().for_each(|value| walk(value, found));
            }
            serde_json::Value::Array(list) => list.iter().for_each(|value| walk(value, found)),
            _ => {}
        }
    }
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let tree = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.debug_a11y_tree_json()
    });
    let mut found = Vec::new();
    walk(&serde_json::from_str(&tree.expect("accessibility is on")).unwrap(), &mut found);
    found
}

/// The names of everything that can be clicked. Each of them must have a name
/// and take focus, or it works only with a mouse and good eyes.
fn controls(cx: &mut VisualTestContext) -> Vec<String> {
    let actions = |node: &serde_json::Value, name: &str| {
        node["on_action"].as_array().is_some_and(|all| all.iter().any(|action| action == name))
    };
    spoken(cx)
        .iter()
        .filter(|(_, node)| actions(node, "Click"))
        .map(|(role, node)| {
            let label = node["label"].as_str().unwrap_or_default();
            assert!(!label.trim().is_empty(), "{role} without a name: {node}");
            assert!(actions(node, "Focus"), "{label} does not take focus");
            label.to_owned()
        })
        .collect()
}

#[gpui::test]
fn screen_readers_can_use_the_main_screen(cx: &mut TestAppContext) {
    let (_, cx) = open(2, cx);
    let names = controls(cx);
    for name in ["Search bots", "Bot 3", "New chat", "Reply", "Add to message", "Library", "Chat 2"] {
        assert!(names.iter().any(|it| it == name), "{name} is missing in {names:?}");
    }
    let nodes = spoken(cx);
    let field = nodes.iter().find(|(role, _)| role == "MultilineTextInput").expect("message field");
    assert!(field.1["label"].as_str().is_some_and(|label| label.contains("Message")), "{}", field.1);
    assert!(nodes.iter().any(|(role, node)| {
        role == "Article" && node["label"].as_str().is_some_and(|label| label.starts_with("You: Question 0"))
    }));
}

#[gpui::test]
fn screen_readers_can_use_every_dialog(cx: &mut TestAppContext) {
    let (app, cx) = open(2, cx);
    let dialogs = [
        Overlay::CreateBot,
        Overlay::Memory,
        Overlay::Connectors,
        Overlay::Settings(SettingsTab::General),
        Overlay::Settings(SettingsTab::Models),
        Overlay::Settings(SettingsTab::Computers),
        Overlay::Settings(SettingsTab::Account),
        Overlay::Settings(SettingsTab::Usage),
        Overlay::Bot(BotTab::Settings),
    ];
    for dialog in dialogs {
        app.update(cx, |app, cx| {
            app.overlay = dialog;
            cx.notify();
        });
        let names = controls(cx);
        assert!(names.len() > 3, "{}: {names:?}", dialog.title());
        assert!(
            spoken(cx).iter().any(|(role, node)| role == "Dialog" && node["label"] == dialog.title()),
            "{} is not announced",
            dialog.title()
        );
    }
}

#[gpui::test]
fn enter_presses_the_focused_button(cx: &mut TestAppContext) {
    let (app, cx) = open(0, cx);
    // The first place Tab reaches is the search button of the sidebar.
    cx.simulate_keystrokes("tab");
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    assert!(app.read_with(cx, |app, _| app.search_open));
}

#[gpui::test]
fn escape_closes_things_without_focus(cx: &mut TestAppContext) {
    let (app, cx) = open(0, cx);
    app.update(cx, |app, cx| {
        app.profile_menu_open = true;
        cx.notify();
    });
    assert_eq!(focused(&app, cx), "nothing");
    cx.simulate_keystrokes("escape");
    assert!(!app.read_with(cx, |app, _| app.profile_menu_open));
}

/// The same key must not do two things in one place on any platform.
#[gpui::test]
fn no_shortcut_is_bound_twice(cx: &mut TestAppContext) {
    use line_input::Platform;
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let mut seen = std::collections::HashSet::new();
        for key in cx.update(|cx| startup::shortcuts(platform, cx)) {
            let name = format!("{:?} {:?}", key.keystrokes(), key.predicate());
            assert!(seen.insert(name.clone()), "{platform:?}: {name}");
        }
    }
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

/// The message at the top of the chat, and whether the newest one is followed.
fn place(app: &Entity<BootsApp>, cx: &mut VisualTestContext) -> (usize, bool) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    app.read_with(cx, |app, _| (app.chat_list.state.logical_scroll_top().item_ix, app.chat_at_bottom()))
}

#[gpui::test]
fn chat_follows_the_reply_until_scrolled_up(cx: &mut TestAppContext) {
    let (app, cx) = open(80, cx);
    let stream = |cx: &mut VisualTestContext| {
        app.update(cx, |app, cx| {
            let line = app.messages.last_mut().unwrap();
            line.text.push_str("\n\nmore\n\nand more");
            cx.notify();
        });
    };
    let (start, _) = place(&app, cx);
    assert!(start > 60, "only the end is drawn, not from {start}");
    for _ in 0..40 {
        stream(cx);
    }
    let (row, follows) = place(&app, cx);
    assert!(follows && row >= start);

    cx.simulate_keystrokes("pageup pageup");
    let (row, follows) = place(&app, cx);
    assert!(!follows);
    stream(cx);
    assert_eq!(place(&app, cx), (row, false), "new text must not move what the user reads");

    cx.simulate_keystrokes("pagedown pagedown pagedown");
    assert!(place(&app, cx).1);
}

#[gpui::test]
fn page_keys_scroll_the_chat_from_the_message_field(cx: &mut TestAppContext) {
    let (app, cx) = open(80, cx);
    cx.update(|window, cx| {
        let focus = app.read(cx).composer_field.focus_handle(cx);
        window.focus(&focus, cx);
    });
    place(&app, cx);
    cx.simulate_keystrokes("pageup");
    assert!(!place(&app, cx).1);
    assert_eq!(focused(&app, cx), "message");
}

#[gpui::test]
fn earlier_messages_do_not_move_the_chat(cx: &mut TestAppContext) {
    let (app, cx) = open(40, cx);
    place(&app, cx);
    app.update(cx, |app, cx| {
        let mut all = std::mem::take(&mut sample(60, cx).messages);
        for (index, line) in all.iter_mut().enumerate() {
            line.seq = Some(index as i64 - 20);
        }
        app.messages = all;
        app.scroll_to_message(20, cx);
        cx.notify();
    });
    assert_eq!(place(&app, cx), (20 + chat_list::HEADER, false));
}

#[gpui::test]
fn another_chat_opens_at_its_end(cx: &mut TestAppContext) {
    let (app, cx) = open(80, cx);
    place(&app, cx);
    cx.simulate_keystrokes("pageup");
    assert!(!place(&app, cx).1);
    app.update(cx, |app, cx| {
        app.session_id = Some("session-1".into());
        app.messages.truncate(50);
        cx.notify();
    });
    let (row, follows) = place(&app, cx);
    assert!(follows && row > 40);
}

#[gpui::test]
fn selected_text_stays_selected_off_the_screen(cx: &mut TestAppContext) {
    let (app, cx) = open(80, cx);
    place(&app, cx);
    let message = cx.update(|window, cx| {
        let focus = app.read(cx).chat_list.selection(79).focus_handle(cx);
        window.focus(&focus, cx);
        focus
    });
    place(&app, cx);
    for _ in 0..10 {
        cx.simulate_keystrokes("pageup");
        place(&app, cx);
    }
    assert!(place(&app, cx).0 < 70);
    cx.executor().advance_clock(Duration::from_secs(1));
    assert!(cx.update(|window, _| message.is_focused(window)));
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
    // Animations follow the clock of the test.
    for _ in 0..30 {
        cx.update(|cx| window.update(cx, |_, _, cx| cx.notify())).unwrap();
        cx.advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
    }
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

/// Uses a running server with an empty database and a fresh code from `boots-server pair`:
/// `BOOTS_TEST_SERVER=http://127.0.0.1:18080 BOOTS_TEST_CODE=… cargo test -p boots-gpui real_server -- --ignored`
#[gpui::test]
#[ignore = "needs a server"]
fn chats_work_with_a_real_server(cx: &mut TestAppContext) {
    let server = std::env::var("BOOTS_TEST_SERVER").expect("BOOTS_TEST_SERVER is its address");
    let code = std::env::var("BOOTS_TEST_CODE").expect("BOOTS_TEST_CODE is a code for pairing");
    cx.executor().allow_parking();
    cx.update(startup::install);
    let client = BootsClient::with_http(&server, runtime::http());
    let paired = futures::executor::block_on(runtime::run(async move { client.pairing_complete(&code).await }));
    let creds = boots_credentials::StoredCredentials {
        base_url: server,
        device_token: paired.unwrap().device_token,
        paired_at: "test".into(),
    };
    let (app, cx) = cx.add_window_view(|window, cx| {
        startup::watch_window(window, cx);
        let mut app = BootsApp::new(UiPrefs::default(), Some(creds), cx);
        app.screen = Screen::Main;
        app.start_load_bots(cx);
        app.watch_shared(cx);
        app
    });
    let until = |what: &str, cx: &mut VisualTestContext, done: &dyn Fn(&BootsApp) -> bool| {
        for _ in 0..500 {
            cx.run_until_parked();
            if app.read_with(cx, |app, _| done(app)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
            cx.executor().advance_clock(Duration::from_millis(20));
        }
        let status = app.read_with(cx, |app, _| {
            format!("{} {:?} {} chats", app.status_line, app.session_id, app.sessions.len())
        });
        panic!("{what}: {status}");
    };
    until("a chat opens", cx, &|app| app.session_id.is_some() && !app.bots.is_empty());

    // A new chat is empty at once and gets its identifier later.
    let first = app.read_with(cx, |app, _| app.session_id.clone());
    cx.simulate_keystrokes(&line_input::Platform::CURRENT.main("n"));
    assert!(app.read_with(cx, |app, _| app.session_id != first && app.messages.is_empty()));
    until("the new chat is ready", cx, &|app| app.session_id.is_some() && app.sessions.len() == 2);

    // Quick changes arrive in order: the last one wins.
    let bot = app.read_with(cx, |app, _| app.selected_bot_id.clone().unwrap());
    for color in ["#2086ff", "#11c973", "#ec3589", "#a855f7"] {
        app.update(cx, |app, cx| app.set_active_bot_color(color, cx));
    }
    let client = app.read_with(cx, |app, _| app.client().unwrap());
    let color = || {
        let (client, bot) = (client.clone(), bot.clone());
        futures::executor::block_on(runtime::save(async move { client.get_bot(&bot).await }))
            .unwrap()
            .accent_color
    };
    cx.run_until_parked();
    assert_eq!(color().as_deref(), Some("#a855f7"));

    let second = app.read_with(cx, |app, _| app.session_id.clone().unwrap());
    app.update(cx, |app, cx| app.delete_session_by_id(second.clone(), cx));
    assert_eq!(app.read_with(cx, |app, _| app.sessions.len()), 1);
    until("the older chat opens", cx, &|app| app.session_id == first);
}
