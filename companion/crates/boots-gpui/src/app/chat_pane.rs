//! The middle of the window: header, messages and the message field.

use super::*;

impl BootsApp {
    pub(super) fn render_chat(
        &mut self,
        shell: &Shell,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let accent = shell.accent;
        let page = Page::switch("conversation", self.session_request_seq as usize, window, cx);
        let messages = self.render_messages(shell, window, cx);
        let composer = self.render_composer(shell, window, cx);
        div()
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
                    .child(page.content(messages))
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
                self.selected_bot_name(),
                self.selected_bot_shape(),
                self.selected_bot_raw_accent(),
                self.streaming,
                shell.panes.left_space,
                shell.panes.right_space,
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
            .child(composer)
            .into_any_element()
    }

    /// The message field with its menus and attachments.
    fn render_composer(&self, shell: &Shell, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let inset = shell.chat_inset;
        let accent = shell.accent;
        let streaming = self.streaming;
        let composer_field = self.composer_field.clone();
        let has_text = !composer_field.read(cx).content.trim().is_empty()
            || self.pending_choices().is_some_and(Choices::has_answer);
        let composer_focused = composer_field.read(cx).focus_handle(cx).is_focused(window);
        let view_att = cx.entity();
        let view_photo = cx.entity();

        div()
            .relative()
            .flex_shrink_0()
            .mx(px(inset))
            .mb(px(theme::COMPOSER_BOTTOM))
            .child(
                div()
                    .absolute()
                    .bottom(gpui::relative(1.))
                    .left(px(-inset))
                    .right(px(-inset))
                    .child(fade_bottom(theme::chat_bg(), 28.)),
            )
            .when(shell.layer == Layer::Plus, |el| {
                let active_conns = self.active_connectors_count();
                let vault = self.selected_bot().filter(|bot| bot.owned && !bot.shared).map(|bot| {
                    let bot = bot.id.clone();
                    crate::widgets::popover_menu_item("cpm-vault", crate::icons::IconName::Key, "Vault", false,
                        cx.listener(move |app, _, window, cx| app.open_vault(bot.clone(), None, window, cx))).into_any_element()
                });
                el.child(composer_plus_menu(
                    vault,
                    shell.frame,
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
            .when(shell.layer == Layer::Models, |el| el.child(self.model_picker(shell.frame, cx)))
            .when(shell.layer == Layer::Prompts, |el| {
                let view = cx.entity();
                el.child(composer_prompts_popover(
                    shell.frame,
                    &self.prefs.saved_prompts,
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
                self.composer_plus_open || self.composer_prompts_open,
                self.provider_button(cx),
                self.reply_preview.clone(),
                &self.attachments,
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
            ))
            .into_any_element()
    }
}
