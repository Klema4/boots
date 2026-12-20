use gpui::{
    ClickEvent, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div,
    prelude::*,
};

pub fn button(
    label: impl Into<gpui::SharedString>,
    accent: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let bg = if accent {
        super::theme::accent()
    } else {
        super::theme::surface()
    };
    let label: gpui::SharedString = label.into();
    div()
        .id(label.clone())
        .px_3()
        .py_2()
        .rounded_md()
        .bg(bg)
        .text_color(super::theme::on_surface())
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}