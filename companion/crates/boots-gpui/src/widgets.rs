use std::sync::Arc;
use std::time::Duration;

use boots_client::SessionSummary;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, CursorStyle, Entity, FontWeight, Hsla, Image,
    IntoElement, MouseButton, MouseDownEvent, ObjectFit, ParentElement, SharedString,
    SpringAnimation, SpringConfig, StatefulInteractiveElement, Styled, Window, WindowControlArea,
    div, ease_out_quint, img, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba,
    transparent_black,
};

use crate::avatars::{Avatar, AvatarMotion, BOT_COLOR_SWATCHES, BlobShape};
use crate::connectors_ui::ToolActivity;
use crate::icons;
use crate::line_input::LineInput;
use crate::prefs::SavedPrompt;
use crate::theme;

// ---------------------------------------------------------------------------
// Gradient scroll fades
// ---------------------------------------------------------------------------

pub fn fade_top(color: Hsla, height: f32) -> impl IntoElement {
    div().w_full().h(px(height)).bg(linear_gradient(
        180.,
        linear_color_stop(color, 0.0),
        linear_color_stop(color.opacity(0.0), 1.0),
    ))
}

pub fn fade_bottom(color: Hsla, height: f32) -> impl IntoElement {
    div().w_full().h(px(height)).bg(linear_gradient(
        0.,
        linear_color_stop(color, 0.0),
        linear_color_stop(color.opacity(0.0), 1.0),
    ))
}

// ---------------------------------------------------------------------------
// Resizable divider handle
// ---------------------------------------------------------------------------

pub fn resize_handle(
    id: &'static str,
    dragging: bool,
    accent: Hsla,
    on_mouse_down: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
    on_double_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .group(id)
        .relative()
        .flex_shrink_0()
        .w(px(7.))
        .h_full()
        .mx(px(-3.))
        .cursor(CursorStyle::ResizeLeftRight)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, on_mouse_down)
        .on_click(move |ev, w, cx| {
            if ev.click_count() == 2 {
                on_double_click(ev, w, cx);
            }
        })
        .child(
            div()
                .w(px(if dragging { 2. } else { 1. }))
                .h_full()
                .bg(if dragging {
                    accent.opacity(0.8)
                } else {
                    theme::divider()
                })
                .when(!dragging, |el| {
                    el.group_hover(id, |s| s.w(px(2.)).bg(rgb(0x404040)))
                }),
        )
}

// ---------------------------------------------------------------------------
// Buttons & switches
// ---------------------------------------------------------------------------

pub fn primary_button(
    label: impl Into<SharedString>,
    accent: Hsla,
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
        .py(px(10.))
        .rounded_full()
        .bg(if enabled {
            theme::accent_surface(accent)
        } else {
            theme::elevated()
        })
        .text_color(if enabled {
            theme::user_bubble_text()
        } else {
            theme::text_muted()
        })
        .text_size(px(theme::LABEL))
        .font_weight(FontWeight::MEDIUM)
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(theme::accent_button(accent)))
                .on_click(on_click)
        })
        .child(label)
}

pub fn compact_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    accent: Option<Hsla>,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let (bg, fg): (Hsla, Hsla) = if !enabled {
        (theme::elevated(), theme::text_muted())
    } else if let Some(a) = accent {
        (theme::accent_surface(a), theme::user_bubble_text())
    } else {
        (theme::elevated(), theme::text_primary())
    };
    div()
        .id(id.into())
        .flex_shrink_0()
        .px(px(14.))
        .py(px(6.))
        .rounded_full()
        .bg(bg)
        .text_size(px(theme::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .text_center()
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| {
                    if let Some(a) = accent {
                        s.bg(theme::accent_button(a))
                    } else {
                        s.bg(theme::hover_strong())
                    }
                })
                .on_click(on_click)
        })
        .child(label.into())
}

pub fn danger_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex_shrink_0()
        .px(px(14.))
        .py(px(6.))
        .rounded_full()
        .bg(theme::danger_bg())
        .text_size(px(theme::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::danger_text())
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x542828)))
        .on_click(on_click)
        .child(label.into())
}

pub fn circle_button(
    id: impl Into<SharedString>,
    icon: icons::IconName,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex_shrink_0()
        .size(px(theme::TOOL_BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if active {
            theme::hover_strong()
        } else {
            theme::surface_card()
        })
        .border_1()
        .border_color(if active {
            theme::border_subtle()
        } else {
            theme::border_card()
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(theme::surface_card_hover())
                .border_color(theme::border_subtle())
        })
        .on_click(on_click)
        .child(icons::icon(
            icon,
            theme::TOOL_ICON,
            if active {
                theme::text_primary()
            } else {
                theme::control_icon()
            },
        ))
}

pub fn toggle_switch(
    id: impl Into<SharedString>,
    enabled: bool,
    accent: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let spring_id = SharedString::from(format!("{id}-thumb-spring"));
    let track_bg = if enabled {
        theme::accent_surface(accent)
    } else {
        theme::switch_off_bg()
    };
    let target_x = if enabled { 16.0_f32 } else { 0.0_f32 };

    div()
        .id(id)
        .relative()
        .flex_shrink_0()
        .w(px(40.))
        .h(px(24.))
        .rounded_full()
        .bg(track_bg)
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(2.))
                .w(px(20.))
                .h(px(20.))
                .rounded_full()
                .bg(theme::thumb_white())
                .with_spring(
                    spring_id,
                    SpringAnimation::new(SpringConfig::new(420.0, 32.0, 1.0)).to(target_x),
                    |el, offset| el.left(px(2. + offset)),
                ),
        )
}

// ---------------------------------------------------------------------------
// Left sidebar
// ---------------------------------------------------------------------------

pub fn sidebar_top_bar(
    search_open: bool,
    on_search: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_create_bot: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(theme::TOOLBAR_HEIGHT))
        .flex_shrink_0()
        .pl(px(74.))
        .pr(px(theme::GUTTER))
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(10.))
        .window_control_area(WindowControlArea::Drag)
        .child(circle_button(
            "sidebar-search-toggle",
            icons::IconName::Search,
            search_open,
            on_search,
        ))
        .child(circle_button(
            "sidebar-create-bot",
            icons::IconName::Plus,
            false,
            on_create_bot,
        ))
}

pub fn sidebar_search_input(
    input: Entity<LineInput>,
    on_clear: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div().px(px(12.)).pb(px(8.)).child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .pl(px(10.))
            .pr(px(6.))
            .rounded_full()
            .bg(theme::input_bg())
            .border_1()
            .border_color(theme::border_subtle())
            .child(icons::icon(icons::IconName::Search, 17., theme::text_muted()))
            .child(div().flex_1().min_w(px(0.)).child(input))
            .child(
                div()
                    .id("search-clear")
                    .w(px(22.))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover_strong()))
                    .on_click(on_clear)
                    .child(icons::icon(icons::IconName::X, 16., theme::text_muted())),
            ),
    )
}

