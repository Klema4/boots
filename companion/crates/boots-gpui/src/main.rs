mod app;
mod line_input;
mod theme;
mod widgets;

use gpui_platform::application;

fn main() {
    application().run(app::init);
}