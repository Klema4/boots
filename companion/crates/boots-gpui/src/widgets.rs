use gpui::{
    ClickEvent, FocusHandle, IntoElement, KeyDownEvent, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, prelude::*,
};

pub fn handle_line_key(event: &KeyDownEvent, text: &mut String) {
    if event.keystroke.key == "backspace" {
        text.pop();
        return;
    }
    if let Some(ch) = &event.keystroke.key_char {
        if ch == "\n" || ch == "\r" {
            return;
        }
        text.push_str(ch);
    }
}

pub fn line_input(
    label: impl Into<gpui::SharedString>,
    text: String,
    focus: &FocusHandle,
    window: &Window,
    on_key: impl Fn(&KeyDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let focused = focus.is_focused(window);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .text_color(super::theme::on_surface())
                .child(label.into()),
        )
        .child(
            div()
                .track_focus(focus)
                .on_key_down(on_key)
                .p_2()
                .rounded_md()
                .bg(super::theme::surface())
                .border_1()
                .border_color(if focused {
                    super::theme::accent()
                } else {
                    super::theme::muted()
                })
                .text_color(super::theme::on_surface())
                .child(if text.is_empty() {
                    " ".to_string()
                } else {
                    text
                }),
        )
}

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