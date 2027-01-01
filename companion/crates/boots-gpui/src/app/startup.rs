//! Fonts, shortcuts, menus and the main window.

use super::*;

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
    #[cfg(any(target_os = "macos", windows))]
    sync_motion_preference(cx);
    line_input::register_line_input_bindings(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-q", Quit, None),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("alt-f4", Quit, None),
        KeyBinding::new(line_input::main_key!("b"), ToggleSidebar, None),
        KeyBinding::new("tab", FormTab, None),
        KeyBinding::new("shift-tab", FormTabPrev, None),
        KeyBinding::new("enter", SendMessage, Some("ComposerInput")),
        KeyBinding::new(line_input::main_key!("enter"), SendMessageCmd, Some("ComposerInput")),
        KeyBinding::new("enter", PairSubmit, Some("PairingInput")),
        KeyBinding::new("escape", CancelOverlay, None),
    ]);
    #[cfg(target_os = "macos")]
    cx.set_menus([
        gpui::Menu::new("Boots").items([gpui::MenuItem::action("Quit Boots", Quit)]),
        gpui::Menu::new("View").items([gpui::MenuItem::action("Toggle Sidebar", ToggleSidebar)]),
    ]);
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
            bind_sidebar(gpui::WindowHandle::new(window.window_handle().window_id()), cx);
            cx.new(|cx: &mut Context<BootsApp>| {
                cx.observe_window_bounds(window, |app, window, cx| {
                    let dimensions = window.window_bounds().get_bounds().size;
                    if app.prefs.remember_window_size(dimensions) {
                        // Dropping the previous task cancels its timer during a live resize.
                        app.window_size_save = Some(cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(250))
                                .await;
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
                cx.observe_window_activation(window, |app, window, cx| {
                    if !window.is_window_active() {
                        app.bot_menu = None;
                        app.connector_drag = None;
                        app.release_desktop();
                        app.hide_vault_secret(cx);
                    }
                    cx.notify();
                    #[cfg(any(target_os = "macos", windows))]
                    if window.is_window_active() {
                        sync_motion_preference(cx);
                    }
                })
                .detach();
                let mut app = BootsApp::new(prefs, creds, cx);
                app.start(cx);
                app
            })
        },
    )
    .detach_and_log_err(cx);
}

// Keep the shortcut and menu usable even when no field has keyboard focus.
fn bind_sidebar(window: gpui::WindowHandle<BootsApp>, cx: &mut App) {
    cx.on_action(move |_: &ToggleSidebar, cx| {
        cx.defer(move |cx| {
            let _ = window.update(cx, BootsApp::toggle_sidebar);
        });
    });
}