pub fn pinned_bot_tile(
    bot_id: String,
    bot_name: String,
    width: f32,
    shape: BlobShape,
    accent: Hsla,
    selected: bool,
    show_active_dot: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_hover: impl Fn(&bool, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let avatar_size = (width - 6.).min(60.);
    div()
        .id(format!("pinned-{bot_id}"))
        .flex_shrink_0()
        .w(px(width))
        .py(px(6.))
        .rounded(theme::radius_lg())
        .hover(|s| s.bg(theme::selected_bg()))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .on_hover(on_hover)
        .on_click(on_click)
        .child(
            div()
                .relative()
                .size(px(avatar_size))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .child(Avatar::new(
                    shape,
                    accent,
                    avatar_size,
                    if selected {
                        AvatarMotion::Idle
                    } else {
                        AvatarMotion::Nearby(220.)
                    },
                ))
                .when(show_active_dot, |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(0.))
                            .right(px(0.))
                            .w(px(14.))
                            .h(px(14.))
                            .rounded_full()
                            .bg(theme::unread_blue())
                            .border_2()
                            .border_color(theme::sidebar_bg()),
                    )
                }),
        )
        .child(
            div().w_full().flex().justify_center().child(
                div()
                    .max_w(px(width - 10.))
                    .truncate()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(theme::text_primary())
                    .child(bot_name),
            ),
        )
}

/// Preview anchored to the hovered tile.
pub fn pinned_hover_popover(
    name: String,
    shape: BlobShape,
    accent: Hsla,
    preview: String,
    left: f32,
    top: f32,
) -> impl IntoElement {
    div()
        .absolute()
        .top(px(top))
        .left(px(left))
        .w(px(260.))
        .p(px(10.))
        .shadow_lg()
        .rounded(px(14.))
        .bg(theme::popover_bg())
        .border_1()
        .border_color(theme::composer_border())
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(7.))
                .child(Avatar::new(shape, accent, 16., AvatarMotion::Static))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(name),
                ),
        )
        .child(
            div()
                .text_size(px(theme::CAPTION))
                .line_clamp(2)
                .line_height(px(17.))
                .text_color(theme::text_secondary())
                .child(if preview.is_empty() {
                    "Open chat".to_string()
                } else {
                    theme::truncate_preview(&preview, 96)
                }),
        )
        .with_animation(
            "pinned-popover-in",
            Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
            move |el, delta| el.opacity(delta).top(px(top - 6. * (1. - delta))),
        )
}

pub fn sidebar_section_label(label: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(8.))
        .pt(px(14.))
        .pb(px(8.))
        .text_size(px(theme::CAPTION))
        .line_height(px(18.))
        .flex_shrink_0()
        .text_color(theme::text_secondary())
        .child(label.into())
}

pub fn bot_list_row(
    bot_id: String,
    bot_name: String,
    preview: String,
    shape: BlobShape,
    accent: Hsla,
    selected: bool,
    pinned: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_toggle_pin: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let row_group = format!("bot-row-grp-{bot_id}");
    div()
        .id(format!("bot-row-{bot_id}"))
        .group(row_group.clone())
        .relative()
        .flex_shrink_0()
        .h(px(theme::ROW_HEIGHT))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .px(px(8.))
        .rounded(theme::radius_lg())
        .bg(if selected {
            theme::selected_bg()
        } else {
            transparent_black()
        })
        .cursor_pointer()
        .when(!selected, |el| {
            el.hover(|style| style.bg(theme::hover_bg()))
        })
        .on_click(on_click)
        .child(Avatar::new(
            shape,
            accent,
            36.,
            if selected {
                AvatarMotion::Idle
            } else {
                AvatarMotion::Nearby(220.)
            },
        ))
        .child(
            div()
                .flex_1()
                .when(pinned, |el| el.pr(px(28.)))
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(theme::LABEL))
                        .line_height(px(19.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(bot_name),
                )
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(theme::CAPTION))
                        .line_height(px(18.))
                        .text_color(theme::text_secondary())
                        .child(if preview.is_empty() {
                            "No messages yet".to_string()
                        } else {
                            preview
                        }),
                ),
        )
        .child(
            div()
                .id(format!("pin-btn-{bot_id}"))
                .absolute()
                .right(px(6.))
                .top(px(15.))
                .bg(if selected {
                    theme::selected_bg()
                } else {
                    theme::hover_bg()
                })
                .w(px(24.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .when(!pinned, |el| {
                    el.opacity(0.0).group_hover(row_group, |s| s.opacity(1.0))
                })
                .hover(|s| s.bg(theme::hover_strong()))
                .on_click(move |ev, w, cx| {
                    cx.stop_propagation();
                    on_toggle_pin(ev, w, cx)
                })
                .child(icons::icon(
                    icons::IconName::Pin,
                    16.,
                    if pinned {
                        accent
                    } else {
                        theme::text_secondary()
                    },
                )),
        )
}

pub fn profile_footer(
    initials: String,
    display_name: String,
    menu_open: bool,
    on_profile_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_models_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .pl(px(8.))
        .pr(px(theme::GUTTER))
        .pt(px(4.))
        .pb(px(10.))
        .flex_shrink_0()
        .bg(theme::sidebar_bg())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .id("footer-profile-btn")
                .flex_1()
                .min_w(px(0.))
                .px(px(8.))
                .py(px(4.))
                .rounded(theme::radius_md())
                .bg(if menu_open {
                    theme::selected_bg()
                } else {
                    transparent_black()
                })
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover_bg()))
                .on_click(on_profile_click)
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded_full()
                        .bg(theme::elevated())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(initials),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(theme::LABEL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(display_name),
                ),
        )
        .child(circle_button(
            "footer-models-grid",
            icons::IconName::LayoutGrid,
            false,
            on_models_click,
        ))
}

fn popover_menu_item(
    id: &'static str,
    icon: icons::IconName,
    label: &'static str,
    danger: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .px(px(10.))
        .h(px(34.))
        .flex_shrink_0()
        .rounded(theme::radius_md())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .hover(|s| {
            s.bg(if danger {
                theme::danger_bg()
            } else {
                theme::hover_strong()
            })
        })
        .on_click(on_click)
        .child(icons::icon(
            icon,
            17.,
            if danger {
                theme::danger_text()
            } else {
                theme::text_secondary()
            },
        ))
        .child(
            div()
                .flex_1()
                .text_size(px(theme::LABEL))
                .text_color(if danger {
                    theme::danger_text()
                } else {
                    theme::text_primary()
                })
                .child(label),
        )
}

/// Floating profile menu anchored above the footer.
pub fn profile_popover_menu(
    sidebar_width: f32,
    server_host: String,
    bot_count: usize,
    session_count: usize,
    on_settings: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_create_bot: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_reload: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_sign_out: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id("profile-popover")
        .absolute()
        .bottom(px(58.))
        .left(px(12.))
        .w(px(sidebar_width - 24.))
        .shadow_lg()
        .occlude()
        .p(px(6.))
        .rounded(px(16.))
        .bg(theme::popover_bg())
        .border_1()
        .border_color(theme::composer_border())
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .px(px(11.))
                .py(px(8.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .child(icons::icon(icons::IconName::Gauge, 17., theme::text_muted()))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme::text_secondary())
                                .child(format!("{bot_count} bots · {session_count} chats")),
                        ),
                ),
        )
        .child(
            div()
                .px(px(11.))
                .pb(px(6.))
                .text_size(px(12.))
                .text_color(theme::text_muted())
                .truncate()
                .child(server_host),
        )
        .child(
            div()
                .h(px(1.))
                .mx(px(6.))
                .my(px(2.))
                .bg(theme::border_subtle()),
        )
        .child(popover_menu_item(
            "pm-settings",
            icons::IconName::Settings,
            "Settings",
            false,
            on_settings,
        ))
        .child(popover_menu_item(
            "pm-create-bot",
            icons::IconName::Plus,
            "Create new bot",
            false,
            on_create_bot,
        ))
        .child(popover_menu_item(
            "pm-reload",
            icons::IconName::Refresh,
            "Refresh",
            false,
            on_reload,
        ))
        .child(
            div()
                .h(px(1.))
                .mx(px(6.))
                .my(px(2.))
                .bg(theme::border_subtle()),
        )
        .child(popover_menu_item(
            "pm-sign-out",
            icons::IconName::Logout,
            "Sign out",
            true,
            on_sign_out,
        ))
        .with_animation(
            "profile-menu-in",
            Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
            |el, delta| el.opacity(delta).bottom(px(58. - 8. * (1. - delta))),
        )
}

