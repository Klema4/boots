use crate::a11y::{Control, Role};
use gpui::{
    AnimationExt, Context, FontWeight, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, linear_color_stop, linear_gradient,
    prelude::*, px, rgb, transparent_black,
};

use crate::app::{BootsApp, BotProfileTab, BotTab, InstructionsState, Overlay, SettingsTab};
use crate::avatars::{Avatar, AvatarMotion, BlobShape};
use crate::icons;
use crate::line_input;
use crate::prefs::{AccentMode, DEFAULT_RIGHT_RAIL_WIDTH, DEFAULT_SIDEBAR_WIDTH};
use crate::theme;
use crate::widgets::{
    avatar_picker_panel, circle_button, color_swatch, compact_button, danger_button, fade_bottom, fade_top, modal_close,
    panel, rail_card, rail_kv_row, session_row, settings_group_title, settings_nav_item, settings_row,
    stat_tile, tab_pill, toggle_switch,
};

fn bot_access(bot: &boots_client::Bot) -> (&'static str, icons::IconName) {
    if bot.is_global {
        ("Everyone on this server", icons::IconName::World)
    } else if !bot.owned {
        ("Shared with you", icons::IconName::Users)
    } else if bot.shared {
        ("Shared with selected people", icons::IconName::Users)
    } else {
        ("Private", icons::IconName::Lock)
    }
}

fn profile_cover(accent: gpui::Hsla) -> impl IntoElement {
    let stop =
        |brightness, position| linear_color_stop(theme::cover_color(accent, brightness), position);
    // Two short, aligned fades give the cover a diagonal highlight.
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(120.))
        .bg(linear_gradient(8., stop(0.20, 0.294), stop(0.36, 0.304)))
        .child(div().size_full().bg(linear_gradient(
            8.,
            linear_color_stop(transparent_black(), 0.307),
            stop(0.12, 0.34),
        )))
        .child(div().absolute().inset_0().bg(linear_gradient(
            110.,
            linear_color_stop(transparent_black(), 0.35),
            stop(0.23, 1.),
        )))
}

