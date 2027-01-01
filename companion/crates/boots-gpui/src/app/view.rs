//! Puts the screens together.

use super::*;

pub(super) fn windows_caption(window: &Window) -> bool {
    cfg!(target_os = "windows") && !window.is_fullscreen()
}

pub(super) fn content_size(window: &Window) -> gpui::Size<gpui::Pixels> {
    let mut size = window.viewport_size();
    if windows_caption(window) {
        size.height -= px(crate::widgets::CAPTION_HEIGHT);
    }
    size
}

impl Render for BootsApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = match self.screen {
            Screen::Pairing => 0,
            Screen::Main if self.desktop.is_some() => 2,
            Screen::Main => 1,
        };
        let page = Page::switch("screen", screen, window, cx);
        let content = match self.screen {
            Screen::Pairing => self.render_pairing(window, cx).into_any_element(),
            Screen::Main if self.desktop.is_some() => self.render_desktop(window, cx).into_any_element(),
            Screen::Main => self.render_main(window, cx).into_any_element(),
        };
        let page = page.content(div().size_full().child(content));
        let bars = self.update_bars(cx);
        if !windows_caption(window) && bars.is_empty() {
            return page;
        }
        div().size_full().flex().flex_col().bg(theme::app_bg())
            .when(windows_caption(window), |el| {
                el.child(crate::widgets::windows_caption(window.is_maximized()))
            })
            .child(div().relative().flex_1().min_h(px(0.)).overflow_hidden().child(page))
            .children(bars)
            .into_any_element()
    }
}

impl BootsApp {
    pub(super) fn render_pairing(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .font_family("Instrument Sans")
            .text_size(px(theme::LABEL))
            .line_height(px(20.))
            .child(self.render_pairing_card(cx))
    }

    pub(super) fn render_main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = if self.overlay != Overlay::None {
            Layer::Modal(self.overlay)
        } else if let Some(menu) = &self.bot_menu {
            menu.clone()
        } else if self.profile_menu_open {
            Layer::Profile
        } else if self.composer_plus_open {
            Layer::Plus
        } else if self.composer_prompts_open {
            Layer::Prompts
        } else if self.provider_settings.picker.open {
            Layer::Models
        } else {
            Layer::Hidden
        };
        let (layer, frame) = self.presence.render(target, window, cx);
        let selected = self.selected_bot_id.clone();
        // A completed reply is read once its chat is visible at the bottom.
        if window.is_window_active()
            && self.overlay == Overlay::None
            && !self.bot_profile_open
            && self.chat_at_bottom()
            && let Some(id) = &selected
        {
            self.unread_bots.remove(id);
            self.mark_visible_routines_read(cx);
        }
        let composer_field = self.composer_field.clone();
        let search_field = self.search_field.clone();
        let streaming = self.streaming;
        let has_text = !composer_field.read(cx).content.trim().is_empty()
            || self.pending_choices().is_some_and(Choices::has_answer);
        let composer_focused = composer_field.read(cx).focus_handle(cx).is_focused(window);
        let sessions_tab = self.right_rail_tab == RightRailTab::Sessions;
        let sidebar_open = self.prefs.sidebar_open;
        let rail_open = self.prefs.right_rail_open && !self.bot_profile_open;
        let left = crate::motion::slide("left-drawer", sidebar_open, window, cx);
        let right = crate::motion::slide("right-drawer", rail_open, window, cx);
        let rail_page = if rail_open && right == 1. {
            Page::switch("rail-tab", self.right_rail_tab as usize, window, cx)
        } else {
            Page::default()
        };
        let chat_page = Page::switch("conversation", self.session_request_seq as usize, window, cx);
        let search_open = self.search_open;
        let query = search_field.read(cx).text().trim().to_lowercase();
        let viewport = content_size(window);
        let sidebar_pref = if self.bot_profile_open {
            self.prefs.sidebar_width.min(viewport.width.as_f32() - 460.)
        } else {
            self.prefs.sidebar_width
        };
        let panes = PaneWidths::fit(
            viewport.width.as_f32(),
            sidebar_pref,
            self.prefs.right_rail_width,
            left,
            right,
        );
        let sidebar_w = panes.sidebar;
        let right_w = panes.rail;
        let tile_width = ((sidebar_w - 24.) / 3.).floor().min(100.);
        let chat_inset = theme::GUTTER.max(((panes.chat - 880.) / 2.).floor());
        let message_width = panes.chat - 2. * chat_inset;
        let accent = self.effective_accent();
        let compact = self.prefs.compact_messages;