// ---------------------------------------------------------------------------
// Center chat pane
// ---------------------------------------------------------------------------

pub fn floating_chat_header(
    bot_name: SharedString,
    shape: BlobShape,
    accent: Hsla,
    streaming: bool,
    rail_open: bool,
    on_bot_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_new_chat: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_share: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_toggle_rail: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .child(fade_top(theme::chat_bg(), 78.))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(theme::TOOLBAR_HEIGHT))
                .px(px(12.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .w(px(if rail_open { 36. } else { 80. }))
                        .flex_shrink_0()
                        .flex()
                        .child(circle_button(
                            "header-new-chat",
                            icons::IconName::MessagePlus,
                            false,
                            on_new_chat,
                        )),
                )
                .child(
                    div()
                        .id("floating-bot-pill")
                        .min_w(px(0.))
                        .mx(px(8.))
                        .h(px(40.))
                        .shadow_md()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .pl(px(8.))
                        .pr(px(14.))
                        .rounded_full()
                        .bg(theme::surface_card())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .cursor_pointer()
                        .hover(|s| {
                            s.bg(theme::surface_card_hover())
                                .border_color(theme::border_subtle())
                        })
                        .on_click(on_bot_click)
                        .child(Avatar::new(
                            shape,
                            accent,
                            24.,
                            if streaming {
                                AvatarMotion::Active
                            } else {
                                AvatarMotion::Idle
                            },
                        ))
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(theme::LABEL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_primary())
                                .child(bot_name),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .flex_shrink_0()
                        .child(circle_button(
                            "header-share",
                            icons::IconName::Share,
                            false,
                            on_share,
                        ))
                        .when(!rail_open, |el| {
                            el.child(circle_button(
                                "header-open-rail",
                                icons::IconName::LayoutSidebarRight,
                                false,
                                on_toggle_rail,
                            ))
                        }),
                ),
        )
}

pub fn context_divider(shape: BlobShape, accent: Hsla, label: String) -> impl IntoElement {
    div()
        .w_full()
        .flex_shrink_0()
        .py(px(4.))
        .px(px(24.))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme::text_muted())
                .child("Session"),
        )
        .child(Avatar::new(shape, accent, 14., AvatarMotion::Static))
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(theme::text_secondary())
                .child(label),
        )
}

pub fn typing_indicator(_accent: Hsla) -> impl IntoElement {
    let dot = |idx: usize, phase: f32| {
        div()
            .w(px(5.))
            .h(px(5.))
            .rounded_full()
            .bg(theme::text_secondary())
            .with_animation(
                format!("typing-dot-{idx}"),
                Animation::new(Duration::from_millis(1400)).repeat(),
                move |el, t| {
                    let wave = ((t + phase) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                    el.opacity(0.22 + wave * 0.62)
                },
            )
    };
    div()
        .h(px(16.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.))
        .child(dot(0, 0.0))
        .child(dot(1, 0.30))
        .child(dot(2, 0.60))
}

fn is_pr_token(word: &str) -> Option<(String, String)> {
    let clean = word.trim_start_matches(['(', '[']);
    if !clean.starts_with('#') {
        return None;
    }
    let digits_end = clean[1..]
        .find(|c: char| !c.is_ascii_digit())
        .map(|i| i + 1)
        .unwrap_or(clean.len());
    if digits_end <= 1 {
        return None;
    }
    Some((
        clean[..digits_end].to_string(),
        clean[digits_end..].to_string(),
    ))
}

enum InlineSpan {
    Text(String),
    Code(String, String),
    Bold(String),
}

fn parse_inline_spans(line: &str) -> Vec<InlineSpan> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut buf = String::new();

    let flush = |buf: &mut String, out: &mut Vec<InlineSpan>| {
        if !buf.is_empty() {
            out.push(InlineSpan::Text(std::mem::take(buf)));
        }
    };

    while i < chars.len() {
        if chars[i] == '`' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '`') {
                flush(&mut buf, &mut out);
                let code: String = chars[i + 1..i + 1 + end].iter().collect();
                i = i + 1 + end + 1;
                let mut tail = String::new();
                while i < chars.len()
                    && matches!(chars[i], '.' | ',' | ';' | ':' | ')' | ']' | '?' | '!')
                {
                    tail.push(chars[i]);
                    i += 1;
                }
                out.push(InlineSpan::Code(code, tail));
                continue;
            }
        }
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let start = i + 2;
            let mut found = None;
            let mut j = start;
            while j + 1 < chars.len() {
                if chars[j] == '*' && chars[j + 1] == '*' {
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                flush(&mut buf, &mut out);
                out.push(InlineSpan::Bold(chars[start..end].iter().collect()));
                i = end + 2;
                continue;
            }
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut buf, &mut out);
    out
}

