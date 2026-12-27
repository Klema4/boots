// Without this, a release on Windows opens a console window too.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod avatars;
mod connectors_ui;
mod discord_ui;
mod icons;
mod line_input;
mod members_ui;
mod memory_ui;
mod motion;
mod overlays;
mod phone_ui;
mod prefs;
mod providers;
mod providers_ui;
mod questions_ui;
mod routines_ui;
mod runner_ui;
mod runtime;
mod theme;
mod vault_ui;
mod widgets;

use gpui_platform::application;
use tabler_gpui::TablerAssetSource;

fn main() {
    runtime::init();
    application()
        .with_assets(TablerAssetSource)
        .run(app::init);
}