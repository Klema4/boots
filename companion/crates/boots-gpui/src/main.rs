mod app;
mod line_input;
mod runtime;
mod theme;
mod widgets;

use gpui_platform::application;

fn main() {
    runtime::init();
    application().run(app::init);
}