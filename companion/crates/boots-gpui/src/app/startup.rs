//! Fonts, shortcuts, menus and the main window.

use super::*;
use crate::line_input::{Platform, bind};

#[cfg(target_os = "macos")]
fn sync_motion_preference(cx: &mut App) {
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    cx.set_reduce_motion(workspace.accessibilityDisplayShouldReduceMotion());
}

#[cfg(windows)]
fn sync_motion_preference(cx: &mut App) {
    use windows::UI::ViewManagement::UISettings;
    if let Ok(enabled) = UISettings::new().and_then(|settings| settings.AnimationsEnabled()) {
        cx.set_reduce_motion(!enabled);
    }
}

/// GNOME and the desktops based on it. Others keep the animations.
#[cfg(target_os = "linux")]
fn sync_motion_preference(cx: &mut App) {
    cx.spawn(async move |cx| {
        let reduce = cx
            .background_executor()
            .spawn(async {
                std::process::Command::new("gsettings")
                    .args(["get", "org.gnome.desktop.interface", "enable-animations"])
                    .output()
                    .is_ok_and(|output| output.stdout.starts_with(b"false"))
            })
            .await;
        cx.update(|cx| cx.set_reduce_motion(reduce));
    })
    .detach();
}

pub fn init(cx: &mut App) {
    install(cx);
    open_window(cx);
    cx.activate(true);
}

/// Everything the app needs before its first window.
pub(super) fn install(cx: &mut App) {
    cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(
        include_bytes!("../../assets/InstrumentSans.ttf"),
    )]).expect("load Instrument Sans");
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    sync_motion_preference(cx);
    let keys = shortcuts(Platform::CURRENT, cx);
    cx.bind_keys(keys);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    // These work even when nothing has keyboard focus, and from the menu.
    cx.on_action(|_: &FormTab, cx| in_window(cx, |app, window, cx| app.on_form_tab(&FormTab, window, cx)));
    cx.on_action(|_: &FormTabPrev, cx| {
        in_window(cx, |app, window, cx| app.on_form_tab_prev(&FormTabPrev, window, cx))
    });
    cx.on_action(|_: &CancelOverlay, cx| {
        in_window(cx, |app, window, cx| {
            if app.screen == Screen::Main && app.desktop.is_none() {
                app.on_escape(&CancelOverlay, window, cx);
            }
        })
    });
    cx.on_action(|_: &ToggleSidebar, cx| in_window(cx, BootsApp::toggle_sidebar));
    cx.on_action(|_: &FindBot, cx| in_window(cx, BootsApp::find_bot));
    cx.on_action(|_: &NewChat, cx| {
        in_window(cx, |app, window, cx| {
            if app.screen == Screen::Main
                && app.overlay == Overlay::None
                && let Some(bot) = app.selected_bot_id.clone()
            {
                app.create_new_session_for_bot(&bot, cx);
                window.focus(&app.composer_field.read(cx).focus_handle(cx), cx);
            }
        })
    });
    cx.on_action(|_: &OpenSettings, cx| {
        in_window(cx, |app, window, cx| {
            if app.screen == Screen::Main && app.overlay == Overlay::None {
                app.open_settings(SettingsTab::General, window, cx);
            }
        })
    });
    cx.on_action(|_: &ChatPageUp, cx| in_window(cx, |app, _, cx| app.scroll_chat_page(-1., cx)));
    cx.on_action(|_: &ChatPageDown, cx| in_window(cx, |app, _, cx| app.scroll_chat_page(1., cx)));
    cx.on_action(|_: &CloseWindow, cx| in_window(cx, |_, window, _| window.remove_window()));
    cx.on_action(|_: &Minimize, cx| in_window(cx, |_, window, _| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| in_window(cx, |_, window, _| window.zoom_window()));
    cx.on_action(|_: &ToggleFullScreen, cx| in_window(cx, |_, window, _| window.toggle_fullscreen()));
    #[cfg(target_os = "macos")]
    cx.set_menus(menus());
}