impl BootsApp {
    // -----------------------------------------------------------------------
    // Bot profile
    // -----------------------------------------------------------------------
    pub(crate) fn render_bot_profile(&mut self, page: crate::motion::Page, cx: &mut Context<Self>) -> impl IntoElement {
        let bot_name = self
            .selected_bot()
            .map(|b| b.name.clone())
            .unwrap_or_default();
        let (access, access_icon) = self
            .selected_bot()
            .map(bot_access)
            .unwrap_or(("Private", icons::IconName::Lock));
        let raw_accent = self.selected_bot_raw_accent();
        let accent = self.effective_accent();
        let model_label = self.effective_chat_model();
        let profile_tab = self.bot_profile_tab;
        let owned = self.selected_bot().is_some_and(|b| b.owned);
        let overview_selected = profile_tab == BotProfileTab::Overview;
        let connectors_selected = profile_tab == BotProfileTab::Connectors;
        let knowledge_selected = profile_tab == BotProfileTab::Knowledge;
        let server_host = self.server_host();
        let health_label = self
            .health_status
            .clone()
            .unwrap_or_else(|| "Tap to verify".into());
        let sessions = self.sessions.clone();
        let active_sid = self.session_id.clone();

        div()
            .flex_1()
            .min_w(px(320.))
            .h_full()
            .bg(theme::chat_bg())
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .id("bot-profile-scroll")
                    .relative()
                    .size_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .child(profile_cover(raw_accent))
                    // The avatar straddles the cover and the profile body.
                    .child(
                        div()
                            .relative()
                            .flex_shrink_0()
                            .w_full()
                            .max_w(px(720.))
                            .mx_auto()
                            .h(px(152.))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(10.))
                                    .right(px(12.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .when(owned, |row| row.child(compact_button(
                                        "bp-settings",
                                        "Bot settings",
                                        None,
                                        true,
                                        cx.listener(|this, _, window, cx| {
                                            this.open_bot_dialog(BotTab::Settings, window, cx);
                                        }),
                                    )))
                                    .child(compact_button(
                                        "bp-share",
                                        if owned { "Share" } else { "Bot access" },
                                        Some(accent),
                                        true,
                                        cx.listener(|this, _, window, cx| {
                                            this.open_bot_dialog(BotTab::Sharing, window, cx);
                                        }),
                                    ))
                                    .child(circle_button(
                                        "bp-close",
                                        "Close",
                                        icons::IconName::X,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.bot_profile_open = false;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left(px(44.))
                                    .child(Avatar::new(
                                        self.selected_bot_shape(),
                                        raw_accent,
                                        64.,
                                        if self.streaming {
                                            AvatarMotion::Active
                                        } else {
                                            AvatarMotion::Idle
                                        },
                                    ).outlined(theme::chat_bg())),
                            ),
                    )
                    // Main profile body
                    .child(
                        div()
                            .flex_shrink_0()
                            .w_full()
                            .max_w(px(720.))
                            .mx_auto()
                            .px(px(32.))
                            .pt(px(6.))
                            .pb(px(36.))
                            .flex()
                            .flex_col()
                            .child(
                                div().pl(px(12.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .text_size(px(26.))
                                            .line_height(px(32.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child(bot_name),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(5.))
                                            .text_size(px(theme::LABEL))
                                            .text_color(theme::text_secondary())
                                            .child(icons::icon(
                                                access_icon,
                                                17.,
                                                theme::text_muted(),
                                            ))
                                            .child(access),
                                    ),
                            )
                            .when(owned, |col| col.child(
                                div()
                                    .pt(px(16.))
                                    .pb(px(6.))
                                    .pl(px(4.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(tab_pill(
                                        "bp-tab-overview",
                                        "Overview",
                                        overview_selected,
                                        true,
                                        cx.listener(|this, _, _, cx| {
                                            this.bot_profile_tab = BotProfileTab::Overview;
                                            cx.notify();
                                        }),
                                    ))
                                    .child(tab_pill(
                                        "bp-tab-connectors",
                                        "Connectors",
                                        connectors_selected,
                                        true,
                                        cx.listener(|this, _, _, cx| {
                                            this.bot_profile_tab = BotProfileTab::Connectors;
                                            this.fetch_connectors(cx);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(tab_pill(
                                        "bp-tab-knowledge",
                                        "Knowledge",
                                        knowledge_selected,
                                        true,
                                        cx.listener(|this, _, _, cx| {
                                            this.bot_profile_tab = BotProfileTab::Knowledge;
                                            cx.notify();
                                        }),
                                    )),
                            ))
                            .when(!owned, |col| col.child(
                                div().pt(px(20.)).text_color(theme::text_secondary())
                                    .child("You can start chats, reply and add memories. Only the owner can change this bot’s settings and access.")
                            ))
                            .child(page.content(
                                div().w_full().flex().flex_col().flex_shrink_0()
                                    .when(overview_selected && owned, |col| {
                                        col.child(settings_group_title("Details"))
                                            .child(rail_card(vec![
                                                rail_kv_row("Model", model_label, false),
                                                rail_kv_row("Helper", self.selected_bot().and_then(|b| b.sub_agent_model.clone()).unwrap_or_else(|| "Global".into()), true),
                                                rail_kv_row("Chats", self.sessions.len().to_string(), true),
                                            ]))
                                            .child(settings_group_title("Server"))
                                            .child(rail_card(vec![
                                                settings_row(
                                                    "This device",
                                                    Some(match std::env::consts::OS {
                                                        "windows" => "Boots for Windows",
                                                        "macos" => "Boots for Mac",
                                                        "linux" => "Boots for Linux",
                                                        _ => "Boots Desktop",
                                                    }),
                                                    false,
                                                    div()
                                                        .px(px(9.))
                                                        .py(px(3.))
                                                        .rounded_full()
                                                        .bg(theme::code_chip_bg())
                                                        .text_size(px(11.5))
                                                        .text_color(theme::pr_open_green())
                                                        .child("Connected")
                                                        .into_any_element(),
                                                ),
                                                settings_row(
                                                    "Status",
                                                    None,
                                                    true,
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(10.))
                                                        .child(
                                                            div()
                                                                .text_size(px(12.))
                                                                .text_color(theme::text_secondary())
                                                                .child(format!(
                                                                    "{server_host} · {health_label}"
                                                                )),
                                                        )
                                                        .child(compact_button(
                                                            "bp-test-health",
                                                            "Check",
                                                            None,
                                                            true,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.check_server_health(cx);
                                                            }),
                                                        ))
                                                        .into_any_element(),
                                                ),
                                            ]))
                                    })
                                    .when(connectors_selected && owned, |col| {
                                        col.child(self.render_bot_connectors_tab(accent, cx))
                                    })
                                    .when(knowledge_selected && owned, |col| {
                                        col.child(settings_group_title("Instructions"))
                                            .child(
                                                panel().p(px(14.))
                                                    .gap(px(10.))
                                                    .child(
                                                        div().text_color(theme::text_secondary())
                                                            .child(self.selected_bot().map(|b| b.instructions.clone()).filter(|text| !text.is_empty())
                                                                .unwrap_or_else(|| "No instructions yet.".into())),
                                                    )
                                                    .child(div().flex().justify_end().child(compact_button(
                                                        "bp-edit-instr", "Edit instructions", None, true,
                                                        cx.listener(|app, _, window, cx| app.open_bot_dialog(BotTab::Settings, window, cx)),
                                                    ))),
                                            )
                                            .child(settings_group_title("Memory"))
                                            .child(rail_card(vec![crate::widgets::rail_action_row(
                                                "bp-memory",
                                                icons::IconName::Brain,
                                                "View and manage memories",
                                                false,
                                                cx.listener(|this, _, window, cx| this.open_current_memory(window, cx)),
                                            )]))
                                            .child(settings_group_title("Chats"))
                                            .child(
                                                panel().p(px(8.))
                                                    .when(sessions.is_empty(), |el| {
                                                        el.child(
                                                            div()
                                                                .p(px(10.))
                                                                .text_size(px(theme::CAPTION))
                                                                .text_color(theme::text_muted())
                                                                .child("No chats yet."),
                                                        )
                                                    })
                                                    .children(sessions.iter().map(|sess| {
                                                        let open_id = sess.id.clone();
                                                        let del_id = sess.id.clone();
                                                        let is_active = active_sid.as_deref()
                                                            == Some(sess.id.as_str());
                                                        session_row(
                                                            sess,
                                                            self.selected_bot().is_some_and(|b| b.owned),
                                                            is_active,
                                                            self.routines.unread_for_chat(&sess.id),
                                                            accent,
                                                            cx.listener(move |this, _, _, cx| {
                                                                if !this.streaming {
                                                                    this.bot_profile_open = false;
                                                                }
                                                                this.open_existing_session(&open_id, cx);
                                                            }),
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.delete_session_by_id(
                                                                    del_id.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                    })),
                                            )
                                    }),
                            )),
                    ),
            )
    }

    // -----------------------------------------------------------------------
    // Create bot
    // -----------------------------------------------------------------------
    pub(crate) fn render_create_bot_modal(
        &mut self,
        height: gpui::Pixels,
        frame: crate::motion::Frame,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let compact = height < px(760.);
        let preview_color =
            theme::parse_hex_color(self.create_color_hex).unwrap_or_else(theme::accent_primary);
        let can_create =
            !self.create_name_field.read(cx).content.trim().is_empty() && !self.creating_bot;
        let name_field = self.create_name_field.clone();
        let instr_field = self.create_instructions_field.clone();
        let shape = self.create_shape;
        let color_hex = self.create_color_hex;
        let creating = self.creating_bot;
        let view_s = cx.entity();
        let view_c = cx.entity();

        let backdrop = div()
            .id("create-bot-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .bg(theme::modal_backdrop())
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.overlay = Overlay::None;
                cx.notify();
            }))
            .child(frame.panel(
                div()
                    .id("create-bot-card")
                    .w_full()
                    .max_w(px(442.))
                    .max_h(height - px(32.))
                    .overflow_hidden()
                    .shadow_xl()
                    .px(px(16.))
                    .py(px(if compact { 12. } else { 16. }))
                    .rounded(px(20.))
                    .bg(theme::modal_bg())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap(px(if compact { 8. } else { 12. }))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    // Header
                    .child(
                        div()
                            .flex_shrink_0()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(div().w(px(28.)))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .line_height(px(24.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child("Create new Bot"),
                            )
                            .child(modal_close(
                                "cb-close",
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::None;
                                    cx.notify();
                                }),
                            )),
                    )
                    // Live animated avatar preview
                    .child(
                        div()
                            .flex_shrink_0()
                            .w_full()
                            .py(px(if compact { 0. } else { 4. }))
                            .flex()
                            .justify_center()
                            .child(Avatar::new(
                                shape,
                                preview_color,
                                if compact { 44. } else { 84. },
                                AvatarMotion::Upright,
                            )),
                    )
                    .child(line_input::labeled_field("Name", name_field))
                    .child(line_input::labeled_field("Instructions", instr_field))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .pl(px(14.))
                                    .line_height(px(17.))
                                    .text_size(px(12.))
                                    .text_color(theme::text_secondary())
                                    .child("Avatar"),
                            )
                            .min_h_0()
                            .child(div()
                                .id("create-avatar-scroll")
                                .min_h_0()
                                .overflow_y_scroll()
                                .rounded(theme::radius_lg())
                                .child(avatar_picker_panel(
                                    "cb",
                                    false,
                                    shape,
                                    color_hex,
                                    move |sh: BlobShape, _, cx| {
                                        view_s.update(cx, |this, cx| {
                                            this.create_shape = sh;
                                            cx.notify();
                                        });
                                    },
                                    move |hex: &'static str, _, cx| {
                                        view_c.update(cx, |this, cx| {
                                            this.create_color_hex = hex;
                                            cx.notify();
                                        });
                                    },
                                ))),
                    )
                    // Footer buttons
                    .child(
                        div()
                            .flex_shrink_0()
                            .w_full()
                            .pt(px(4.))
                            .flex()
                            .flex_row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("cb-cancel")
                                    .button("Cancel")
                                    .flex_1()
                                    .h(px(32.))
                                    .rounded_full()
                                    .bg(rgb(0x262626))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(theme::LABEL))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x2e2e2e)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.overlay = Overlay::None;
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("cb-submit")
                                    .readable(Role::Button, "Create")
                                    .flex_1()
                                    .h(px(32.))
                                    .rounded_full()
                                    .bg(if can_create {
                                        theme::accent_surface(preview_color)
                                    } else {
                                        rgb(0x404040).into()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(theme::LABEL))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if can_create {
                                        theme::user_bubble_text()
                                    } else {
                                        theme::text_secondary()
                                    })
                                    .when(can_create, |el| {
                                        el.button("Create").cursor_pointer()
                                            .hover(move |s| {
                                                s.bg(theme::accent_button(preview_color))
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.submit_create_bot(cx);
                                            }))
                                    })
                                    .child(if creating { "Creating…" } else { "Create" }),
                            ),
                    ),
            ));
        frame.surface(backdrop)
    }

    // -----------------------------------------------------------------------
    // Settings
    // -----------------------------------------------------------------------
    pub(crate) fn render_settings_modal(
        &mut self,
        tab: SettingsTab,
        frame: crate::motion::Frame,
        page: crate::motion::Page,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let accent = self.effective_accent();
        let tab_title = match tab {
            SettingsTab::General => "General",
            SettingsTab::Account => "Account",
            SettingsTab::Models => "Models",
            SettingsTab::Computers => "Computers",
            SettingsTab::Usage => "Usage",
        };

        let content: gpui::AnyElement = match tab {
            SettingsTab::General => self.render_settings_general(accent, cx).into_any_element(),
            SettingsTab::Account => self.render_settings_account(accent, cx).into_any_element(),
            SettingsTab::Models => self.render_settings_models(accent, cx).into_any_element(),
            SettingsTab::Computers => self.runner_panel(accent, cx).into_any_element(),
            SettingsTab::Usage => self.render_settings_usage().into_any_element(),
        };

        let settings_focus = self.settings_focus.clone();
        let shell_focus = settings_focus.clone();

        let backdrop = div()
            .id("settings-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .bg(theme::modal_backdrop())
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.))
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.overlay = Overlay::None;
                cx.stop_propagation();
                cx.notify();
            }))
            .child(frame.panel(
                div()
                    .id("settings-modal-shell")
                    .track_focus(&settings_focus)
                    .w_full()
                    .max_w(px(900.))
                    .shadow_xl()
                    .h_full()
                    .max_h(px(594.))
                    .rounded(px(20.))
                    .bg(theme::modal_bg())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .on_any_mouse_down(move |_, window, cx| {
                        if !window.default_prevented() {
                            window.focus(&shell_focus, cx);
                        }
                        cx.stop_propagation();
                    })
                    .on_click(|_, _, cx| cx.stop_propagation())
                    // Left nav rail
                    .child(
                        div()
                            .w(px(216.))
                            .flex_shrink_0()
                            .h_full()
                            .border_r_1()
                            .border_color(theme::border_card())
                            .p(px(12.))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(settings_nav_item(
                                "sn-general",
                                icons::IconName::Settings,
                                "General",
                                tab == SettingsTab::General,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::Settings(SettingsTab::General);
                                    cx.notify();
                                }),
                            ))
                            .child(settings_nav_item(
                                "sn-account",
                                icons::IconName::User,
                                "Account",
                                tab == SettingsTab::Account,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::Settings(SettingsTab::Account);
                                    this.sharing.confirm_registration = false;
                                    this.load_members(cx);
                                    this.load_instructions(cx);
                                    cx.notify();
                                }),
                            ))
                            .child(settings_nav_item(
                                "sn-models",
                                icons::IconName::Cpu,
                                "Models",
                                tab == SettingsTab::Models,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::Settings(SettingsTab::Models);
                                    this.refresh_providers(cx);
                                    this.fetch_model_settings(cx);
                                    cx.notify();
                                }),
                            ))
                            .when(self.admin(), |rail| rail.child(settings_nav_item(
                                "sn-computers",
                                icons::IconName::Server,
                                "Computers",
                                tab == SettingsTab::Computers,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::Settings(SettingsTab::Computers);
                                    this.open_computers(cx);
                                    cx.notify();
                                }),
                            )))
                            .child(settings_nav_item(
                                "sn-usage",
                                icons::IconName::ChartBar,
                                "Usage",
                                tab == SettingsTab::Usage,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::Settings(SettingsTab::Usage);
                                    cx.notify();
                                }),
                            )),
                    )
                    // Right content pane
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w_full()
                                    .pl(px(46.))
                                    .pr(px(12.))
                                    .pt(px(12.))
                                    .when(tab == SettingsTab::Models, |el| el.pb(px(10.)))
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .justify_between()
                                    .child(
                                        div()
                                            .pt(px(18.))
                                            .text_size(px(22.))
                                            .line_height(px(30.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child(tab_title),
                                    )
                                    .child(modal_close(
                                        "settings-modal-close",
                                        cx.listener(|this, _, _, cx| {
                                            this.overlay = Overlay::None;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(page.content(
                                div()
                                    .id(format!("settings-scroll-{tab_title}"))
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_y_scroll()
                                    .px(px(32.))
                                    .pt(px(2.))
                                    .pb(px(24.))
                                    .flex()
                                    .flex_col()
                                    .child(content)),
                            )
                            .when_some(self.toast_message.clone().filter(|_| self.removal.is_none()), |el, msg| {
                                el.child(crate::widgets::floating_toast(msg, self.toast_visible, 0., 0.))
                            }),
                    ),
            ));
        frame.surface(backdrop)
    }

    fn render_settings_general(
        &mut self,
        accent: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = self.prefs.accent_mode;
        let compact = self.prefs.compact_messages;
        let cmd_enter = self.prefs.send_with_cmd_enter;

        let accent_controls = div()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.))
            .child({
                let is_auto = mode == AccentMode::BotColor;
                div()
                    .id("accent-opt-auto")
                    .choice(Role::RadioButton, "Use the bot’s color", is_auto)
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_full()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .when(!is_auto, |el| el.hover(|s| s.bg(theme::hover_strong())))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefs.accent_mode = AccentMode::BotColor;
                        this.prefs.save();
                        this.sync_composer_theme(cx);
                        cx.notify();
                    }))
                    .child("Auto")
                    .with_spring("auto-accent", crate::motion::response(is_auto), |el, t| {
                        let t = t.clamp(0., 1.);
                        let light = gpui::Hsla::from(rgb(0xf5f5f5));
                        el.bg(theme::elevated().blend(light.opacity(t)))
                            .text_color(theme::text_secondary().blend(theme::chat_bg().opacity(t)))
                    })
            })
            .children(
                AccentMode::ALL
                    .iter()
                    .copied()
                    .filter_map(|m| m.override_hex().map(|hex| (m, hex)))
                    .map(|(m, hex)| {
                        let is_sel = m == mode;
                        color_swatch(
                            format!("accent-opt-{}", m.label()),
                            m.label(),
                            rgb(hex).into(),
                            is_sel,
                            18.,
                            cx.listener(move |this, _, _, cx| {
                                this.prefs.accent_mode = m;
                                this.prefs.save();
                                this.sync_composer_theme(cx);
                                cx.notify();
                            }),
                        )
                    }),
            );

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(settings_group_title("Appearance"))
            .child(rail_card(vec![
                settings_row(
                    "Theme",
                    None,
                    false,
                    div()
                        .px(px(11.))
                        .py(px(5.))
                        .rounded(theme::radius_md())
                        .bg(theme::elevated())
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_secondary())
                        .child("Dark")
                        .into_any_element(),
                ),
                settings_row(
                    "Accent color",
                    Some("Auto uses the bot’s color"),
                    true,
                    accent_controls.into_any_element(),
                ),
                settings_row(
                    "Compact chat",
                    Some("Tighter spacing between messages"),
                    true,
                    toggle_switch(
                        "set-compact",
                        "Compact chat",
                        compact,
                        accent,
                        cx.listener(|this, _, _, cx| {
                            this.prefs.compact_messages = !this.prefs.compact_messages;
                            this.prefs.save();
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                ),
            ]))
            .child(settings_group_title("Input & Layout"))
            .child(rail_card(vec![
                settings_row(
                    if cfg!(target_os = "macos") { "Send with ⌘↩" } else { "Send with Ctrl+Enter" },
                    Some("Shift+Enter always adds a line. Enable this to use Enter for a new line too."),
                    false,
                    toggle_switch(
                        "set-cmd-enter",
                        if cfg!(target_os = "macos") { "Send with ⌘↩" } else { "Send with Ctrl+Enter" },
                        cmd_enter,
                        accent,
                        cx.listener(|this, _, _, cx| {
                            this.prefs.send_with_cmd_enter = !this.prefs.send_with_cmd_enter;
                            this.prefs.save();
                            this.sync_composer_theme(cx);
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                ),
                settings_row(
                    "Show sidebar",
                    Some(if cfg!(target_os = "macos") { "⌘B" } else { "Ctrl+B" }),
                    true,
                    toggle_switch(
                        "set-sidebar",
                        "Show sidebar",
                        self.prefs.sidebar_open,
                        accent,
                        cx.listener(|this, _, window, cx| this.toggle_sidebar(window, cx)),
                    )
                    .into_any_element(),
                ),
                settings_row(
                    "Panel widths",
                    Some("Drag dividers to resize, or double-click to reset"),
                    true,
                    compact_button(
                        "set-reset-widths",
                        "Reset",
                        None,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.prefs.sidebar_width = DEFAULT_SIDEBAR_WIDTH;
                            this.prefs.sidebar_open = true;
                            this.prefs.right_rail_width = DEFAULT_RIGHT_RAIL_WIDTH;
                            this.prefs.right_rail_open = true;
                            this.prefs.save();
                            this.show_toast("Panels reset", cx);
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                ),
            ]))
    }

    fn render_settings_account(
        &mut self,
        accent: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let name_field = self.display_name_field.clone();
        let url = self
            .creds
            .as_ref()
            .map(|c| c.base_url.clone())
            .unwrap_or_else(|| "—".into());
        let paired_at = self
            .creds
            .as_ref()
            .map(|c| c.paired_at.clone())
            .unwrap_or_else(|| "—".into());
        let health = self
            .health_status
            .clone()
            .unwrap_or_else(|| "Not checked".into());

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(settings_group_title("Profile"))
            .child(
                panel()
                    .p(px(14.))
                    .gap(px(12.))
                    .child(line_input::labeled_field("Display name", name_field))
                    .child(self.profile_avatars(accent,cx))
                    .child(div().flex().justify_end().child(compact_button(
                        "acc-save-name",
                        "Save profile",
                        Some(accent),
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.save_display_name(cx);
                        }),
                    ))),
            )
            .child(self.invitations(accent, cx))
            .child(self.phone_pairing(accent, cx))
            .child(settings_group_title("Custom instructions"))
            .child(
                panel()
                    .p(px(14.))
                    .gap(px(12.))
                    .text_size(px(theme::CAPTION))
                    .text_color(theme::text_secondary())
                    .child("Tell your private bots about yourself. Shared chats exclude these instructions.")
                    .child(match self.instructions_state {
                        InstructionsState::Idle | InstructionsState::Loading => {
                            div().child("Loading…").into_any_element()
                        }
                        InstructionsState::Failed => crate::widgets::error_notice("Couldn’t load custom instructions.")
                            .child(compact_button("retry-instructions", "Retry", None, true,
                                cx.listener(|this, _, _, cx| this.load_instructions(cx)),
                            ))
                            .into_any_element(),
                        InstructionsState::Ready | InstructionsState::Saving => {
                            let saving = self.instructions_state == InstructionsState::Saving;
                            div().flex().flex_col().gap(px(12.))
                                .child(self.instructions_field.clone())
                                .child(div().flex().items_center().justify_between()
                                    .child("Save an empty field to clear instructions.")
                                    .child(compact_button(
                                        "save-instructions",
                                        if saving { "Saving…" } else { "Save instructions" },
                                        Some(accent),
                                        !saving,
                                        cx.listener(|this, _, _, cx| this.save_instructions(cx)),
                                    )))
                                .into_any_element()
                        }
                    }),
            )
            .child(settings_group_title("Connection"))
            .child(rail_card(vec![
                settings_row(
                    "Server",
                    None,
                    false,
                    div()
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_secondary())
                        .child(url)
                        .into_any_element(),
                ),
                settings_row(
                    "Connected",
                    None,
                    true,
                    div()
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_secondary())
                        .child(paired_at)
                        .into_any_element(),
                ),
                settings_row(
                    "Status",
                    None,
                    true,
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(theme::CAPTION))
                                .text_color(theme::text_secondary())
                                .child(health),
                        )
                        .child(compact_button(
                            "acc-check-health",
                            "Check",
                            None,
                            true,
                            cx.listener(|this, _, _, cx| {
                                this.check_server_health(cx);
                            }),
                        ))
                        .into_any_element(),
                ),
            ]))
            .child(settings_group_title("Device"))
            .child(rail_card(vec![settings_row(
                "Sign out",
                Some("Disconnect this device from your server."),
                false,
                danger_button(
                    "acc-sign-out",
                    "Sign out",
                    cx.listener(|this, _, _, cx| {
                        this.sign_out(cx);
                    }),
                )
                .into_any_element(),
            )]))
    }

    fn render_settings_models(
        &mut self,
        accent: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let chat_field = self.settings_chat_field.clone();
        let sub_field = self.settings_sub_field.clone();
        let one_for_all = self
            .settings_view
            .as_ref()
            .is_some_and(|v| v.global.use_one_model_for_all);
        let mut roles: Vec<(String, String)> = self
            .settings_view
            .as_ref()
            .map(|v| {
                let mut pairs: Vec<_> = v
                    .effective_global
                    .iter()
                    .map(|(k, val)| (k.clone(), val.clone()))
                    .collect();
                pairs.sort_by(|a, b| a.0.cmp(&b.0));
                pairs
            })
            .unwrap_or_default();

        let _ = (
            self.settings_view.as_ref().map(|v| &v.openrouter_catalog),
            self.settings_view.as_ref().map(|v| &v.config_path),
        );

        let pretty_role = |key: &str| -> String {
            match key {
                "chat" => "Chat".into(),
                "decision" => "Routing".into(),
                "embedding" => "Search".into(),
                "fast" => "Fast replies".into(),
                "memory_compact" => "Memory summary".into(),
                "memory_extract" => "Memory notes".into(),
                "vision" => "Images".into(),
                other => other.replace('_', " "),
            }
        };

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(self.render_providers(accent, cx))
            .child(self.router_settings(accent, cx))
            .when(self.admin() && self.server_available(), |el| {
                el.child(settings_group_title("Server defaults")).child(
                    panel()
                        .p(px(14.))
                        .gap(px(12.))
                        .child(line_input::labeled_field("Default model", chat_field))
                        .child(line_input::labeled_field("Helper model", sub_field))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .pt(px(2.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::text_primary())
                                                .child("Use one model for everything"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(theme::text_muted())
                                                .child("Apply the default model to every task"),
                                        ),
                                )
                                .child(toggle_switch(
                                    "mod-one-for-all",
                                    "Use one model for everything",
                                    one_for_all,
                                    accent,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_one_model_for_all(cx);
                                    }),
                                )),
                        )
                        .child(div().pt(px(4.)).flex().justify_end().child(compact_button(
                            "mod-save",
                            "Save",
                            Some(accent),
                            self.settings_view.is_some(),
                            cx.listener(|this, _, _, cx| {
                                this.save_model_settings(cx);
                            }),
                        ))),
                )
            })
            .when(self.server_available(), |el| el.child(settings_group_title("Task models"))
            .child(rail_card(if roles.is_empty() {
                vec![
                    div()
                        .px(px(14.))
                        .py(px(12.))
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_muted())
                        .child("Loading…")
                        .into_any_element(),
                ]
            } else {
                roles
                    .drain(..)
                    .enumerate()
                    .map(|(i, (k, v))| {
                        div()
                            .w_full()
                            .px(px(16.))
                            .py(px(11.))
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(theme::border_card())
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(pretty_role(&k)),
                            )
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(theme::code_chip_bg())
                                    .text_size(px(12.))
                                    .text_color(theme::code_chip_text())
                                    .child(v),
                            )
                            .into_any_element()
                    })
                    .collect()
            })))
    }

    pub(crate) fn open_bot_dialog(
        &mut self,
        tab: BotTab,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bot) = self.selected_bot() else {
            self.show_toast("Select a bot first", cx);
            return;
        };
        let tab = if bot.owned { tab } else { BotTab::Sharing };
        if !matches!(self.overlay, Overlay::Bot(_)) {
            self.prepare_modal();
            self.sync_edit_fields_from_selected_bot(cx);
            self.sharing.search.update(cx, |f, cx| f.clear(cx));
        }
        self.sharing.confirm_global = false;
        self.overlay = Overlay::Bot(tab);
        if tab == BotTab::Sharing && self.selected_bot().is_some_and(|bot| bot.owned) {
            self.load_members(cx);
        }
        window.focus(&self.settings_focus, cx);
        cx.notify();
    }

    pub(crate) fn render_bot_dialog(
        &self,
        tab: BotTab,
        frame: crate::motion::Frame,
        page: crate::motion::Page,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let Some(bot) = self.selected_bot() else {
            return div().into_any_element();
        };
        let header = self.bot_dialog_header(bot, cx);
        let settings = bot.owned && tab == BotTab::Settings;
        let nav = |id: &'static str, label: &'static str, glyph, target| {
            let selected = tab == target;
            let color = if selected {
                theme::text_primary()
            } else {
                theme::text_secondary()
            };
            div()
                .id(id)
                .readable(Role::Tab, label)
                .aria_selected(selected)
                .flex_1()
                .h(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .rounded(px(9.))
                .text_color(color)
                .font_weight(FontWeight::MEDIUM)
                .child(icons::icon(glyph, 17., color))
                .child(label)
                .when(selected, |el| el.shadow_sm())
                .when(!selected, |el| {
                    el.control(Role::Tab, label).cursor_pointer()
                        .hover(|s| s.bg(theme::surface_card_hover()))
                        .on_click(cx.listener(move |app, _, window, cx| {
                            app.open_bot_dialog(target, window, cx)
                        }))
                })
                .with_spring(format!("{id}-tab"), crate::motion::response(selected), |el, t| {
                    el.bg(theme::elevated().opacity(t.clamp(0., 1.)))
                })
        };
        let shell_focus = self.settings_focus.clone();
        let content = div()
            .id("bot-dialog")
            .track_focus(&self.settings_focus)
            .w_full()
            .max_w(px(572.))
            .min_h(px(0.))
            .max_h(px(690.))
            // Keep the search field still while filtering a long member list.
            .when(
                !settings && bot.owned && self.members.len() > crate::members_ui::SEARCH_THRESHOLD,
                |el| el.h_full(),
            )
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(20.))
            .bg(theme::modal_bg())
            .border_1()
            .border_color(theme::border_card())
            .text_color(theme::text_primary())
            .text_size(px(theme::LABEL))
            .line_height(px(20.))
            .shadow_lg()
            .on_any_mouse_down(move |_, window, cx| {
                if !window.default_prevented() {
                    window.focus(&shell_focus, cx);
                }
                cx.stop_propagation();
            })
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header)
            .when(bot.owned, |el| {
                el.child(
                    div()
                        .mx(px(22.))
                        .flex()
                        .flex_shrink_0()
                        .p(px(4.))
                        .gap(px(4.))
                        .rounded(theme::radius_lg())
                        .bg(theme::surface_recessed())
                        .child(nav(
                            "bot-settings-tab",
                            "Bot settings",
                            icons::IconName::Settings,
                            BotTab::Settings,
                        ))
                        .child(nav(
                            "bot-sharing-tab",
                            "Sharing",
                            icons::IconName::Users,
                            BotTab::Sharing,
                        )),
                )
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .min_h(px(0.))
                    .child(page.content(
                        div()
                            .id(if settings {
                                "bot-settings-scroll"
                            } else {
                                "bot-sharing-scroll"
                            })
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .px(px(22.))
                            .pb(px(22.))
                            .pt(px(if bot.owned { 20. } else { 6. }))
                            .child(if settings {
                                self.render_bot_fields(cx).into_any_element()
                            } else {
                                self.render_sharing(bot, cx).into_any_element()
                            })),
                    )
                    .when(bot.owned, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .child(fade_top(theme::modal_bg(), 16.)),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::modal_bg(), 18.)),
                    ),
            )
            .when(settings, |el| el.child(self.bot_dialog_footer(bot, cx)));
        let backdrop = div()
            .id("bot-dialog-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::modal_backdrop())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(20.))
            .on_click(cx.listener(|app, _, _, cx| {
                app.overlay = Overlay::None;
                cx.notify();
                cx.stop_propagation();
            }))
            .child(frame.panel(content));
        frame.surface(backdrop).into_any_element()
    }

    fn bot_dialog_header(&self, bot: &boots_client::Bot, cx: &Context<Self>) -> impl IntoElement {
        let (access, glyph) = bot_access(bot);
        let count = self
            .members
            .iter()
            .filter(|m| m.shares.contains(&bot.id))
            .count();
        let access = if bot.owned && bot.shared && !bot.is_global && count > 0 {
            format!(
                "Shared with {count} {}",
                if count == 1 { "person" } else { "people" }
            )
        } else {
            access.to_owned()
        };
        let fg = if bot.shared {
            theme::pr_open_green()
        } else {
            theme::text_secondary()
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .flex_shrink_0()
            .p(px(22.))
            .child(Avatar::new(
                self.selected_bot_shape(),
                self.selected_bot_raw_accent(),
                44.,
                AvatarMotion::Static,
            ))
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(21.))
                            .line_height(px(27.))
                            .child(bot.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(theme::CAPTION))
                            .line_height(px(19.))
                            .text_color(fg)
                            .child(icons::icon(glyph, 14., fg))
                            .child(access),
                    ),
            )
            .child(modal_close(
                "bot-dialog-close",
                cx.listener(|app, _, _, cx| {
                    app.overlay = Overlay::None;
                    cx.notify();
                }),
            ))
    }

    fn bot_dialog_footer(&self, bot: &boots_client::Bot, cx: &Context<Self>) -> impl IntoElement {
        let accent = self.effective_accent();
        let archive_id = bot.id.clone();
        let delete_id = bot.id.clone();
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(8.))
            .border_t_1()
            .border_color(theme::border_card())
            .px(px(22.))
            .py(px(16.))
            .when(bot.owned, |row| {
                row.child(compact_button(
                    "bot-archive",
                    "Archive bot",
                    None,
                    !self.saving_bot && !self.streaming,
                    cx.listener(move |app, _, window, cx| {
                        app.confirm_remove_bot(archive_id.clone(), false, window, cx);
                    }),
                ))
                .child(danger_button(
                    "bot-delete",
                    "Delete bot",
                    cx.listener(move |app, _, window, cx| {
                        app.confirm_remove_bot(delete_id.clone(), true, window, cx);
                    }),
                ))
            })
            .child(div().flex_1())
            .child(compact_button(
                "bot-save",
                if self.saving_bot { "Saving…" } else { "Save changes" },
                Some(accent),
                !self.saving_bot,
                cx.listener(|app, _, _, cx| app.save_active_bot(cx)),
            ))
    }

    fn render_bot_fields(&self, cx: &Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let colors = cx.entity();
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(line_input::labeled_field(
                "Bot name",
                self.edit_name_field.clone(),
            ))
            .child(line_input::labeled_field(
                "Instructions",
                self.edit_instructions_field.clone(),
            ))
            .child(avatar_picker_panel(
                "bot-settings",
                false,
                self.edit_shape,
                &self.edit_color_hex,
                move |shape, _, cx| view.update(cx, |app, cx| app.set_active_bot_shape(shape, cx)),
                move |hex, _, cx| colors.update(cx, |app, cx| app.set_active_bot_color(hex, cx)),
            ))
            .when(self.server_available(), |el| el.child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(line_input::labeled_field(
                                "Model",
                                self.edit_chat_model_field.clone(),
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(line_input::labeled_field(
                                "Helper model",
                                self.edit_sub_model_field.clone(),
                            )),
                    ),
            ))
    }

    fn render_settings_usage(&self) -> impl IntoElement {
        let bots_count = self.bots.len();
        let all_sessions = self.all_sessions_count;
        let current_msgs = self.messages.len();

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(settings_group_title("Overview"))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .child(stat_tile("Bots", bots_count.to_string(), None))
                    .child(stat_tile("Chats", all_sessions.to_string(), None))
                    .child(stat_tile(
                        "Current chat",
                        format!("{current_msgs}"),
                        Some(self.selected_bot_name().to_string()),
                    )),
            )
            .child(settings_group_title("Server"))
            .child(rail_card(vec![settings_row(
                "Connected to",
                None,
                false,
                div()
                    .text_size(px(theme::CAPTION))
                    .text_color(theme::text_secondary())
                    .child(self.server_host())
                    .into_any_element(),
            )]))
    }
}

