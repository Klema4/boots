//! Starts the desktop app.

// Without this, a release on Windows opens a console window too.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod a11y;
mod app;
mod auth_ui;
mod avatars;
mod connectors_ui;
mod scrollbar;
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
#[cfg(not(bundled_tabler))]
use tabler_gpui::TablerAssetSource;

#[cfg(bundled_tabler)]
struct TablerAssetSource;

#[cfg(bundled_tabler)]
impl gpui::AssetSource for TablerAssetSource {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        static ICONS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/icons.rs"));
        if let Some(file) = path.strip_prefix("tabler-icon://tabler/") {
            let name = file.split('?').next().unwrap();
            if let Ok(index) = ICONS.binary_search_by_key(&name, |(key, _)| *key) {
                return Ok(Some(std::borrow::Cow::Borrowed(ICONS[index].1)));
            }
        }
        tabler_gpui::TablerAssetSource.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        tabler_gpui::TablerAssetSource.list(path)
    }
}

fn main() {
    runtime::init();
    let app = application().with_assets(TablerAssetSource);
    app.on_reopen(app::reopen);
    app.run(app::init);
}