/// Every shortcut of the app. Shortcuts of text fields are in `line_input/keys.rs`.
pub(super) fn shortcuts(platform: Platform, cx: &App) -> Vec<KeyBinding> {
    let main = |key| platform.main(key);
    let mut keys = line_input::bindings(platform, cx);
    keys.extend([
        bind("tab", FormTab, None, cx),
        bind("shift-tab", FormTabPrev, None, cx),
        bind("escape", CancelOverlay, None, cx),
        bind("enter", SendMessage, Some("ComposerInput"), cx),
        bind(&main("enter"), SendMessageCmd, Some("ComposerInput"), cx),
        bind("enter", PairSubmit, Some("PairingInput"), cx),
        bind(&main("n"), NewChat, None, cx),
        bind(&main("f"), FindBot, None, cx),
        bind(&main("b"), ToggleSidebar, None, cx),
        bind(&main(","), OpenSettings, None, cx),
        bind("pageup", ChatPageUp, None, cx),
        bind("pagedown", ChatPageDown, None, cx),
    ]);
    keys.extend(match platform {
        Platform::Mac => vec![
            bind("cmd-q", Quit, None, cx),
            bind("cmd-w", CloseWindow, None, cx),
            bind("cmd-m", Minimize, None, cx),
            bind("cmd-h", Hide, None, cx),
            bind("alt-cmd-h", HideOthers, None, cx),
            bind("ctrl-cmd-f", ToggleFullScreen, None, cx),
        ],
        Platform::Windows => vec![
            bind("alt-f4", Quit, None, cx),
            bind("f11", ToggleFullScreen, None, cx),
        ],
        Platform::Linux => vec![
            bind("alt-f4", Quit, None, cx),
            bind("ctrl-q", Quit, None, cx),
            bind("f11", ToggleFullScreen, None, cx),
        ],
    });
    keys
}

#[cfg(target_os = "macos")]
fn menus() -> [gpui::Menu; 4] {
    use gpui::{Menu, MenuItem, OsAction, SystemMenuType};
    use line_input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    [
        Menu::new("Boots").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Boots", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit Boots", Quit),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            MenuItem::action("New Chat", NewChat),
            MenuItem::action("Find Bot", FindBot),
            MenuItem::separator(),
            MenuItem::action("Toggle Sidebar", ToggleSidebar),
            MenuItem::action("Toggle Full Screen", ToggleFullScreen),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
            MenuItem::action("Close Window", CloseWindow),
        ]),
    ]
}

/// Runs once the current event is done, because the window is busy until then.
fn in_window(cx: &mut App, run: fn(&mut BootsApp, &mut Window, &mut Context<BootsApp>)) {
    cx.defer(move |cx| match main_window(cx) {
        Some(window) => {
            let _ = window.update(cx, run);
        }
        None => open_window(cx),
    });
}

fn main_window(cx: &App) -> Option<gpui::WindowHandle<BootsApp>> {
    cx.windows().into_iter().find_map(|window| window.downcast())
}

/// A click on the Dock icon. On macOS the app keeps running without a window.
pub fn reopen(cx: &mut App) {
    if main_window(cx).is_none() {
        open_window(cx);
    }
    cx.activate(true);
}

fn open_window(cx: &mut App) {
    let prefs = UiPrefs::load();
    let creds = boots_pairing::load_paired().ok().flatten();
    let bounds = Bounds::centered(None, prefs.window_size.max(&MIN_WINDOW_SIZE), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(MIN_WINDOW_SIZE),
            titlebar: Some(TitlebarOptions {
                title: Some("Boots".into()),
                // GPUI maps our Windows caption hitboxes to native system actions.
                appears_transparent: cfg!(any(target_os = "macos", target_os = "windows")),
                traffic_light_position: Some(point(px(14.), px(20.))),
            }),
            ..Default::default()
        },
        move |window, cx| {
            cx.new(|cx| {
                watch_window(window, cx);
                let mut app = BootsApp::new(prefs, creds, cx);
                app.start(cx);
                if app.screen == Screen::Main {
                    window.focus(&app.composer_field.read(cx).focus_handle(cx), cx);
                }
                app
            })
        },
    )
    .detach_and_log_err(cx);
}

/// Follows the size, focus and activation of the main window.
pub(super) fn watch_window(window: &mut Window, cx: &mut Context<BootsApp>) {
    cx.observe_window_bounds(window, |app, window, cx| {
        let dimensions = window.window_bounds().get_bounds().size;
        if app.prefs.remember_window_size(dimensions) {
            // Dropping the previous task cancels its timer during a live resize.
            app.window_size_save = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let _ = this.update(cx, |app, _| app.prefs.save());
            }));
        }
    })
    .detach();
    // Closing immediately after resizing can beat the timer.
    cx.on_release(|app, _| {
        if app.window_size_save.is_some() {
            app.prefs.save();
        }
    })
    .detach();
    cx.on_focus_lost(window, BootsApp::restore_focus).detach();
    cx.observe_window_activation(window, |app, window, cx| {
        if !window.is_window_active() {
            app.bot_menu = None;
            app.connector_drag = None;
            app.release_desktop();
            app.hide_vault_secret(cx);
        }
        cx.notify();
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if window.is_window_active() {
            sync_motion_preference(cx);
        }
    })
    .detach();
}