        let bot_list = self.render_groups(&query, window, cx);
        let pinned_bots = self.pinned_bots_list();
        let tile_right = self
            .hovered_pinned_bot_id
            .as_ref()
            .and_then(|id| pinned_bots.iter().position(|(_, bot)| &bot.id == id))
            .map(|i| 8. + (i + 1) as f32 * (tile_width + 4.));
        let hovered_pinned = self.hovered_pinned_bot_id.as_deref().and_then(|hid| {
            self.bots
                .iter()
                .enumerate()
                .find(|(_, b)| b.id == hid)
                .map(|(idx, b)| {
                    (
                        b.name.clone(),
                        BlobShape::from_bot(b.avatar_shape.as_deref(), &b.id, idx),
                        theme::bot_accent_for_index(idx, b.accent_color.as_deref()),
                        self.bot_preview(b),
                    )
                })
        });

        // -------------------------------------------------------------------
        // Left sidebar
        // -------------------------------------------------------------------
        let sidebar = div()
            .relative()
            .w(px(sidebar_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::sidebar_bg())
            .child(sidebar_top_bar(
                search_open,
                cx.listener(|this, _, window, cx| {
                    this.search_open = !this.search_open;
                    if this.search_open {
                        let focus = this.search_field.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                    } else {
                        this.search_field.update(cx, |f, cx| f.clear(cx));
                    }
                    cx.notify();
                }),
                cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                    this.open_group_editor("", event.position(), window, cx);
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_create_bot_modal(window, cx);
                }),
            ).relative().left(px(sidebar_w + 1. - panes.left_space)).opacity(left))
            .when(search_open, |col| {
                col.child(sidebar_search_input(
                    search_field,
                    cx.listener(|this, _, _, cx| {
                        this.search_field.update(cx, |f, cx| f.clear(cx));
                        this.search_open = false;
                        cx.notify();
                    }),
                ))
            })
            .when(!pinned_bots.is_empty() && query.is_empty(), |col| {
                col.child(
                    div()
                        .px(px(8.))
                        .py(px(8.))
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_start()
                        .justify_start()
                        .gap(px(4.))
                        .children(pinned_bots.iter().map(|(orig_idx, bot)| {
                            let menu_id = bot.id.clone();
                            let bot_id = bot.id.clone();
                            let hover_id = bot.id.clone();
                            let name = bot.label();
                            let shape = BlobShape::from_bot(
                                bot.avatar_shape.as_deref(),
                                &bot.id,
                                *orig_idx,
                            );
                            let color =
                                theme::bot_accent_for_index(*orig_idx, bot.accent_color.as_deref());
                            let show_dot = self.unread_bots.contains(&bot.id)
                                || self.routines.unread_for_bot(&bot.id);
                            pinned_bot_tile(
                                bot_id.clone(),
                                name,
                                tile_width,
                                shape,
                                color,
                                show_dot,
                                cx.listener(move |this, event, _, cx| {
                                    this.show_bot_menu(menu_id.clone(), event, cx);
                                }),
                                cx.listener(move |this, _, _, cx| {
                                    this.bot_action(bot_id.clone(), BotAction::Open, cx);
                                }),
                                cx.listener(move |this, is_hovered: &bool, _, cx| {
                                    if *is_hovered {
                                        this.hovered_pinned_bot_id = Some(hover_id.clone());
                                    } else if this.hovered_pinned_bot_id.as_deref()
                                        == Some(hover_id.as_str())
                                    {
                                        this.hovered_pinned_bot_id = None;
                                    }
                                    cx.notify();
                                }),
                            ).when(self.selected_bot_id.as_ref() == Some(&bot.id), |tile| {
                                tile.bg(theme::selected_bg())
                            }).on_drag(
                                groups::Moving::Bot(bot.id.clone()),
                                self.start_drag(bot.label(), Some((shape, color)), cx),
                            )
                        })),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(bot_list)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::sidebar_bg(), 34.)),
                    ),
            )
            .child(profile_footer(
                self.members
                    .iter()
                    .find(|member| member.me)
                    .map(|member| member.avatar.trim())
                    .filter(|avatar| !avatar.is_empty())
                    .map(str::to_owned),
                self.prefs.user_initials(),
                self.prefs.display_name.clone(),
                self.profile_menu_open,
                cx.listener(|this, _, _, cx| {
                    this.profile_menu_open = !this.profile_menu_open;
                    this.composer_plus_open = false;
                    this.composer_prompts_open = false;
                    cx.notify();
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_connectors(window, cx);
                }),
            ));

        // -------------------------------------------------------------------
        // Center chat pane
        // -------------------------------------------------------------------
        let bot_name = self.selected_bot_name();
        let bot_instructions = self.selected_bot_instructions();
        let shape = self.selected_bot_shape();
        let raw_bot_accent = self.selected_bot_raw_accent();
        let effective_model = self.effective_chat_model();
        let messages = &self.messages;
        let animate = !cx.reduce_motion() && window.is_window_active();
        let turn = crate::motion::Turn::render(
            &mut self.turn_motion,
            messages.last().map_or("", |line| line.text.as_str()),
            streaming,
            animate,
            window,
            cx,
        );
        let last_assistant_idx = messages.iter().rposition(|m| m.role == Role::Assistant);
        let react_idx = self.react_menu_idx;
        let more_idx = self.more_menu_idx;
        let speaking_idx = self.speech_child.as_ref().map(|(i, _)| *i);
        let active_sid_copy = self.session_id.clone().unwrap_or_default();
        let session_label = self
            .session_id
            .as_deref()
            .and_then(|sid| self.sessions.iter().find(|s| s.id == sid))
            .and_then(|s| s.title.clone())
            .unwrap_or_else(|| format!("Conversation with {bot_name}"));

        let message_rows: Vec<_> = messages
            .iter()
            .enumerate()
            .map(|(idx, line)| {
                let is_user = line.role == Role::User;
                let grouped_prev = idx > 0
                    && line.routine.is_none()
                    && messages[idx - 1].role == line.role
                    && messages[idx - 1].author == line.author;
                let show_actions = Some(idx) == last_assistant_idx && !streaming;
                let msg_id_str = format!(
                    "{active_sid_copy}:{}",
                    line.seq
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("local-{idx}"))
                );
                let view_rx = cx.entity();
                let memory_view = cx.entity();
                let photo_view = cx.entity();
                let exchange = line.dialogue.as_ref().map(|d| self.exchange_link(idx, d, message_width, cx));
                let vault_card = self.vault_card(idx, line, cx);
                let row = chat_message_row(
                    MessageRow {
                        selection: crate::widgets::BubbleSelection::new(&msg_id_str, window, cx),
                        routine: line.routine.as_ref(),
                        author: line
                            .author
                            .clone()
                            .filter(|_| self.selected_bot().is_some_and(|b| b.shared)),
                        choices: line
                            .choices
                            .as_ref()
                            .filter(|_| !streaming && idx + 1 == messages.len())
                            .map(|q| q.render(accent, cx)),
                        idx,
                        available_width: message_width,
                        is_user,
                        text: line.text.clone(),
                        images: &line.images,
                        reactions: &line.reactions,
                        tool_calls: if exchange.is_some() || vault_card.is_some() { &[] } else { &line.tool_calls },
                        tools_expanded: line.tools_expanded,
                        accent,
                        grouped_with_prev: grouped_prev,
                        grouped_with_next: messages.get(idx + 1).is_some_and(|next| {
                            next.routine.is_none() && next.role == line.role && next.author == line.author
                        }),
                        show_actions,
                        pending: streaming && idx + 1 == messages.len(),
                        shape,
                        animate_status: animate,
                        turn: turn.as_ref().filter(|_| {
                            messages.len() - idx == if is_user { 2 } else { 1 }
                        }),
                        compact,
                        react_menu_open: react_idx == Some(idx),
                        more_menu_open: more_idx == Some(idx),
                        speaking_this: speaking_idx == Some(idx),
                    },
                    move |_, window, cx| {
                        memory_view.update(cx, |app, cx| app.open_current_memory(window, cx));
                    },
                    cx.listener(move |this, _, _, cx| {
                        if let Some(line) = this.messages.get_mut(idx) {
                            line.tools_expanded = !line.tools_expanded;
                            cx.notify();
                        }
                    }),
                    cx.listener(move |this, _, _, cx| {
                        this.more_menu_idx = None;
                        this.react_menu_idx = if this.react_menu_idx == Some(idx) {
                            None
                        } else {
                            Some(idx)
                        };
                        cx.notify();
                    }),
                    move |emoji, _, cx| {
                        view_rx.update(cx, |this, cx| {
                            this.toggle_message_reaction(idx, emoji, cx);
                        });
                    },
                    cx.listener(move |this, _, window, cx| {
                        this.react_menu_idx = None;
                        this.more_menu_idx = None;
                        this.reply_preview = this.messages.get(idx).map(|line| line.text.clone());
                        this.sync_composer_theme(cx);
                        let focus = this.composer_field.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                        cx.notify();
                    }),
                    move |image, window, cx| {
                        photo_view.update(cx, |this, cx| {
                            if let Some(image) = this.messages.get(idx).and_then(|line| line.images.get(image)) {
                                this.open_photo(image.preview.clone(), window, cx);
                            }
                        });
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.react_menu_idx = None;
                        this.more_menu_idx = if this.more_menu_idx == Some(idx) {
                            None
                        } else {
                            Some(idx)
                        };
                        cx.notify();
                    }),
                    cx.listener(move |this, _, _, cx| {
                        this.more_menu_idx = None;
                        if let Some(line) = this.messages.get(idx) {
                            cx.write_to_clipboard(ClipboardItem::new_string(line.text.clone()));
                            this.show_toast("Message copied", cx);
                        }
                    }),
                    cx.listener(move |this, _, _, cx| {
                        this.more_menu_idx = None;
                        cx.write_to_clipboard(ClipboardItem::new_string(msg_id_str.clone()));
                        this.show_toast("Message ID copied", cx);
                    }),
                    cx.listener(move |this, _, _, cx| {
                        if let Some(line) = this.messages.get(idx) {
                            let text = line.text.clone();
                            this.toggle_speak_message(idx, &text, cx);
                        }
                    }),
                );
                if let Some(card) = vault_card {
                    div().w_full().flex_shrink_0()
                        .when(!line.text.is_empty(), |el| el.child(row))
                        .child(card).into_any_element()
                } else if let Some(link) = exchange {
                    div().w_full().flex_shrink_0().child(link)
                        .when(!line.text.is_empty() || line.choices.is_some(), |el| el.child(row))
                        .into_any_element()
                } else {
                    row.into_any_element()
                }
            })
            .collect();

        let running_routines = self.running_routine_notices(accent);
        let empty_chat = messages.is_empty() && running_routines.is_empty();
        let chat_body = div()
            .id("chat-messages")
            .track_scroll(&self.chat_scroll)
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .px(px(chat_inset))
            .pt(px(theme::TOOLBAR_HEIGHT + 12.))
            .pb(px(38.))
            .flex()
            .flex_col()
            .when(empty_chat, |el| {
                el.child(empty_chat_hero(
                    bot_name.clone(),
                    bot_instructions,
                    shape,
                    raw_bot_accent,
                    Some(effective_model.clone()),
                ))
            })
            .when(!empty_chat, |el| {
                el.child(context_divider(shape, raw_bot_accent, session_label))
                    .when(self.has_older, |el| {
                        el.child(
                            div().w_full().flex_shrink_0().flex().justify_center().pb(px(8.)).child(
                                compact_button(
                                    "load-older",
                                    "Load earlier messages",
                                    None,
                                    !streaming,
                                    cx.listener(|this, _, _, cx| this.load_older_messages(cx)),
                                ),
                            ),
                        )
                    })
                    .children(message_rows)
                    .children(running_routines)
            });

        let plus_menu_open = self.composer_plus_open;
        let prompts_open = self.composer_prompts_open;
        let models_open = self.provider_settings.picker.open;
        let saved_prompts = &self.prefs.saved_prompts;
        let reply_preview = self.reply_preview.clone();
        let attachments = &self.attachments;
        let view_att = cx.entity();
        let view_photo = cx.entity();

        let chat = div()
            .id("chat-pane")
            .relative()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .h_full()
            .bg(theme::chat_bg())
            .drag_over::<ExternalPaths>(move |s, _, _, _| {
                s.border_1().border_color(accent)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.attach_paths(paths.0.iter().cloned().collect(), cx);
            }))
            .on_action(cx.listener(|this, _: &SendMessage, window, cx| {
                if this.prefs.send_with_cmd_enter {
                    this.composer_field.update(cx, |field, cx| field.insert_newline(window, cx));
                } else {
                    this.send_message(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SendMessageCmd, _, cx| {
                this.send_message(cx);
            }))
            .child(
                div().id("chat-viewport").relative().flex_1().min_h(px(0.)).w_full().flex().flex_col()
                    .on_scroll(cx.listener(|app, ev: &gpui::ScrollEvent, _, cx| {
                        if crate::scrollbar::wheel(&app.chat_scroll, &ev.delta) {
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }))
                    .on_mouse_down(MouseButton::Middle, cx.listener(|app, ev: &gpui::MouseDownEvent, _, cx| {
                        if app.chat_scroll.max_offset().y > px(0.) {
                            app.chat_drag = Some(ChatDrag::Pan {
                                start: ev.position.y,
                                offset: app.chat_scroll.offset().y,
                            });
                            cx.stop_propagation();
                        }
                    }))
                    .child(chat_page.content(chat_body))
                    .child(self.chat_bar().track("chat-scrollbar")
                        .on_mouse_down(MouseButton::Left, cx.listener(|app, ev: &gpui::MouseDownEvent, _, cx| {
                            if let Some(grab) = app.chat_bar().grab(ev.position.y.as_f32()) {
                                app.chat_drag = Some(ChatDrag::Thumb(grab));
                                cx.notify();
                                cx.stop_propagation();
                            }
                        })))
            )
            .child(floating_chat_header(
                bot_name.clone(),
                shape,
                raw_bot_accent,
                streaming,
                panes.left_space,
                panes.right_space,
                cx.listener(|this, _, _, cx| {
                    this.open_bot_profile(cx);
                }),
                cx.listener(|this, _, _, cx| {
                    if let Some(bid) = this.selected_bot_id.clone() {
                        this.create_new_session_for_bot(&bid, cx);
                    }
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_bot_dialog(BotTab::Sharing, window, cx);
                }),
            ))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .mx(px(chat_inset))
                    .mb(px(theme::COMPOSER_BOTTOM))
                    .child(
                        div()
                            .absolute()
                            .bottom(gpui::relative(1.))
                            .left(px(-chat_inset))
                            .right(px(-chat_inset))
                            .child(fade_bottom(theme::chat_bg(), 28.)),
                    )
                    .when(layer == Layer::Plus, |el| {
                        let active_conns = self.active_connectors_count();
                        let vault = self.selected_bot().filter(|bot| bot.owned && !bot.shared).map(|bot| {
                            let bot = bot.id.clone();
                            crate::widgets::popover_menu_item("cpm-vault", crate::icons::IconName::Key, "Vault", false,
                                cx.listener(move |app, _, window, cx| app.open_vault(bot.clone(), None, window, cx))).into_any_element()
                        });
                        el.child(composer_plus_menu(
                            vault,
                            frame,
                            active_conns,
                            cx.listener(|this, _, _, cx| {
                                this.prompt_attach_files(cx);
                            }),
                            cx.listener(|this, _, window, cx| {
                                this.open_connectors(window, cx);
                            }),
                            cx.listener(|this, _, window, cx| this.open_current_memory(window, cx)),
                            cx.listener(|this, _, _, cx| {
                                this.composer_plus_open = false;
                                this.composer_prompts_open = true;
                                cx.notify();
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.composer_plus_open = false;
                                if let Some(bid) = this.selected_bot_id.clone() {
                                    this.create_new_session_for_bot(&bid, cx);
                                }
                            }),
                        ))
                    })
                    .when(layer == Layer::Models, |el| el.child(self.model_picker(frame, cx)))
                    .when(layer == Layer::Prompts, |el| {
                        let view = cx.entity();
                        el.child(composer_prompts_popover(
                            frame,
                            saved_prompts,
                            move |body: String, w, cx| {
                                view.update(cx, |this, cx| {
                                    this.insert_prompt(body, w, cx);
                                });
                            },
                            cx.listener(|this, _, _, cx| {
                                this.composer_prompts_open = false;
                                this.prefs.right_rail_open = true;
                                this.right_rail_tab = RightRailTab::Library;
                                this.prefs.save();
                                cx.notify();
                            }),
                        ))
                    })
                    .child(composer_bar(
                        composer_field,
                        accent,
                        has_text,
                        streaming,
                        streaming,
                        composer_focused,
                        plus_menu_open || prompts_open,
                        self.provider_button(cx),
                        reply_preview,
                        attachments,
                        cx.listener(|this, _, _, cx| {
                            this.reply_preview = None;
                            this.sync_composer_theme(cx);
                            cx.notify();
                        }),
                        move |idx, window, cx| {
                            view_photo.update(cx, |this, cx| {
                                if let Some(AttachmentKind::Image { preview, .. }) = this.attachments.get(idx).map(|file| &file.kind) {
                                    this.open_photo(preview.clone(), window, cx);
                                }
                            });
                        },
                        move |idx, _, cx| {
                            view_att.update(cx, |this, cx| {
                                if idx < this.attachments.len() {
                                    this.attachments.remove(idx);
                                    cx.notify();
                                }
                            });
                        },
                        cx.listener(|this, _, _, cx| {
                            if this.composer_prompts_open {
                                this.composer_prompts_open = false;
                                this.composer_plus_open = false;
                            } else {
                                this.composer_plus_open = !this.composer_plus_open;
                            }
                            this.profile_menu_open = false;
                            this.react_menu_idx = None;
                            this.more_menu_idx = None;
                            cx.notify();
                        }),
                        cx.listener(|this, _, _, cx| {
                            if this.desktop_turn.is_some() {
                                this.finish_reply();
                                if let Some(id) = this.session_id.clone() {
                                    this.open_existing_session(&id, cx);
                                }
                                cx.notify();
                            } else if this.streaming {
                                this.stop_server_reply(cx);
                            } else {
                                this.send_message(cx);
                            }
                        }),
                    )),
            );

        // -------------------------------------------------------------------
        // Right panel
        // -------------------------------------------------------------------
        let visible_sessions = if self.show_all_sessions {
            self.sessions.len()
        } else {
            4
        };
        let has_more_sessions = self.sessions.len() > 4;
        let show_all = self.show_all_sessions;
        let active_session_id = self.session_id.clone();
        let server_host = self.server_host();
        let adding_prompt = self.adding_prompt;
        let p_title_field = self.prompt_title_field.clone();
        let p_body_field = self.prompt_body_field.clone();
        let prompts_clone = self.prefs.saved_prompts.clone();

        let right_rail = div()
            .w(px(right_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::rail_bg())
            .child(right_rail_top_bar(
                cx.listener(|this, _, window, cx| {
                    this.open_settings(SettingsTab::General, window, cx);
                }),
            ).relative().right(px(right_w + 1. - panes.right_space)).opacity(right))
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
                    .child(rail_page.content(
                        div()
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
                            .flex_col()
                            .when(sessions_tab, |panel_view| {
                                panel_view
                                    .child(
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
                                            }),
                                    )
                                    .child(self.render_routine_list(cx))
                                    .child(self.computer_card(shape, raw_bot_accent, cx))
                                    .child(rail_section_header(
                                        "Connectors",
                                        Some(
                                            div()
                                                .id("rail-connectors-manage")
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
                                    .child(rail_card(if self.connectors.is_empty() {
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
                                    }))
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
                            })
                            .when(!sessions_tab, |panel_view| {
                                panel_view
                                    .child(rail_section_header(
                                        "Quick prompts",
                                        Some(
                                            div()
                                                .id("lib-add-toggle")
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
                                    .when(prompts_clone.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(8.))
                                                .text_size(px(theme::CAPTION))
                                                .text_color(theme::text_muted())
                                                .child("No saved prompts yet."),
                                        )
                                    })
                                    .when(!prompts_clone.is_empty(), |el| {
                                        el.child(
                                            panel()
                                                .when(adding_prompt, |s| s.mt(px(10.)))
                                                .children(prompts_clone.iter().map(|p| {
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
                            }),
                    ))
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
            );

        // -------------------------------------------------------------------
        // Compose main shell + drag handles + popovers + overlays
        // -------------------------------------------------------------------
        let left_dragging = self.resize_drag.is_some_and(|d| d.side == ResizeSide::Left);
        let right_dragging = self
            .resize_drag
            .is_some_and(|d| d.side == ResizeSide::Right);

        let chat = if let Some(view) = &self.exchange_view
            && self.session_id.as_ref() == Some(&view.session)
            && let Some(line) = self.messages.get(view.index)
            && let Some(dialogue) = &line.dialogue
            && dialogue.sent_at == view.sent_at
        {
            self.exchange_chat(view, dialogue, message_width, chat_inset, cx)
        } else {
            self.exchange_view = None;
            chat.into_any_element()
        };

        let page_index = if self.bot_profile_open { 2 } else { usize::from(self.exchange_view.is_some()) };
        let page = Page::switch("main-page", page_index, window, cx);
        let content = if self.bot_profile_open {
            let tab = Page::switch("profile-tab", self.bot_profile_tab as usize, window, cx);
            self.render_bot_profile(tab, cx).into_any_element()
        } else {
            chat
        };

        let handle = |side: ResizeSide, id, dragging, width, settled: bool| {
            if !settled {
                return div().w(px(1.)).h_full().flex_shrink_0().bg(theme::divider()).into_any_element();
            }
            resize_handle(
                id,
                dragging,
                accent,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    this.resize_drag = Some(ResizeDrag {
                        side,
                        start_x: ev.position.x.as_f32(),
                        start_width: width,
                    });
                    cx.notify();
                }),
                cx.listener(move |this, _, _, cx| {
                    match side {
                        ResizeSide::Left => this.prefs.sidebar_width = DEFAULT_SIDEBAR_WIDTH,
                        ResizeSide::Right => this.prefs.right_rail_width = DEFAULT_RIGHT_RAIL_WIDTH,
                    }
                    this.prefs.save();
                    cx.notify();
                }),
            ).into_any_element()
        };
        let left_handle = handle(ResizeSide::Left, "resize-left", left_dragging, sidebar_w, sidebar_open && left == 1.);
        let right_handle = handle(ResizeSide::Right, "resize-right", right_dragging, right_w, rail_open && right == 1.);

        let profile_menu_open = self.profile_menu_open;
        let overlay = match layer { Layer::Modal(overlay) => overlay, _ => Overlay::None };
        let tab_page = match overlay {
            Overlay::Settings(tab) => Page::switch("settings-tab", tab as usize, window, cx),
            Overlay::Bot(tab) => Page::switch("bot-tab", tab as usize, window, cx),
            Overlay::Connectors => {
                let index = if self.connector_form_provider.is_some() { 2 } else { usize::from(self.connected_tab) };
                Page::switch("connector-page", index, window, cx)
            }
            _ => Page::default(),
        };
        let total_bots = self.bots.len();
        let total_sessions = self.all_sessions_count;

        div()
            .id("boots-main")
            .relative()
            .size_full()
            .flex()
            .flex_row()
            .font_family("Instrument Sans")
            .text_size(px(theme::LABEL))
            .line_height(px(20.))
            .bg(theme::app_bg())
            .when(self.resize_drag.is_some(), |el| {
                el.cursor(CursorStyle::ResizeLeftRight)
            })
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .capture_any_mouse_up(cx.listener(|app, ev: &MouseUpEvent, _, _| {
                if matches!((&app.chat_drag, ev.button),
                    (Some(ChatDrag::Thumb(_)), MouseButton::Left)
                    | (Some(ChatDrag::Pan { .. }), MouseButton::Middle)) {
                    app.chat_drag = None;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_root_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_root_mouse_up))
            .on_action(cx.listener(Self::on_escape))
            .when(
                profile_menu_open
                    || plus_menu_open
                    || prompts_open
                    || models_open
                    || react_idx.is_some()
                    || more_idx.is_some(),
                |el| {
                    // Dismiss only the menu that was open before this click. Its
                    // action may have opened another menu in the meantime.
                    el.on_click(cx.listener(move |this, _, _, cx| {
                        if profile_menu_open {
                            this.profile_menu_open = false;
                        }
                        if plus_menu_open {
                            this.composer_plus_open = false;
                        }
                        if models_open {
                            this.provider_settings.picker.open = false;
                        }
                        if prompts_open {
                            this.composer_prompts_open = false;
                        }
                        if react_idx == this.react_menu_idx {
                            this.react_menu_idx = None;
                        }
                        if more_idx == this.more_menu_idx {
                            this.more_menu_idx = None;
                        }
                        cx.notify();
                    }))
                },
            )
            .when(panes.left_space > 0., |el| {
                el.child(crate::motion::drawer(sidebar, panes.left_space, true, sidebar_open))
                    .child(left_handle)
            })
            .child(page.content(div().flex_1().min_w_0().h_full().flex().child(content)))
            .when(panes.right_space > 0., |el| {
                el.child(right_handle)
                    .child(crate::motion::drawer(right_rail, panes.right_space, false, rail_open))
            })
            .when(!self.bot_profile_open, |el| {
                el.child(div().absolute().top(px(12.)).right(px(12.)).child(
                    crate::widgets::circle_button(
                        "toggle-rail",
                        if rail_open { icons::IconName::X } else { icons::IconName::LayoutSidebarRight },
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.prefs.right_rail_open = !this.prefs.right_rail_open;
                            if !this.prefs.right_rail_open && (this.prompt_title_field.read(cx).focus_handle(cx).is_focused(window)
                                || this.prompt_body_field.read(cx).focus_handle(cx).is_focused(window))
                            {
                                window.focus(&this.composer_field.read(cx).focus_handle(cx), cx);
                            }
                            this.prefs.save();
                            cx.notify();
                        }),
                    ),
                ))
            })
            .when_some(hovered_pinned, |el, (name, p_shape, p_accent, preview)| {
                el.when(sidebar_open && left == 1. && layer == Layer::Hidden, |el| {
                    el.child(pinned_hover_popover(
                        name,
                        p_shape,
                        p_accent,
                        preview,
                        tile_right.unwrap_or(sidebar_w) + 4.,
                        theme::TOOLBAR_HEIGHT + 14. + if search_open { 42. } else { 0. },
                    ))
                })
            })
            .when(layer == Layer::Profile, |el| {
                el.child(profile_popover_menu(
                    frame,
                    sidebar_w,
                    server_host.clone(),
                    total_bots,
                    total_sessions,
                    cx.listener(|this, _, window, cx| {
                        this.open_settings(SettingsTab::General, window, cx);
                    }),
                    cx.listener(|this, _, window, cx| {
                        this.open_create_bot_modal(window, cx);
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.profile_menu_open = false;
                        this.start_load_bots(cx);
                        this.show_toast("Refreshing…", cx);
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.sign_out(cx);
                    }),
                ))
            })
            .when_some(self.render_bot_menu(&layer, frame, cx), |el, menu| el.child(menu))
            .when_some(
                match overlay {
                    Overlay::Bot(tab) => Some(tab),
                    _ => None,
                },
                |el, tab| el.child(self.render_bot_dialog(tab, frame, tab_page, cx)),
            )
            .when(overlay == Overlay::Vault, |el| {
                el.children(self.render_vault(frame, viewport.height - px(36.), cx))
            })
            .when(overlay == Overlay::Memory, |el| {
                el.child(self.render_memory_modal(frame, cx))
            })
            .when(overlay == Overlay::Routine, |el| {
                el.child(self.render_routine_modal(frame, cx))
            })
            .when(overlay == Overlay::Connectors, |el| {
                el.child(self.render_connectors_modal(frame, tab_page, cx))
            })
            .when(overlay == Overlay::CreateBot, |el| {
                el.child(self.render_create_bot_modal(viewport.height, frame, cx))
            })
            .when_some(
                match overlay {
                    Overlay::Settings(tab) => Some(tab),
                    _ => None,
                },
                |el, tab| el.child(self.render_settings_modal(tab, frame, tab_page, cx)),
            )
            .when_some(self.removal.as_ref(), |el, request| {
                el.child(self.render_bot_removal(request, cx))
            })
            .when_some(self.render_photo(window, cx), |el, photo| el.child(photo))
            .when_some(self.toast_message.clone(), |el, msg| {
                if self.removal.is_none() && matches!(overlay, Overlay::Settings(_)) {
                    return el; // Rendered inside the settings content pane.
                }
                let (left, right) = if overlay == Overlay::None && self.removal.is_none() {
                    (panes.left_space, panes.right_space)
                } else {
                    (0., 0.)
                };
                el.child(floating_toast(msg, self.toast_visible, left, right))
            })
    }
}