fn render_prose_line(line: &str, text_color: Hsla) -> AnyElement {
    if !line.contains('`') && !line.contains("**") && !line.contains('#') {
        return div()
            .w_full()
            .text_size(px(theme::CHAT_TEXT))
            .line_height(px(theme::CHAT_LINE))
            .text_color(text_color)
            .child(line.to_string())
            .into_any_element();
    }

    let line_lower = line.to_lowercase();
    let mut nodes: Vec<AnyElement> = Vec::new();

    for span in parse_inline_spans(line) {
        match span {
            InlineSpan::Code(code, tail) => {
                let chip = div()
                    .min_w(px(0.))
                    .max_w(gpui::relative(1.))
                    .px(px(4.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .bg(theme::code_chip_bg())
                    .font_family("Menlo")
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(theme::code_chip_text())
                    .child(code);
                if tail.is_empty() {
                    nodes.push(chip.into_any_element());
                } else {
                    nodes.push(
                        div()
                            .min_w(px(0.))
                            .max_w(gpui::relative(1.))
                            .flex()
                            .flex_row()
                            .items_end()
                            .child(chip)
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(theme::CHAT_TEXT))
                                    .text_color(text_color)
                                    .child(tail),
                            )
                            .into_any_element(),
                    );
                }
            }
            InlineSpan::Bold(bold) => {
                nodes.push(
                    div()
                        .min_w(px(0.))
                        .max_w(gpui::relative(1.))
                        .text_size(px(theme::CHAT_TEXT))
                        .line_height(px(theme::CHAT_LINE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(bold)
                        .into_any_element(),
                );
            }
            InlineSpan::Text(seg) => {
                for word in seg.split_whitespace() {
                    if let Some((num, tail)) = is_pr_token(word) {
                        let leading = if word.starts_with('(') {
                            "("
                        } else if word.starts_with('[') {
                            "["
                        } else {
                            ""
                        };
                        let local_open = line_lower
                            .find(&num.to_lowercase())
                            .map(|pos| {
                                let mut start = pos.saturating_sub(24);
                                while start > 0 && !line_lower.is_char_boundary(start) {
                                    start -= 1;
                                }
                                let ctx = &line_lower[start..pos];
                                ctx.contains("open") || ctx.contains("otevř")
                            })
                            .unwrap_or(false);
                        let (pr_icon, pr_color) = if local_open {
                            (icons::IconName::GitPullRequest, theme::pr_open_green())
                        } else {
                            (icons::IconName::GitMerge, theme::pr_merged_purple())
                        };
                        nodes.push(
                            div()
                                .min_w(px(0.))
                                .max_w(gpui::relative(1.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(2.))
                                .when(!leading.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .min_w(px(0.))
                                            .max_w(gpui::relative(1.))
                                            .text_size(px(theme::CHAT_TEXT))
                                            .text_color(text_color)
                                            .child(leading),
                                    )
                                })
                                .child(icons::icon(pr_icon, 16., pr_color))
                                .child(
                                    div()
                                        .min_w(px(0.))
                                        .max_w(gpui::relative(1.))
                                        .text_size(px(theme::CHAT_TEXT))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text_primary())
                                        .child(num),
                                )
                                .when(!tail.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .min_w(px(0.))
                                            .max_w(gpui::relative(1.))
                                            .text_size(px(theme::CHAT_TEXT))
                                            .text_color(text_color)
                                            .child(tail),
                                    )
                                })
                                .into_any_element(),
                        );
                    } else {
                        nodes.push(
                            div()
                                .min_w(px(0.))
                                .max_w(gpui::relative(1.))
                                .text_size(px(theme::CHAT_TEXT))
                                .line_height(px(theme::CHAT_LINE))
                                .text_color(text_color)
                                .child(word.to_string())
                                .into_any_element(),
                        );
                    }
                }
            }
        }
    }

    div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x(px(4.))
        .gap_y(px(0.))
        .line_height(px(theme::CHAT_LINE))
        .children(nodes)
        .into_any_element()
}

fn render_assistant_content(text: &str, accent: Hsla) -> AnyElement {
    if text.is_empty() {
        return typing_indicator(accent).into_any_element();
    }

    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut in_code = false;
    let mut code_lines: Vec<&str> = Vec::new();

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_code {
                blocks.push(
                    div()
                        .w_full()
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(theme::radius_md())
                        .bg(theme::code_block_bg())
                        .border_1()
                        .border_color(theme::border_card())
                        .font_family("Menlo")
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(theme::code_chip_text())
                        .child(code_lines.join("\n"))
                        .into_any_element(),
                );
                code_lines.clear();
                in_code = false;
            } else {
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_lines.push(line);
        } else if line.trim().is_empty() {
            blocks.push(div().h(px(8.)).into_any_element());
        } else {
            blocks.push(render_prose_line(line, theme::text_primary()));
        }
    }

    if in_code && !code_lines.is_empty() {
        blocks.push(
            div()
                .w_full()
                .px(px(12.))
                .py(px(10.))
                .rounded(theme::radius_md())
                .bg(theme::code_block_bg())
                .border_1()
                .border_color(theme::border_card())
                .font_family("Menlo")
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(theme::code_chip_text())
                .child(code_lines.join("\n"))
                .into_any_element(),
        );
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.))
        .children(blocks)
        .into_any_element()
}

pub const QUICK_REACTIONS: [&str; 5] = ["👍", "❤️", "👎", "😂", "🎉"];

#[derive(Clone)]
pub enum AttachmentKind {
    Text {
        content: String,
    },
    Image {
        mime_type: String,
        data_base64: String,
        preview: Arc<Image>,
    },
}

#[derive(Clone)]
pub struct AttachedFile {
    pub name: String,
    pub kind: AttachmentKind,
}

#[derive(Clone)]
pub struct ChatImage {
    pub preview: Arc<Image>,
}

const MESSAGE_ACTION_SIZE: f32 = 26.;
const MESSAGE_ACTION_GAP: f32 = 6.;

fn message_action(
    id: String,
    icon: icons::IconName,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(MESSAGE_ACTION_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(active, |s| s.bg(theme::hover_strong()))
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover_strong()))
        .on_click(on_click)
        .child(icons::icon(
            icon,
            17.,
            if active {
                theme::text_primary()
            } else {
                theme::text_secondary()
            },
        ))
}

pub struct MessageRow<'a> {
    pub idx: usize,
    pub available_width: f32,
    pub is_user: bool,
    pub text: String,
    pub images: &'a [ChatImage],
    pub reactions: &'a [String],
    pub tool_calls: &'a [ToolActivity],
    pub accent: Hsla,
    pub grouped_with_prev: bool,
    pub grouped_with_next: bool,
    pub show_actions: bool,
    pub compact: bool,
    pub react_menu_open: bool,
    pub more_menu_open: bool,
    pub speaking_this: bool,
}

