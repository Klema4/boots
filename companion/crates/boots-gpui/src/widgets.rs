use gpui::{
    ClickEvent, Entity, FontWeight, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::*, px, rgb, transparent_black,
};

use crate::line_input::LineInput;
use crate::theme;

pub fn primary_button(
    label: impl Into<SharedString>,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let label: SharedString = label.into();
    div()
        .id(format!("primary-btn-{label}"))
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .px_4()
        .py_2()
        .rounded(theme::radius_md())
        .bg(if enabled {
            theme::accent_primary()
        } else {
            theme::elevated()
        })
        .text_color(theme::text_primary())
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}

pub fn ghost_button(
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let label: SharedString = label.into();
    div()
        .id(format!("ghost-btn-{label}"))
        .px_3()
        .py(px(6.))
        .rounded(theme::radius_md())
        .text_color(theme::text_secondary())
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::hover_bg()))
        .on_click(on_click)
        .child(label)
}

pub fn icon_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    accent: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let id = id.into();
    div()
        .id(id)
        .w(px(32.))
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if accent {
            theme::accent_primary()
        } else {
            theme::elevated()
        })
        .text_color(theme::text_primary())
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .on_click(on_click)
        .child(label.into())
}

pub fn sidebar_toolbar() -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded_full()
                .bg(theme::input_bg())
                .border_1()
                .border_color(theme::border_subtle())
                .text_size(px(13.))
                .text_color(theme::text_muted())
                .child("⌕")
                .child("Search"),
        )
        .child(icon_button("new-chat", "✎", false, |_e, _w, _cx| {}))
        .child(icon_button("sidebar-menu", "▦", false, |_e, _w, _cx| {}))
}

pub fn bot_avatar(
    name: &str,
    accent: gpui::Hsla,
    size: f32,
    compact: bool,
) -> impl IntoElement {
    let initials = theme::bot_initials(name);
    let font = if compact { 11. } else { 13. };
    div()
        .flex_shrink_0()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(accent)
        .text_color(theme::text_primary())
        .text_size(px(font))
        .font_weight(FontWeight::SEMIBOLD)
        .child(initials)
}

pub fn bot_list_row(
    bot_name: String,
    preview: String,
    accent: gpui::Hsla,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(format!("bot-row-{bot_name}"))
        .w_full()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .px_2()
        .py_2()
        .rounded(theme::radius_lg())
        .bg(if selected {
            theme::selected_bg()
        } else {
            transparent_black()
        })
        .cursor_pointer()
        .hover(|style| style.bg(theme::hover_bg()))
        .on_click(on_click)
        .child(bot_avatar(&bot_name, accent, 32., false))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(bot_name),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::text_muted())
                        .child(if preview.is_empty() {
                            "Tap to chat".to_string()
                        } else {
                            preview
                        }),
                ),
        )
}

pub fn pinned_bot_circle(
    bot_name: String,
    accent: gpui::Hsla,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(format!("pinned-{bot_name}"))
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .w(px(44.))
                .h(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(if selected {
                    theme::text_primary()
                } else {
                    theme::border_subtle()
                })
                .child(bot_avatar(&bot_name, accent, 36., true)),
        )
        .child(
            div()
                .max_w(px(52.))
                .text_size(px(10.))
                .text_color(theme::text_muted())
                .child(
                    if bot_name.len() > 8 {
                        format!("{}…", &bot_name[..7])
                    } else {
                        bot_name
                    },
                ),
        )
}

pub fn chat_bubble(is_user: bool, text: String) -> impl IntoElement {
    let (bg, fg, align_end) = if is_user {
        (theme::user_bubble(), theme::user_bubble_text(), true)
    } else {
        (theme::assistant_bubble(), theme::text_primary(), false)
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .px_1()
        .when(align_end, |el| el.items_end())
        .when(!align_end, |el| el.items_start())
        .child(
            div()
                .max_w(px(560.))
                .px_4()
                .py_3()
                .rounded(theme::radius_lg())
                .bg(bg)
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(fg)
                .child(if text.is_empty() {
                    "…".to_string()
                } else {
                    text
                }),
        )
}

pub fn chat_header(
    bot_name: SharedString,
    accent: gpui::Hsla,
    on_settings: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(bot_avatar(bot_name.as_ref(), accent, 28., false))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(bot_name),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(icon_button("share", "↗", false, |_e, _w, _cx| {}))
                .child(icon_button("chat-settings", "⚙", false, on_settings)),
        )
}

pub fn send_button(
    enabled: bool,
    on_send: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id("composer-send")
        .w(px(36.))
        .h(px(36.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if enabled {
            theme::user_bubble()
        } else {
            theme::elevated()
        })
        .text_color(theme::user_bubble_text())
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .on_click(on_send)
        .child("♪")
}

pub fn composer_bar(
    input: Entity<LineInput>,
    streaming: bool,
    on_send: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .px_5()
        .pb_5()
        .pt_2()
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .pl_3()
                .pr_2()
                .py_1()
                .min_h(px(48.))
                .rounded_full()
                .bg(theme::composer_bar_bg())
                .border_1()
                .border_color(theme::border_subtle())
                .child(icon_button("attach", "+", false, |_e, _w, _cx| {}))
                .child(div().flex_1().min_w(px(0.)).child(input))
                .child(
                    div()
                        .text_size(px(18.))
                        .text_color(theme::text_muted())
                        .px_2()
                        .child("🎤"),
                )
                .child(send_button(!streaming, on_send)),
        )
}

pub fn rail_header() -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(18.))
                .text_color(theme::text_secondary())
                .child("⚙"),
        )
        .child(
            div()
                .text_size(px(16.))
                .text_color(theme::text_muted())
                .cursor_pointer()
                .child("✕"),
        )
}

pub fn activity_row(label: impl Into<SharedString>) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .py_2()
        .child(
            div()
                .text_size(px(14.))
                .text_color(gpui::Hsla::from(rgb(0xa855f7)))
                .child("⑂"),
        )
        .child(
            div()
                .flex_1()
                .text_size(px(13.))
                .text_color(theme::text_secondary())
                .child(label.into()),
        )
}

pub fn profile_footer() -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_3()
        .border_t_1()
        .border_color(theme::border_subtle())
        .child(
            div()
                .w(px(32.))
                .h(px(32.))
                .rounded_full()
                .bg(theme::elevated())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(theme::text_primary())
                .child("AK"),
        )
        .child(
            div()
                .flex_1()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_primary())
                .child("You"),
        )
        .child(
            div()
                .text_color(theme::text_muted())
                .child("▦"),
        )
}

fn rail_tab(
    id: &'static str,
    label: &'static str,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .py_2()
        .rounded(theme::radius_md())
        .bg(if selected {
            theme::elevated()
        } else {
            transparent_black()
        })
        .text_size(px(13.))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if selected {
            theme::text_primary()
        } else {
            theme::text_muted()
        })
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}

pub fn rail_tabs(
    activity_selected: bool,
    on_activity: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_library: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(theme::radius_lg())
        .bg(theme::input_bg())
        .child(rail_tab(
            "rail-activity",
            "Activity",
            activity_selected,
            on_activity,
        ))
        .child(rail_tab(
            "rail-library",
            "Library",
            !activity_selected,
            on_library,
        ))
}