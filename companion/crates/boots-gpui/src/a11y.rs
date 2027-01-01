//! Names for screen readers, and controls that also work from the keyboard.
//!
//! GPUI says nothing to a screen reader on its own, and a `div` with `on_click`
//! works only with a mouse. Give everything clickable one of these methods.

use gpui::{
    BoxShadow, Context, Div, IntoElement, Render, SharedString, Stateful, Toggled,
    Window, div, point, prelude::*, px,
};

use crate::theme;

pub use gpui::Role;

pub trait Control: Sized {
    /// Tab reaches it, Enter and Space click it, and a ring shows when it has focus.
    fn control(self, role: Role, label: impl Into<SharedString>) -> Self;

    fn button(self, label: impl Into<SharedString>) -> Self {
        self.control(Role::Button, label)
    }

    /// A button without text. Its name also appears under the mouse.
    fn icon_button(self, label: impl Into<SharedString>) -> Self;

    /// One choice of several, such as a tab.
    fn choice(self, role: Role, label: impl Into<SharedString>, selected: bool) -> Self;

    fn switch(self, label: impl Into<SharedString>, on: bool) -> Self;

    /// Text that screen readers can read but nobody can click.
    fn readable(self, role: Role, label: impl Into<SharedString>) -> Self;
}

impl Control for Stateful<Div> {
    fn control(self, role: Role, label: impl Into<SharedString>) -> Self {
        self.role(role)
            .aria_label(label)
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| s.opacity(1.).shadow(vec![ring()]))
    }

    fn icon_button(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.button(label.clone())
            .tooltip(move |_, cx| cx.new(|_| Tooltip(label.clone())).into())
    }

    fn choice(self, role: Role, label: impl Into<SharedString>, selected: bool) -> Self {
        self.control(role, label).aria_selected(selected)
    }

    fn switch(self, label: impl Into<SharedString>, on: bool) -> Self {
        self.control(Role::Switch, label)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
    }

    fn readable(self, role: Role, label: impl Into<SharedString>) -> Self {
        self.role(role).aria_label(label)
    }
}

/// Drawn inside the control, where a scrolling list cannot cut it off.
fn ring() -> BoxShadow {
    BoxShadow {
        color: theme::focus_ring(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: true,
    }
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The pointer covers the corner without this space.
        div().pt(px(14.)).pl(px(6.)).child(
            div()
                .px(px(9.))
                .py(px(4.))
                .rounded(px(8.))
                .shadow_md()
                .bg(theme::popover_bg())
                .border_1()
                .border_color(theme::border_subtle())
                .font_family("Instrument Sans")
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(theme::text_primary())
                .child(self.0.clone()),
        )
    }
}
