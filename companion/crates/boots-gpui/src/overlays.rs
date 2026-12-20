use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Context, FontWeight, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, ease_out_quint, linear_color_stop, linear_gradient,
    prelude::*, px, rgb, transparent_black,
};

use crate::app::{BootsApp, BotProfileTab, Overlay, SettingsTab};
use crate::avatars::{Avatar, AvatarMotion, BlobShape};
use crate::icons;
use crate::line_input;
use crate::prefs::{AccentMode, DEFAULT_RIGHT_RAIL_WIDTH, DEFAULT_SIDEBAR_WIDTH};
use crate::theme;
use crate::widgets::{
    avatar_picker_panel, circle_button, color_swatch, compact_button, danger_button, modal_close,
    panel, rail_card, session_row, settings_group_title, settings_nav_item, settings_row,
    stat_tile, tab_pill, toggle_switch,
};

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
    pub(crate) fn render_bot_profile(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let bot_name = self.selected_bot_name();
        let raw_accent = self.selected_bot_raw_accent();
        let accent = self.effective_accent();
        let edit_color = theme::parse_hex_color(&self.edit_color_hex).unwrap_or(raw_accent);
        let edit_shape = self.edit_shape;
        let model_label = self.effective_chat_model();
        let profile_tab = self.bot_profile_tab;
        let settings_selected = profile_tab == BotProfileTab::Settings;
        let connectors_selected = profile_tab == BotProfileTab::Connectors;
        let knowledge_selected = profile_tab == BotProfileTab::Knowledge;
        let server_host = self.server_host();
        let health_label = self
            .health_status
            .clone()
            .unwrap_or_else(|| "Tap to verify".into());
        let saving = self.saving_bot;
        let confirming_archive = self.confirm_archive_bot_id.as_deref().is_some()
            && self.confirm_archive_bot_id == self.selected_bot_id;

        let edit_name = self.edit_name_field.clone();
        let edit_instr = self.edit_instructions_field.clone();
        let edit_chat = self.edit_chat_model_field.clone();
        let edit_sub = self.edit_sub_model_field.clone();
        let edit_color_hex = self.edit_color_hex.clone();
        let view = cx.entity();
        let view_color = cx.entity();
        let sessions = self.sessions.clone();
        let active_sid = self.session_id.clone();
        let memories = self.memories.clone();
        let new_memory_field = self.new_memory_field.clone();
        let adding_memory = self.adding_memory;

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
                    .size_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    // The avatar straddles the cover and the profile body.
                    .child(
                        div()
                            .relative()
                            .flex_shrink_0()
                            .w_full()
                            .h(px(152.))
                            .child(profile_cover(edit_color))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(10.))
                                    .right(px(12.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(compact_button(
                                        "bp-save-top",
                                        if saving { "Saving…" } else { "Save" },
                                        Some(accent),
                                        !saving,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_active_bot(cx);
                                        }),
                                    ))
                                    .child(compact_button(
                                        "bp-share",
                                        "Share",
                                        None,
                                        true,
                                        cx.listener(|this, _, _, cx| {
                                            this.copy_conversation(cx);
                                        }),
                                    ))
                                    .child(circle_button(
                                        "bp-close",
                                        icons::IconName::X,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.bot_profile_open = false;
                                            this.confirm_archive_bot_id = None;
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
                                        edit_shape,
                                        edit_color,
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
                            .max_w(px(960.))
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
                                                icons::IconName::Lock,
                                                17.,
                                                theme::text_muted(),
                                            ))
                                            .child(format!("Private · {model_label}")),
                                    ),
                            )
                            // Segmented tabs: Settings | Connectors | Knowledge
                            .child(
                                div()
                                    .pt(px(16.))
                                    .pb(px(6.))
                                    .pl(px(4.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(tab_pill(
                                        "bp-tab-settings",
                                        "Settings",
                                        settings_selected,
                                        true,
                                        cx.listener(|this, _, _, cx| {
                                            this.bot_profile_tab = BotProfileTab::Settings;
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
                                            this.fetch_memories(cx);
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .when(settings_selected, |col| {
                                col.child(settings_group_title("Identity"))
                                    .child(
                                        panel().p(px(14.))
                                            .gap(px(12.))
                                            .child(line_input::labeled_field("Name", edit_name))
                                            .child(avatar_picker_panel(
                                                "bp",
                                                true,
                                                edit_shape,
                                                &edit_color_hex,
                                                move |shape, _, cx| {
                                                    view.update(cx, |this, cx| {
                                                        this.set_active_bot_shape(shape, cx);
                                                    });
                                                },
                                                move |hex, _, cx| {
                                                    view_color.update(cx, |this, cx| {
                                                        this.set_active_bot_color(hex, cx);
                                                    });
                                                },
                                            )),
                                    )
                                    .child(settings_group_title("Models"))
                                    .child(
                                        panel().p(px(14.))
                                            .gap(px(12.))
                                            .child(line_input::labeled_field(
                                                "Model",
                                                edit_chat,
                                            ))
                                            .child(line_input::labeled_field(
                                                "Helper model",
                                                edit_sub,
                                            ))
                                            .child(
                                                div()
                                                    .pt(px(2.))
                                                    .flex()
                                                    .flex_row()
                                                    .justify_end()
                                                    .child(compact_button(
                                                        "bp-save-bot",
                                                        if saving {
                                                            "Saving…"
                                                        } else {
                                                            "Save changes"
                                                        },
                                                        Some(accent),
                                                        !saving,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.save_active_bot(cx);
                                                        }),
                                                    )),
                                            ),
                                    )
                                    .child(settings_group_title("Server"))
                                    .child(rail_card(vec![
                                        settings_row(
                                            "This Mac",
                                            Some("Boots for Mac"),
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
                                    .child(settings_group_title("Access"))
                                    .child(rail_card(vec![settings_row(
                                        "Remove bot",
                                        Some("Hide this bot from your sidebar."),
                                        false,
                                        danger_button(
                                            "bp-archive-bot",
                                            if confirming_archive {
                                                "Confirm"
                                            } else {
                                                "Remove"
                                            },
                                            cx.listener(|this, _, _, cx| {
                                                this.archive_active_bot(cx);
                                            }),
                                        )
                                        .into_any_element(),
                                    )]))
                            })
                            .when(connectors_selected, |col| {
                                col.child(self.render_bot_connectors_tab(accent, cx))
                            })
                            .when(knowledge_selected, |col| {
                                col.child(settings_group_title("Instructions"))
                                    .child(
                                        panel().p(px(14.))
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .text_size(px(theme::CAPTION))
                                                    .line_height(px(17.))
                                                    .text_color(theme::text_muted())
                                                    .child(
                                                        "Tell this bot how to reply and what to focus on.",
                                                    ),
                                            )
                                            .child(edit_instr)
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_end()
                                                    .child(compact_button(
                                                        "bp-save-instr",
                                                        if saving {
                                                            "Saving…"
                                                        } else {
                                                            "Save instructions"
                                                        },
                                                        Some(accent),
                                                        !saving,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.save_active_bot(cx);
                                                        }),
                                                    )),
                                            ),
                                    )
                                    .child(settings_group_title("Memory"))
                                    .child(
                                        panel()
                                            .p(px(14.))
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .text_size(px(theme::CAPTION))
                                                    .line_height(px(17.))
                                                    .text_color(theme::text_muted())
                                                    .child(
                                                        "Durable facts extracted from chats and injected into prompts automatically.",
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .child(div().flex_1().min_w(px(0.)).child(new_memory_field))
                                                    .child(compact_button(
                                                        "bp-add-memory",
                                                        if adding_memory { "Saving…" } else { "Add" },
                                                        Some(accent),
                                                        !adding_memory,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.add_memory(cx);
                                                        }),
                                                    )),
                                            )
                                            .when(memories.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .pt(px(4.))
                                                        .text_size(px(theme::CAPTION))
                                                        .text_color(theme::text_muted())
                                                        .child("No memories saved yet."),
                                                )
                                            })
                                            .children(memories.iter().enumerate().map(|(mi, mem)| {
                                                let del_id = mem.id.clone();
                                                let cat_label = match mem.category.as_str() {
                                                    "preference" => "Preference",
                                                    "project" => "Project",
                                                    "instruction" => "Instruction",
                                                    _ => "Fact",
                                                };
                                                div()
                                                    .w_full()
                                                    .pt(px(8.))
                                                    .when(mi > 0, |el| {
                                                        el.border_t_1().border_color(theme::border_card())
                                                    })
                                                    .flex()
                                                    .flex_row()
                                                    .items_start()
                                                    .justify_between()
                                                    .gap(px(10.))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(3.))
                                                            .child(
                                                                div()
                                                                    .text_size(px(13.))
                                                                    .line_height(px(18.))
                                                                    .text_color(theme::text_primary())
                                                                    .child(mem.content.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(6.))
                                                                    .child(
                                                                        div()
                                                                            .px(px(6.))
                                                                            .py(px(1.))
                                                                            .rounded(px(5.))
                                                                            .bg(theme::code_chip_bg())
                                                                            .text_size(px(11.))
                                                                            .text_color(theme::code_chip_text())
                                                                            .child(cat_label),
                                                                    )
                                                                    .when(mem.bot_id.is_none(), |el| {
                                                                        el.child(
                                                                            div()
                                                                                .text_size(px(11.))
                                                                                .text_color(theme::text_muted())
                                                                                .child("Global"),
                                                                        )
                                                                    }),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(format!("mem-del-{}", mem.id))
                                                            .w(px(24.))
                                                            .h(px(24.))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .rounded_full()
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(theme::danger_bg()))
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.delete_memory_by_id(del_id.clone(), cx);
                                                            }))
                                                            .child(icons::icon(
                                                                icons::IconName::Trash,
                                                                14.,
                                                                theme::text_muted(),
                                                            )),
                                                    )
                                            })),
                                    )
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
                                                    is_active,
                                                    accent,
                                                    cx.listener(move |this, _, _, cx| {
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
                    ),
            )
    }

    // -----------------------------------------------------------------------
    // Create bot
    // -----------------------------------------------------------------------
    pub(crate) fn render_create_bot_modal(
        &mut self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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

        div()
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
            .on_click(cx.listener(|this, _, _, cx| {
                this.overlay = Overlay::None;
                cx.notify();
            }))
            .child(
                div()
                    .id("create-bot-card")
                    .w_full()
                    .max_w(px(442.))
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
                            .w_full()
                            .py(px(if compact { 0. } else { 4. }))
                            .flex()
                            .justify_center()
                            .child(Avatar::new(
                                shape,
                                preview_color,
                                if compact { 44. } else { 84. },
                                AvatarMotion::Idle,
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
                            )),
                    )
                    // Footer buttons
                    .child(
                        div()
                            .w_full()
                            .pt(px(4.))
                            .flex()
                            .flex_row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("cb-cancel")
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
                                        el.cursor_pointer()
                                            .hover(move |s| {
                                                s.bg(theme::accent_button(preview_color))
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.submit_create_bot(cx);
                                            }))
                                    })
                                    .child(if creating { "Creating…" } else { "Create" }),
                            ),
                    )
                    .with_animation(
                        "create-bot-in",
                        Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint()),
                        |el, delta| el.opacity(delta).mt(px(14. * (1. - delta))),
                    ),
            )
            .with_animation(
                "create-bot-bg-in",
                Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta),
            )
    }

    // -----------------------------------------------------------------------
    // Settings
    // -----------------------------------------------------------------------
    pub(crate) fn render_settings_modal(
        &mut self,
        tab: SettingsTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let accent = self.effective_accent();
        let tab_title = match tab {
            SettingsTab::General => "General",
            SettingsTab::Account => "Account",
            SettingsTab::Connectors => "Connectors",
            SettingsTab::Models => "Models",
            SettingsTab::Bot => "Bot",
            SettingsTab::Usage => "Usage",
        };

        let content: gpui::AnyElement = match tab {
            SettingsTab::General => self.render_settings_general(accent, cx).into_any_element(),
            SettingsTab::Account => self.render_settings_account(accent, cx).into_any_element(),
            SettingsTab::Connectors => self
                .render_settings_connectors(accent, cx)
                .into_any_element(),
            SettingsTab::Models => self.render_settings_models(accent, cx).into_any_element(),
            SettingsTab::Bot => self.render_settings_bot(accent, cx).into_any_element(),
            SettingsTab::Usage => self.render_settings_usage().into_any_element(),
        };

        let settings_focus = self.settings_focus.clone();
        let shell_focus = settings_focus.clone();

        div()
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
                this.confirm_archive_bot_id = None;
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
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
                                    cx.notify();
                                }),
                            ))
                            .child(settings_nav_item(
                                "sn-connectors",
                                icons::IconName::Plug,
                                "Connectors",
                                tab == SettingsTab::Connectors,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Overlay::Settings(SettingsTab::Connectors);
                                    this.fetch_connectors(cx);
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
                                    this.fetch_model_settings(cx);
                                    cx.notify();
                                }),
                            ))
                            .child(settings_nav_item(
                                "sn-bot",
                                icons::IconName::Robot,
                                "Bot",
                                tab == SettingsTab::Bot,
                                cx.listener(|this, _, _, cx| {
                                    this.sync_edit_fields_from_selected_bot(cx);
                                    this.overlay = Overlay::Settings(SettingsTab::Bot);
                                    cx.notify();
                                }),
                            ))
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
                                            this.confirm_archive_bot_id = None;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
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
                                    .child(content),
                            ),
                    )
                    .with_animation(
                        "settings-modal-in",
                        Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint()),
                        |el, delta| el.opacity(delta).mt(px(14. * (1. - delta))),
                    ),
            )
            .with_animation(
                "settings-bg-in",
                Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta),
            )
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
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_full()
                    .bg(if is_auto {
                        rgb(0xf5f5f5)
                    } else {
                        rgb(0x303030)
                    })
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_auto {
                        theme::chat_bg()
                    } else {
                        theme::text_secondary()
                    })
                    .cursor_pointer()
                    .when(!is_auto, |el| el.hover(|s| s.bg(theme::hover_strong())))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefs.accent_mode = AccentMode::BotColor;
                        this.prefs.save();
                        this.sync_composer_theme(cx);
                        cx.notify();
                    }))
                    .child("Auto")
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
                    "Send with ⌘↩",
                    Some("Enter alone won’t send a message"),
                    false,
                    toggle_switch(
                        "set-cmd-enter",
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
                    .child(div().flex().justify_end().child(compact_button(
                        "acc-save-name",
                        "Save name",
                        Some(accent),
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.save_display_name(cx);
                        }),
                    ))),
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
                Some("Disconnect this Mac from your server."),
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
            .child(settings_group_title("Defaults"))
            .child(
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
            .child(settings_group_title("Task models"))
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
            }))
    }

    fn render_settings_bot(
        &mut self,
        accent: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.selected_bot().is_none() {
            return div()
                .py(px(24.))
                .text_size(px(13.))
                .text_color(theme::text_muted())
                .child("No bot selected. Create one using the + button in the sidebar.")
                .into_any_element();
        }

        let name_field = self.edit_name_field.clone();
        let instr_field = self.edit_instructions_field.clone();
        let chat_field = self.edit_chat_model_field.clone();
        let sub_field = self.edit_sub_model_field.clone();
        let shape = self.edit_shape;
        let color_hex = self.edit_color_hex.clone();
        let saving = self.saving_bot;
        let confirming = self.confirm_archive_bot_id.is_some()
            && self.confirm_archive_bot_id == self.selected_bot_id;
        let view_s = cx.entity();
        let view_c = cx.entity();

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(settings_group_title("Identity & Avatar"))
            .child(
                panel()
                    .p(px(14.))
                    .gap(px(12.))
                    .child(line_input::labeled_field("Bot name", name_field))
                    .child(line_input::labeled_field("Instructions", instr_field))
                    .child(avatar_picker_panel(
                        "sb",
                        true,
                        shape,
                        &color_hex,
                        move |sh: BlobShape, _, cx| {
                            view_s.update(cx, |this, cx| {
                                this.set_active_bot_shape(sh, cx);
                            });
                        },
                        move |hex: &'static str, _, cx| {
                            view_c.update(cx, |this, cx| {
                                this.set_active_bot_color(hex, cx);
                            });
                        },
                    )),
            )
            .child(settings_group_title("Models"))
            .child(
                panel()
                    .p(px(14.))
                    .gap(px(12.))
                    .child(line_input::labeled_field("Model", chat_field))
                    .child(line_input::labeled_field("Helper model", sub_field))
                    .child(div().flex().justify_end().child(compact_button(
                        "sb-save-bot",
                        if saving { "Saving…" } else { "Save" },
                        Some(accent),
                        !saving,
                        cx.listener(|this, _, _, cx| {
                            this.save_active_bot(cx);
                        }),
                    ))),
            )
            .child(settings_group_title("Access"))
            .child(rail_card(vec![settings_row(
                "Remove bot",
                Some("Hide this bot from your sidebar."),
                false,
                danger_button(
                    "sb-archive-bot",
                    if confirming { "Confirm" } else { "Remove" },
                    cx.listener(|this, _, _, cx| {
                        this.archive_active_bot(cx);
                    }),
                )
                .into_any_element(),
            )]))
            .into_any_element()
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
