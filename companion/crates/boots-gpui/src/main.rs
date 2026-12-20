mod app;
mod avatars;
mod connectors_ui;
mod icons;
mod line_input;
mod overlays;
mod prefs;
mod runtime;
mod theme;
mod widgets;

use gpui_platform::application;
use tabler_gpui::TablerAssetSource;

fn main() {
    runtime::init();
    application()
        .with_assets(TablerAssetSource)
        .run(app::init);
}