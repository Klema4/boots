mod app;
mod theme;

use gpui_platform::application;

fn main() {
    application().run(app::init);
}