pub fn chat_message_row(
    row: MessageRow<'_>,
    on_toggle_react_menu: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_pick_reaction: impl Fn(&'static str, &mut Window, &mut gpui::App) + 'static + Clone,
    on_reply: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_toggle_more: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_copy: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_copy_id: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_speak: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let MessageRow {
        idx,
        available_width,
        is_user,
        text,
        images,
        reactions,
        tool_calls,
        accent,
        grouped_with_prev,
        grouped_with_next,
        show_actions,
        compact,
        react_menu_open,
        more_menu_open,
        speaking_this,
    } = row;
    // Leave room for all three action buttons, even at minimum window width.
    let max_bubble = (available_width * 0.8)
        .min(available_width - 3. * MESSAGE_ACTION_SIZE - MESSAGE_ACTION_GAP)
        .min(640.)
        .floor();
    let top_gap = if grouped_with_prev {
        px(if compact { 2. } else { 4. })
    } else {
        px(if compact { 8. } else { 16. })
    };
    let pad_y = px(if compact { 5. } else { 8. });
    let reactions_row = (!reactions.is_empty()).then(|| {
        div()
            .pt(px(4.))
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(4.))
            .children(reactions.iter().enumerate().map(|(ri, em)| {
                let emoji_owned = em.clone();
                let found_static = QUICK_REACTIONS.iter().copied().find(|&q| q == emoji_owned);
                let cb = on_pick_reaction.clone();
                div()
                    .id(format!("msg-{idx}-rx-{ri}"))
                    .px(px(7.))
                    .py(px(2.))
                    .rounded_full()
                    .bg(rgb(0x232323))
                    .border_1()
                    .border_color(rgba(0xffffff16))
                    .text_size(px(12.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x2e2e2e)))
                    .when_some(found_static, |el, q| {
                        el.on_click(move |_, w, cx| cb(q, w, cx))
                    })
                    .child(emoji_owned)
            }))
    });

    if is_user {
        let hide_placeholder = !images.is_empty() && text.trim() == "[Image]";
        return div()
            .w_full()
            .flex_shrink_0()
            .pt(top_gap)
            .flex()
            .flex_col()
            .items_end()
            .gap(px(6.))
            .when(!images.is_empty(), |el| {
                el.child(
                    div()
                        .max_w(px(max_bubble))
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_end()
                        .gap(px(6.))
                        .children(images.iter().map(|ci| {
                            div()
                                .rounded(px(14.))
                                .overflow_hidden()
                                .border_1()
                                .border_color(theme::border_subtle())
                                .bg(theme::surface_recessed())
                                .child(
                                    img(ci.preview.clone())
                                        .max_w(px(260.))
                                        .max_h(px(220.))
                                        .object_fit(ObjectFit::Contain),
                                )
                        })),
                )
            })
            .when(!hide_placeholder, |el| {
                el.child(
                    div()
                        .max_w(px(max_bubble))
                        .px(px(14.))
                        .py(pad_y)
                        .rounded(theme::radius_user_bubble())
                        .bg(theme::accent_surface(accent))
                        .text_size(px(theme::CHAT_TEXT))
                        .line_height(px(theme::CHAT_LINE))
                        .text_color(theme::user_bubble_text())
                        .child(text),
                )
            })
            .when_some(reactions_row, |el, r| el.child(r))
            .into_any_element();
    }

    let is_empty = text.is_empty();
    let msg_group = format!("msg-{idx}");
    let menu_visible = show_actions || react_menu_open || more_menu_open;

    let tool_chips = (!tool_calls.is_empty()).then(|| {
        div()
            .pb(px(6.))
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(5.))
            .children(tool_calls.iter().map(|tc| {
                let chip_color = if !tc.done {
                    accent
                } else if tc.ok {
                    theme::pr_open_green()
                } else {
                    theme::danger_text()
                };
                let chip_icon = if !tc.done {
                    icons::IconName::Plug
                } else if tc.ok {
                    icons::IconName::Check
                } else {
                    icons::IconName::AlertCircle
                };
                div()
                    .px(px(8.))
                    .py(px(3.))
                    .rounded_full()
                    .bg(chip_color.opacity(0.12))
                    .border_1()
                    .border_color(chip_color.opacity(0.28))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.))
                    .child(icons::icon(chip_icon, 12., chip_color))
                    .child(
                        div()
                            .max_w(px(260.))
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme::text_primary())
                            .child(format!("{} · {}", tc.connector, tc.summary)),
                    )
            }))
    });

    let has_tools = !tool_calls.is_empty();
    let bubble = div()
        .max_w(px(max_bubble))
        .min_w(px(0.))
        .px(px(14.))
        .py(pad_y)
        .rounded(theme::radius_bubble())
        .when(grouped_with_prev, |s| s.rounded_tl(px(6.)))
        .when(grouped_with_next, |s| s.rounded_bl(px(6.)))
        .border_1()
        .border_color(theme::border_card())
        .bg(theme::assistant_bubble())
        .when_some(tool_chips, |el, chips| el.child(chips))
        .when(!is_empty || !has_tools, |el| {
            el.child(render_assistant_content(&text, accent))
        });

    let actions = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .pl(px(MESSAGE_ACTION_GAP))
        .when(!menu_visible, |el| {
            el.opacity(0.0)
                .group_hover(msg_group.clone(), |s| s.opacity(1.0))
        })
        .child(message_action(
            format!("msg-smile-{idx}"),
            icons::IconName::MoodSmile,
            react_menu_open,
            on_toggle_react_menu,
        ))
        .child(message_action(
            format!("msg-reply-{idx}"),
            icons::IconName::ArrowBackUp,
            false,
            on_reply,
        ))
        .child(message_action(
            format!("msg-more-{idx}"),
            icons::IconName::Dots,
            more_menu_open,
            on_toggle_more,
        ));

    let reaction_picker = react_menu_open.then(|| {
        div()
            .id(format!("rx-picker-{idx}"))
            .mt(px(6.))
            .px(px(10.))
            .py(px(6.))
            .rounded_full()
            .bg(theme::popover_bg())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .children(
                QUICK_REACTIONS
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(ei, emoji)| {
                        let already = reactions.iter().any(|r| r == emoji);
                        let cb = on_pick_reaction.clone();
                        div()
                            .id(format!("rx-pick-{idx}-{ei}"))
                            .w(px(34.))
                            .h(px(34.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(if already {
                                theme::hover_strong()
                            } else {
                                transparent_black()
                            })
                            .text_size(px(18.))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover_strong()))
                            .on_click(move |_, w, cx| cb(emoji, w, cx))
                            .child(emoji)
                    }),
            )
            .with_animation(
                format!("rx-picker-in-{idx}"),
                Animation::new(Duration::from_millis(130)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta).mt(px(6. - 5. * (1. - delta))),
            )
    });

    let more_menu = more_menu_open.then(|| {
        div()
            .id(format!("more-menu-{idx}"))
            .mt(px(6.))
            .w(px(204.))
            .p(px(6.))
            .rounded(px(16.))
            .bg(theme::popover_bg())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .gap(px(2.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(popover_menu_item(
                "mm-copy",
                icons::IconName::Copy,
                "Copy",
                false,
                on_copy,
            ))
            .child(popover_menu_item(
                "mm-copy-id",
                icons::IconName::Hash,
                "Copy ID",
                false,
                on_copy_id,
            ))
            .child(popover_menu_item(
                "mm-speak",
                icons::IconName::Volume,
                if speaking_this {
                    "Stop reading"
                } else {
                    "Read aloud"
                },
                false,
                on_speak,
            ))
            .with_animation(
                format!("more-menu-in-{idx}"),
                Animation::new(Duration::from_millis(130)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta).mt(px(6. - 5. * (1. - delta))),
            )
    });

    div()
        .id(format!("msg-row-{idx}"))
        .group(msg_group)
        .w_full()
        .flex_shrink_0()
        .pt(top_gap)
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .justify_start()
                .child(bubble)
                .when(!is_empty, |el| el.child(actions)),
        )
        .when_some(reactions_row, |el, r| el.child(r))
        .when_some(reaction_picker, |el, p| el.child(p))
        .when_some(more_menu, |el, m| el.child(m))
        .into_any_element()
}