impl BootsApp {
    pub(crate) fn render_bot_removal(
        &self,
        request: &crate::app::BotRemoval,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let (title, label, icon, fill, detail) = if request.permanent {
            (
                "Delete bot",
                "Delete permanently",
                icons::IconName::Trash,
                rgb(0xc73540).into(),
                "This permanently deletes the bot and all its chats, routines and bot memories for everyone. This cannot be undone.",
            )
        } else {
            (
                "Archive bot",
                "Archive bot",
                icons::IconName::Archive,
                theme::accent_surface(self.effective_accent()),
                "The bot will disappear from everyone’s bot list. Its chats, routines and memories will stay on the server.",
            )
        };
        let hover_fill = if request.permanent {
            rgb(0xda404a).into()
        } else {
            theme::accent_button(self.effective_accent())
        };
        let panel = div()
            .id("bot-removal-panel")
            .track_focus(&request.focus)
            .on_click(|_, _, cx| cx.stop_propagation())
            .w_full()
            .max_w(px(420.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(24.))
            .rounded(px(20.))
            .shadow_lg()
            .bg(theme::modal_bg())
            .border_1()
            .border_color(theme::border_card())
            .text_color(theme::text_primary())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(icons::icon(
                        icon,
                        22.,
                        if request.permanent {
                            theme::danger_text()
                        } else {
                            fill
                        },
                    ))
                    .text_size(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(px(15.))
                    .line_height(px(21.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(request.name.clone()),
                    )
                    .child(div().text_color(theme::text_secondary()).child(detail)),
            )
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(10.))
                    .child(compact_button(
                        "cancel-bot-removal",
                        "Cancel",
                        None,
                        true,
                        cx.listener(|app, _, window, cx| app.dismiss_removal(window, cx)),
                    ))
                    .child(
                        div()
                            .id("confirm-bot-removal")
                            .button(label)
                            .rounded_full()
                            .px(px(16.))
                            .py(px(8.))
                            .bg(fill)
                            .text_color(theme::user_bubble_text())
                            .text_size(px(theme::LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|style| style.bg(hover_fill))
                            .on_click(cx.listener(|app, _, window, cx| {
                                cx.stop_propagation();
                                app.remove_confirmed_bot(window, cx);
                            }))
                            .child(label),
                    ),
            );
        div()
            .id("bot-removal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::modal_backdrop())
            .flex()
            .items_center()
            .justify_center()
            .p(px(20.))
            .on_click(cx.listener(|app, _, window, cx| {
                cx.stop_propagation();
                app.dismiss_removal(window, cx);
            }))
            .child(panel)
    }
}
