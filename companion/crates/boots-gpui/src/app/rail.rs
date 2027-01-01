//! The right panel: chats, routines, connectors, actions and saved prompts.

use crate::a11y::Control;
use super::*;

type Column = gpui::Stateful<gpui::Div>;

impl BootsApp {
    pub(super) fn render_rail(
        &self,
        panes: &PaneWidths,
        shown: f32,
        page: Page,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sessions_tab = self.right_rail_tab == RightRailTab::Sessions;
        let content = div()
            .id(if sessions_tab {
                "chats-scroll"
            } else {
                "library-scroll"
            })
            .size_full()
            .overflow_y_scroll()
            .px(px(theme::GUTTER))
            .pt(px(10.))
            .pb(px(28.))
            .flex()
            .flex_col();
        let content = if sessions_tab {
            self.chats_tab(content, cx)
        } else {
            self.library_tab(content, cx)
        };
        div()
            .w(px(panes.rail))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::rail_bg())
            .child(right_rail_top_bar(
                cx.listener(|this, _, window, cx| {
                    this.open_settings(SettingsTab::General, window, cx);
                }),
            ).relative().right(px(panes.rail + 1. - panes.right_space)).opacity(shown))
            .child(rail_segmented_tabs(
                sessions_tab,
                cx.listener(|this, _, _, cx| {
                    this.right_rail_tab = RightRailTab::Sessions;
                    cx.notify();
                }),
                cx.listener(|this, _, _, cx| {
                    this.right_rail_tab = RightRailTab::Library;
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(page.content(content))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .child(fade_top(theme::rail_bg(), 10.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::rail_bg(), 28.)),
                    ),
            )
            .into_any_element()
    }

    fn chats_tab(&self, column: Column, cx: &mut Context<Self>) -> Column {
        let accent = self.effective_accent();
        column
            .child(self.session_list(cx))
            .child(self.render_routine_list(cx))
            .child(self.computer_card(self.selected_bot_shape(), self.selected_bot_raw_accent(), cx))
            .child(rail_section_header(
                "Connectors",
                Some(
                    div()
                        .id("rail-connectors-manage")
                        .button("Manage connectors")
                        .text_size(px(theme::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(accent)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.manage_connectors(window, cx);
                        }))
                        .child("Manage")
                        .into_any_element(),
                ),
            ))
            .child(rail_card(self.connector_rows(cx)))
            .child(rail_section_header("Actions", None))
            .child(rail_card(vec![
                rail_action_row(
                    "rail-act-new",
                    icons::IconName::MessagePlus,
                    "New chat",
                    false,
                    cx.listener(|this, _, _, cx| {
                        if let Some(bid) = this.selected_bot_id.clone() {
                            this.create_new_session_for_bot(&bid, cx);
                        }
                    }),
                ),
                rail_action_row(
                    "rail-act-edit",
                    icons::IconName::Settings,
                    if self.selected_bot().is_some_and(|b| b.owned) {
                        "Bot settings"
                    } else {
                        "Bot access"
                    },
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.open_bot_dialog(BotTab::Settings, window, cx);
                    }),
                ),
                rail_action_row(
                    "rail-act-copy",
                    icons::IconName::Copy,
                    "Copy transcript",
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.copy_conversation(cx);
                    }),
                ),
            ]))
            .when_some(self.selected_bot().filter(|b| b.owned), |el, bot| {
                let archive_id = bot.id.clone();
                let delete_id = bot.id.clone();
                el.child(panel().mt(px(10.)).children([
                    rail_action_row(
                        "rail-act-archive",
                        icons::IconName::Archive,
                        "Archive bot",
                        false,
                        cx.listener(move |app, _, window, cx| {
                            app.confirm_remove_bot(archive_id.clone(), false, window, cx);
                        }),
                    ),
                    rail_action_row(
                        "rail-act-delete",
                        icons::IconName::Trash,
                        "Delete bot",
                        true,
                        cx.listener(move |app, _, window, cx| {
                            app.confirm_remove_bot(delete_id.clone(), true, window, cx);
                        }),
                    ),
                ]))
            })
    }

    fn session_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let accent = self.effective_accent();
        let show_all = self.show_all_sessions;
        let visible_sessions = if show_all { self.sessions.len() } else { 4 };
        let has_more_sessions = self.sessions.len() > 4;
        let active_session_id = self.session_id.clone();
                panel()
                    .when(self.sessions.is_empty(), |el| {
                        el.child(
                            div()
                                .px(px(8.))
                                .py(px(10.))
                                .text_size(px(theme::CAPTION))
                                .text_color(theme::text_muted())
                                .child("No chats yet."),
                        )
                    })
                    .children(
                        self.sessions.iter().take(visible_sessions).map(
                            |sess| {
                                let is_active = active_session_id
                                    .as_deref()
                                    == Some(sess.id.as_str());
                                let open_id = sess.id.clone();
                                let del_id = sess.id.clone();
                                session_row(
                                    sess,
                                    self.selected_bot()
                                        .is_some_and(|b| b.owned),
                                    is_active,
                                    self.routines.unread_for_chat(&sess.id),
                                    accent,
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_existing_session(
                                            &open_id, cx,
                                        );
                                    }),
                                    cx.listener(move |this, _, _, cx| {
                                        this.delete_session_by_id(
                                            del_id.clone(),
                                            cx,
                                        );
                                    }),
                                )
                            },
                        ),
                    )
                    .when(has_more_sessions, |el| {
                        el.child(
                            div()
                                .id("sessions-show-more")
                                .button(if show_all { "Show fewer chats" } else { "Show more chats" })
                                .flex_shrink_0()
                                .w_full()
                                .py(px(7.))
                                .flex()
                                .justify_center()
                                .text_size(px(theme::CAPTION))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_muted())
                                .cursor_pointer()
                                .hover(|s| {
                                    s.text_color(theme::text_secondary())
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_all_sessions =
                                        !this.show_all_sessions;
                                    cx.notify();
                                }))
                                .child(if show_all {
                                    "Show less"
                                } else {
                                    "Show more"
                                }),
                        )
                    })
    }

    fn connector_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.connectors.is_empty() {
            vec![
                rail_action_row(
                    "rail-connect-apps",
                    icons::IconName::Plug,
                    "Connect apps",
                    false,
                    cx.listener(|this, _, window, cx| {
                        this.open_connectors(window, cx);
                    }),
                ),
            ]
        } else {
            self.connectors
                .iter()
                .enumerate()
                .map(|(i, conn)| {
                    let active = conn.enabled
                        && conn.enabled_for_bot
                        && conn.status == "connected";
                    let dot_color = if active {
                        theme::pr_open_green()
                    } else if conn.status == "error" {
                        theme::danger_text()
                    } else {
                        theme::text_faint()
                    };
                    let connector_id = conn.id.clone();
                    let radius = theme::radius_card() - px(1.);
                    div()
                        .id(format!("rail-conn-{}", conn.id))
                        .button(conn.label.clone())
                        .aria_description(if conn.enabled { conn.status.clone() } else { "Off".into() })
                        .w_full()
                        .px(px(12.))
                        .py(px(9.))
                        .when(i == 0, |row| row.rounded_t(radius))
                        .when(i + 1 == self.connectors.len(), |row| {
                            row.rounded_b(radius)
                        })
                        .when(i > 0, |el| {
                            el.border_t_1()
                                .border_color(theme::border_card())
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .cursor_pointer()
                        .hover(|s| {
                            s.bg(theme::surface_card_hover())
                        })
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.manage_connectors(window, cx);
                                this.expanded_connector_id = Some(connector_id.clone());
                            },
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
                                .child(connector_logo(&conn.provider, 18.))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(theme::CAPTION))
                                        .text_color(
                                            theme::text_primary(),
                                        )
                                        .child(conn.label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .size(px(7.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(dot_color),
                        )
                        .into_any_element()
                })
                .collect()
        }
    }

    fn library_tab(&self, column: Column, cx: &mut Context<Self>) -> Column {
        let accent = self.effective_accent();
        let adding_prompt = self.adding_prompt;
        let p_title_field = self.prompt_title_field.clone();
        let p_body_field = self.prompt_body_field.clone();
        let prompts = &self.prefs.saved_prompts;
        column
            .child(rail_section_header(
                "Quick prompts",
                Some(
                    div()
                        .id("lib-add-toggle")
                        .button(if adding_prompt { "Cancel" } else { "Add a prompt" })
                        .text_size(px(theme::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(accent)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.adding_prompt = !this.adding_prompt;
                            cx.notify();
                        }))
                        .child(if adding_prompt {
                            "Cancel"
                        } else {
                            "+ Add"
                        })
                        .into_any_element(),
                ),
            ))
            .when(adding_prompt, |el| {
                el.child(
                    panel()
                        .p(px(12.))
                        .gap(px(8.))
                        .child(line_input::labeled_field(
                            "Title",
                            p_title_field,
                        ))
                        .child(line_input::labeled_field(
                            "Prompt",
                            p_body_field,
                        ))
                        .child(compact_button(
                            "lib-save-prompt",
                            "Save prompt",
                            Some(accent),
                            true,
                            cx.listener(|this, _, _, cx| {
                                this.save_new_prompt(cx);
                            }),
                        )),
                )
            })
            .when(prompts.is_empty(), |el| {
                el.child(
                    div()
                        .px(px(6.))
                        .py(px(8.))
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_muted())
                        .child("No saved prompts yet."),
                )
            })
            .when(!prompts.is_empty(), |el| {
                el.child(
                    panel()
                        .when(adding_prompt, |s| s.mt(px(10.)))
                        .children(prompts.iter().map(|p| {
                            let body = p.body.clone();
                            let del_id = p.id.clone();
                            library_prompt_card(
                                p,
                                cx.listener(move |this, _, window, cx| {
                                    this.insert_prompt(
                                        body.clone(),
                                        window,
                                        cx,
                                    );
                                }),
                                cx.listener(move |this, _, _, cx| {
                                    this.delete_prompt(del_id.clone(), cx);
                                }),
                            )
                        })),
                )
            })
    }
}