pub fn empty_chat_hero(
    bot_name: SharedString,
    instructions: String,
    shape: BlobShape,
    accent: Hsla,
    model_label: Option<String>,
) -> impl IntoElement {
    div()
        .w_full()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .px(px(32.))
        .child(Avatar::new(shape, accent, 88., AvatarMotion::Idle))
        .child(
            div()
                .text_size(px(22.))
                .line_height(px(30.))
                .text_center()
                .max_w(gpui::relative(1.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_primary())
                .child(bot_name),
        )
        .when_some(model_label, |el, m| {
            el.child(
                div()
                    .px(px(10.))
                    .py(px(3.))
                    .rounded_full()
                    .bg(theme::code_chip_bg())
                    .truncate()
                    .max_w(gpui::relative(1.))
                    .text_size(px(12.))
                    .text_color(theme::text_secondary())
                    .child(m),
            )
        })
        .when(!instructions.trim().is_empty(), |el| {
            el.child(
                div()
                    .max_w(px(400.))
                    .text_size(px(theme::LABEL))
                    .line_height(px(19.))
                    .text_color(theme::text_secondary())
                    .text_center()
                    .child(theme::truncate_preview(&instructions, 160)),
            )
        })
}

pub fn composer_bar(
    input: Entity<LineInput>,
    accent: Hsla,
    has_text: bool,
    streaming: bool,
    focused: bool,
    plus_menu_open: bool,
    reply_preview: Option<String>,
    attachments: &[AttachedFile],
    on_clear_reply: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_remove_attachment: impl Fn(usize, &mut Window, &mut gpui::App) + 'static + Clone,
    on_toggle_plus_menu: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_send: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let send_active = (has_text || !attachments.is_empty()) && !streaming;
    let send_icon = if streaming {
        icons::IconName::PlayerStop
    } else {
        icons::IconName::ArrowUp
    };

    let plus_btn = div()
        .id("composer-prompts-btn")
        .flex_shrink_0()
        .w(px(28.))
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if plus_menu_open {
            theme::hover_strong()
        } else {
            theme::elevated()
        })
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x414141)))
        .on_click(on_toggle_plus_menu)
        .child(icons::icon(
            icons::IconName::Plus,
            20.,
            if plus_menu_open {
                theme::text_primary()
            } else {
                theme::text_secondary()
            },
        ));

    let send_btn = div()
        .id("composer-send")
        .flex_shrink_0()
        .w(px(28.))
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if send_active {
            theme::accent_surface(accent)
        } else {
            theme::elevated()
        })
        .when(send_active, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(theme::accent_button(accent)))
                .on_click(on_send)
        })
        .child(icons::icon(
            send_icon,
            19.,
            if send_active {
                theme::user_bubble_text()
            } else {
                theme::text_muted()
            },
        ));

    div()
        .w_full()
        .min_h(px(theme::COMPOSER_HEIGHT))
        .p(px(7.))
        .rounded(px(22.))
        .bg(theme::composer_bar_bg())
        .border_1()
        .border_color(if focused {
            theme::border_focus()
        } else {
            theme::composer_border()
        })
        .shadow_md()
        .flex()
        .flex_col()
        .gap(px(6.))
        .when_some(reply_preview, |el, quote| {
            el.child(
                div()
                    .px(px(6.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.))
                    .child(icons::icon(icons::IconName::Quote, 17., theme::text_muted()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(theme::text_secondary())
                            .child(format!("“{}”", theme::truncate_preview(&quote, 56))),
                    )
                    .child(
                        div()
                            .id("composer-reply-clear")
                            .w(px(22.))
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover_strong()))
                            .on_click(on_clear_reply)
                            .child(icons::icon(icons::IconName::X, 16., theme::text_muted())),
                    ),
            )
        })
        .when(!attachments.is_empty(), |el| {
            el.child(
                div()
                    .id("attached-files")
                    .max_h(px(124.))
                    .overflow_y_scroll()
                    .px(px(6.))
                    .pt(px(2.))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .children(attachments.iter().enumerate().map(|(ai, file)| {
                        let cb = on_remove_attachment.clone();
                        match &file.kind {
                            AttachmentKind::Image { preview, .. } => div()
                                .relative()
                                .w(px(56.))
                                .h(px(56.))
                                .flex_shrink_0()
                                .rounded(px(10.))
                                .overflow_hidden()
                                .bg(rgb(0x222222))
                                .border_1()
                                .border_color(theme::border_subtle())
                                .child(
                                    img(preview.clone())
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                )
                                .child(
                                    div()
                                        .id(format!("att-rm-{ai}"))
                                        .absolute()
                                        .top(px(3.))
                                        .right(px(3.))
                                        .w(px(18.))
                                        .h(px(18.))
                                        .rounded_full()
                                        .bg(rgba(0x000000b8))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(0x000000e0)))
                                        .on_click(move |_, w, cx| cb(ai, w, cx))
                                        .child(icons::icon(
                                            icons::IconName::X,
                                            12.,
                                            theme::text_primary(),
                                        )),
                                )
                                .into_any_element(),
                            AttachmentKind::Text { .. } => div()
                                .px(px(9.))
                                .py(px(4.))
                                .rounded_full()
                                .bg(rgb(0x282828))
                                .border_1()
                                .border_color(theme::border_subtle())
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.))
                                .child(icons::icon(icons::IconName::File, 12.5, theme::text_secondary()))
                                .child(
                                    div()
                                        .max_w(px(180.))
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(theme::text_primary())
                                        .child(file.name.clone()),
                                )
                                .child(
                                    div()
                                        .id(format!("att-rm-{ai}"))
                                        .w(px(16.))
                                        .h(px(16.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme::hover_strong()))
                                        .on_click(move |_, w, cx| cb(ai, w, cx))
                                        .child(icons::icon(
                                            icons::IconName::X,
                                            14.,
                                            theme::text_muted(),
                                        )),
                                )
                                .into_any_element(),
                        }
                    })),
            )
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(plus_btn)
                .child(div().flex_1().min_w(px(0.)).child(input))
                .child(send_btn),
        )
}

/// Floating `+` composer menu.
pub fn composer_plus_menu(
    active_connectors: usize,
    on_attach: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_connectors: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_prompts: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_new_session: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id("composer-plus-menu")
        .absolute()
        .bottom(gpui::relative(1.))
        .mb(px(6.))
        .left_0()
        .occlude()
        .shadow_lg()
        .w(px(222.))
        .p(px(6.))
        .rounded(px(16.))
        .bg(theme::popover_bg())
        .border_1()
        .border_color(theme::composer_border())
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(popover_menu_item(
            "cpm-attach",
            icons::IconName::Paperclip,
            "Upload image or file",
            false,
            on_attach,
        ))
        .child(
            div()
                .id("cpm-connectors")
                .w_full()
                .px(px(10.))
                .h(px(34.))
                .flex_shrink_0()
                .rounded(theme::radius_md())
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover_strong()))
                .on_click(on_connectors)
                .child(icons::icon(icons::IconName::Plug, 17., theme::text_secondary()))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme::LABEL))
                        .text_color(theme::text_primary())
                        .child("Connectors"),
                )
                .when(active_connectors > 0, |el| {
                    el.child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(theme::pr_open_green().opacity(0.16))
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::pr_open_green())
                            .child(format!("{active_connectors} on")),
                    )
                }),
        )
        .child(popover_menu_item(
            "cpm-prompts",
            icons::IconName::Sparkles,
            "Quick prompts",
            false,
            on_prompts,
        ))
        .child(popover_menu_item(
            "cpm-new-session",
            icons::IconName::MessagePlus,
            "New chat",
            false,
            on_new_session,
        ))
        .with_animation(
            "plus-menu-in",
            Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
            move |el, delta| el.opacity(delta).mb(px(6. * delta)),
        )
}

pub fn composer_prompts_popover(
    prompts: &[SavedPrompt],
    on_pick: impl Fn(String, &mut Window, &mut gpui::App) + 'static + Clone,
    on_manage: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id("composer-prompts-popover")
        .absolute()
        .bottom(gpui::relative(1.))
        .mb(px(6.))
        .max_h(px(280.))
        .overflow_y_scroll()
        .left_0()
        .occlude()
        .shadow_lg()
        .w(px(300.))
        .p(px(6.))
        .rounded(px(16.))
        .bg(theme::popover_bg())
        .border_1()
        .border_color(theme::composer_border())
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .px(px(10.))
                .py(px(6.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_muted())
                        .child("Quick prompts"),
                )
                .child(
                    div()
                        .id("prompts-manage-link")
                        .text_size(px(12.))
                        .text_color(theme::text_secondary())
                        .cursor_pointer()
                        .hover(|s| s.text_color(theme::text_primary()))
                        .on_click(on_manage)
                        .child("Manage"),
                ),
        )
        .when(prompts.is_empty(), |el| {
            el.child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .text_size(px(12.5))
                    .text_color(theme::text_muted())
                    .child("No saved prompts yet."),
            )
        })
        .children(prompts.iter().take(6).enumerate().map(|(i, p)| {
            let body = p.body.clone();
            let cb = on_pick.clone();
            div()
                .id(format!("quick-pick-{i}"))
                .w_full()
                .px(px(10.))
                .py(px(8.))
                .rounded(theme::radius_md())
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover_strong()))
                .on_click(move |_, w, cx| cb(body.clone(), w, cx))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(p.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme::text_muted())
                        .child(p.body.clone()),
                )
        }))
}

pub fn floating_toast(message: SharedString) -> impl IntoElement {
    div()
        .absolute()
        .top(px(62.))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            div()
                .px(px(14.))
                .py(px(6.))
                .rounded_full()
                .bg(theme::surface_card())
                .border_1()
                .border_color(theme::border_subtle())
                .text_size(px(12.5))
                .text_color(theme::text_primary())
                .child(message),
        )
        .with_animation(
            "toast-in",
            Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
            |el, delta| el.opacity(delta).top(px(52. + 10. * delta)),
        )
}

// ---------------------------------------------------------------------------
// Right inspector rail
// ---------------------------------------------------------------------------

pub fn right_rail_top_bar(
    on_settings: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .h(px(theme::TOOLBAR_HEIGHT))
        .flex_shrink_0()
        .px(px(12.))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .window_control_area(WindowControlArea::Drag)
        .child(circle_button(
            "rail-settings",
            icons::IconName::Settings,
            false,
            on_settings,
        ))
        .child(circle_button(
            "rail-close",
            icons::IconName::X,
            false,
            on_close,
        ))
}

pub fn tab_pill(
    id: &'static str,
    label: &'static str,
    selected: bool,
    large: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(if large { 12. } else { 9. }))
        .py(px(if large { 4. } else { 3. }))
        .rounded_full()
        .text_size(px(if large { theme::LABEL } else { theme::CAPTION }))
        .line_height(px(20.))
        .when(selected, |s| {
            s.bg(rgb(0x262626)).text_color(theme::text_primary())
        })
        .when(!selected, |s| {
            s.text_color(theme::text_secondary())
                .hover(|s| s.text_color(theme::text_primary()).bg(theme::hover_bg()))
        })
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}

pub fn rail_segmented_tabs(
    activity_selected: bool,
    on_activity: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_library: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .justify_center()
        .pt(px(4.))
        .pb(px(6.))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(2.))
                .child(tab_pill(
                    "rail-activity",
                    "Chats",
                    activity_selected,
                    false,
                    on_activity,
                ))
                .child(tab_pill(
                    "rail-library",
                    "Library",
                    !activity_selected,
                    false,
                    on_library,
                )),
        )
}

pub fn rail_section_header(title: &'static str, trailing: Option<AnyElement>) -> impl IntoElement {
    div()
        .w_full()
        .pt(px(24.))
        .flex_shrink_0()
        .pb(px(10.))
        .px(px(12.))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(theme::CAPTION))
                .line_height(px(18.))
                .text_color(theme::text_secondary())
                .child(title),
        )
        .when_some(trailing, |el, node| el.child(node))
}

pub fn panel() -> gpui::Div {
    div()
        .w_full()
        .flex_shrink_0()
        .rounded(theme::radius_card())
        .bg(theme::surface_card())
        .border_1()
        .border_color(theme::border_card())
        .overflow_hidden()
        .flex()
        .flex_col()
}

pub fn rail_card(children: Vec<AnyElement>) -> impl IntoElement {
    panel().children(children)
}

pub fn session_row(
    session: &SessionSummary,
    active: bool,
    accent: Hsla,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_delete: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let title = session
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("New chat")
        .to_string();
    let ts = session.last_message_at.unwrap_or(session.created_at);
    let meta = format!(
        "{} msg{} · {}",
        session.message_count,
        if session.message_count == 1 { "" } else { "s" },
        theme::relative_time(ts)
    );
    let grp = format!("sess-grp-{}", session.id);

    div()
        .id(format!("sess-row-{}", session.id))
        .group(grp.clone())
        .rounded(px(11.))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .pl(px(12.))
        .pr(px(6.))
        .py(px(8.))
        .flex_shrink_0()
        .bg(if active {
            rgb(0x2a2a2a).into()
        } else {
            transparent_black()
        })
        .cursor_pointer()
        .when(!active, |el| {
            el.hover(|s| s.bg(theme::surface_card_hover()))
        })
        .on_click(on_select)
        .child(icons::icon(
            icons::IconName::Message,
            17.,
            if active { accent } else { theme::text_muted() },
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .line_height(px(18.))
                        .text_size(px(theme::CAPTION))
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(theme::text_primary())
                        .child(title),
                )
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .line_height(px(18.))
                        .text_size(px(12.5))
                        .text_color(theme::text_secondary())
                        .child(meta),
                ),
        )
        .child(
            div()
                .id(format!("sess-del-{}", session.id))
                .w(px(22.))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .opacity(0.0)
                .group_hover(grp, |s| s.opacity(1.0))
                .hover(|s| s.bg(theme::danger_bg()))
                .on_click(move |ev, w, cx| {
                    cx.stop_propagation();
                    on_delete(ev, w, cx)
                })
                .child(icons::icon(icons::IconName::Trash, 15., theme::text_muted())),
        )
}

pub fn active_bot_status_card(
    bot_name: String,
    active: bool,
    shape: BlobShape,
    accent: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let preview_bg: Hsla = if active {
        rgb(0x333333).into()
    } else {
        rgb(0x555555).into()
    };

    div()
        .id("active-bot-status-card")
        .flex_shrink_0()
        .w_full()
        .pl(px(13.))
        .pr(px(10.))
        .py(px(10.))
        .rounded(theme::radius_card())
        .bg(theme::surface_card())
        .border_1()
        .border_color(theme::border_card())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_card_hover()))
        .on_click(on_click)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .line_height(px(18.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(bot_name),
                )
                .child(
                    div()
                        .truncate()
                        .line_height(px(18.))
                        .text_size(px(12.5))
                        .text_color(if active {
                            theme::text_secondary()
                        } else {
                            theme::text_muted()
                        })
                        .child(if active {
                            "Replying…".to_string()
                        } else {
                            "Idle".to_string()
                        }),
                ),
        )
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .w(px(64.))
                .h(px(40.))
                .rounded(px(9.))
                .bg(linear_gradient(
                    150.,
                    linear_color_stop(preview_bg, 0.),
                    linear_color_stop(theme::elevated(), 1.),
                ))
                .border_1()
                .border_color(rgba(0xffffff14))
                .flex()
                .items_center()
                .justify_center()
                .child(Avatar::new(
                    shape,
                    if active { accent } else { rgb(0x777777).into() },
                    27.,
                    if active {
                        AvatarMotion::Active
                    } else {
                        AvatarMotion::Sleepy
                    },
                ))
                .when(!active, |el| {
                    el.child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .right(px(5.))
                            .child(icons::floating_sleep_badge(10., rgba(0xd4d4d4cc).into())),
                    )
                }),
        )
}

pub fn rail_action_row(
    id: &'static str,
    icon: icons::IconName,
    label: &'static str,
    show_divider: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .px(px(12.))
        .py(px(10.))
        .when(show_divider, |el| {
            el.border_t_1().border_color(theme::border_card())
        })
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_card_hover()).rounded(px(10.)))
        .on_click(on_click)
        .child(icons::icon(icon, 17., theme::text_secondary()))
        .child(
            div()
                .flex_1()
                .text_size(px(theme::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_primary())
                .child(label),
        )
        .child(icons::icon(
            icons::IconName::ChevronRight,
            16.,
            theme::text_faint(),
        ))
        .into_any_element()
}

pub fn rail_kv_row(key: &'static str, value: String, show_divider: bool) -> AnyElement {
    div()
        .w_full()
        .px(px(12.))
        .py(px(9.))
        .when(show_divider, |el| {
            el.border_t_1().border_color(theme::border_card())
        })
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(theme::CAPTION))
                .text_color(theme::text_secondary())
                .child(key),
        )
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.5))
                .text_color(theme::text_primary())
                .child(value),
        )
        .into_any_element()
}

pub fn library_prompt_card(
    prompt: &SavedPrompt,
    on_insert: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_delete: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let grp = format!("lib-grp-{}", prompt.id);
    div()
        .id(format!("lib-card-{}", prompt.id))
        .group(grp.clone())
        .rounded(px(11.))
        .w_full()
        .px(px(12.))
        .py(px(10.))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_card_hover()))
        .on_click(on_insert)
        .child(icons::icon(icons::IconName::Sparkles, 17., theme::text_secondary()))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(prompt.title.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(theme::text_secondary())
                        .child(prompt.body.clone()),
                ),
        )
        .child(
            div()
                .id(format!("lib-del-{}", prompt.id))
                .w(px(22.))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .opacity(0.0)
                .group_hover(grp, |s| s.opacity(1.0))
                .hover(|s| s.bg(theme::danger_bg()))
                .on_click(move |ev, w, cx| {
                    cx.stop_propagation();
                    on_delete(ev, w, cx)
                })
                .child(icons::icon(icons::IconName::X, 16., theme::text_secondary())),
        )
}

// ---------------------------------------------------------------------------
// Shared Avatar Shape + Color Swatch Picker
// ---------------------------------------------------------------------------

pub fn avatar_picker_panel(
    prefix: &'static str,
    inset: bool,
    selected_shape: BlobShape,
    selected_color_hex: &str,
    on_shape: impl Fn(BlobShape, &mut Window, &mut gpui::App) + 'static + Clone,
    on_color: impl Fn(&'static str, &mut Window, &mut gpui::App) + 'static + Clone,
) -> impl IntoElement {
    let preview_color =
        theme::parse_hex_color(selected_color_hex).unwrap_or_else(theme::accent_primary);

    let shape_row = |shapes: &[BlobShape]| {
        div()
            .w_full()
            .max_w(px(54. * shapes.len() as f32))
            .flex()
            .items_center()
            .justify_around()
            .children(shapes.iter().copied().map(|shape| {
                let selected = shape == selected_shape;
                let pick = on_shape.clone();
                div()
                    .id(format!("{prefix}-shape-{}", shape.as_slug()))
                    .size(px(44.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .when(selected, |s| {
                        s.border_1().border_color(theme::border_focus())
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover_strong()))
                    .on_click(move |_, w, cx| pick(shape, w, cx))
                    .child(Avatar::new(
                        shape,
                        preview_color,
                        37.,
                        AvatarMotion::Nearby(76.),
                    ))
            }))
    };

    div()
        .w_full()
        .flex_shrink_0()
        .p(px(14.))
        .rounded(theme::radius_lg())
        .bg(if inset {
            theme::surface_recessed()
        } else {
            theme::surface_card()
        })
        .border_1()
        .border_color(theme::border_card())
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .child(shape_row(&BlobShape::ALL[..7]))
        .child(shape_row(&BlobShape::ALL[7..]))
        .child(
            div()
                .w_full()
                .max_w(px(378.))
                .h(px(1.))
                .bg(theme::border_card()),
        )
        .child(
            div()
                .w_full()
                .max_w(px(378.))
                .flex()
                .items_center()
                .justify_between()
                .children(
                    BOT_COLOR_SWATCHES
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(i, hex)| {
                            let pick = on_color.clone();
                            let color =
                                theme::parse_hex_color(hex).unwrap_or_else(theme::accent_primary);
                            color_swatch(
                                format!("{prefix}-swatch-{i}"),
                                color,
                                selected_color_hex.eq_ignore_ascii_case(hex),
                                22.,
                                move |_, w, cx| pick(hex, w, cx),
                            )
                        }),
                ),
        )
}

pub fn color_swatch(
    id: String,
    color: Hsla,
    selected: bool,
    diameter: f32,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(diameter + 6.))
        .flex_shrink_0()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(if selected {
            theme::text_muted()
        } else {
            transparent_black()
        })
        .cursor_pointer()
        .hover(|s| s.border_color(theme::text_secondary()))
        .on_click(on_click)
        .child(div().size(px(diameter)).rounded_full().bg(color))
}

pub fn modal_close(
    id: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(28.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_card_hover()))
        .on_click(on_click)
        .child(icons::icon(icons::IconName::X, 18., theme::text_secondary()))
}

pub fn settings_nav_item(
    id: &'static str,
    icon: icons::IconName,
    label: &'static str,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .h(px(36.))
        .px(px(10.))
        .rounded(px(8.))
        .when(selected, |s| s.bg(rgb(0x252525)))
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .when(!selected, |el| el.hover(|s| s.bg(theme::hover_bg())))
        .on_click(on_click)
        .child(icons::icon(icon, 18., theme::text_primary()))
        .child(
            div()
                .text_size(px(theme::LABEL))
                .text_color(theme::text_primary())
                .child(label),
        )
}

pub fn settings_group_title(label: &'static str) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .pt(px(24.))
        .pb(px(9.))
        .px(px(14.))
        .text_size(px(13.))
        .text_color(theme::text_secondary())
        .child(label)
}

pub fn settings_row(
    title: &'static str,
    subtitle: Option<&'static str>,
    show_divider: bool,
    control: AnyElement,
) -> AnyElement {
    div()
        .w_full()
        .flex_shrink_0()
        .px(px(14.))
        .min_h(px(55.))
        .py(px(12.))
        .when(show_divider, |el| {
            el.border_t_1().border_color(theme::border_card())
        })
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(theme::LABEL))
                        .text_color(theme::text_primary())
                        .child(title),
                )
                .when_some(subtitle, |el, sub| {
                    el.child(
                        div()
                            .text_size(px(theme::CAPTION))
                            .line_height(px(18.))
                            .text_color(theme::text_secondary())
                            .child(sub),
                    )
                }),
        )
        .child(control)
        .into_any_element()
}

pub fn stat_tile(label: &'static str, value: String, hint: Option<String>) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(0.))
        .p(px(14.))
        .rounded(theme::radius_card())
        .bg(theme::surface_card())
        .border_1()
        .border_color(theme::border_card())
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(theme::text_muted())
                .child(label),
        )
        .child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_primary())
                .child(value),
        )
        .when_some(hint, |el, h| {
            el.child(
                div()
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(theme::text_secondary())
                    .child(h),
            )
        })
}
