//! Puts the screens together.

use super::*;

/// The shape of the main screen in this frame.
pub(super) struct Shell {
    pub(super) layer: Layer,
    pub(super) frame: Frame,
    pub(super) panes: PaneWidths,
    pub(super) chat_inset: f32,
    pub(super) message_width: f32,
    pub(super) accent: gpui::Hsla,
}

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
        // A completed reply is read once its chat is visible at the bottom.
        if window.is_window_active()
            && self.overlay == Overlay::None
            && !self.bot_profile_open
            && self.chat_at_bottom()
            && let Some(id) = &self.selected_bot_id
        {
            self.unread_bots.remove(id);
            self.mark_visible_routines_read(cx);
        }
        let sidebar_open = self.prefs.sidebar_open;
        let rail_open = self.prefs.right_rail_open && !self.bot_profile_open;
        let left = crate::motion::slide("left-drawer", sidebar_open, window, cx);
        let right = crate::motion::slide("right-drawer", rail_open, window, cx);
        let rail_page = if rail_open && right == 1. {
            Page::switch("rail-tab", self.right_rail_tab as usize, window, cx)
        } else {
            Page::default()
        };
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
        let chat_inset = theme::GUTTER.max(((panes.chat - 880.) / 2.).floor());
        let accent = self.effective_accent();
        let shell = Shell {
            layer,
            frame,
            chat_inset,
            message_width: panes.chat - 2. * chat_inset,
            accent,
            panes,
        };
        let Shell { layer, panes, .. } = &shell;
        // Panels slid out of the window are not built at all.
        let sidebar = (panes.left_space > 0.).then(|| self.render_sidebar(panes, left, window, cx));

        let page_index = if self.bot_profile_open { 2 } else { usize::from(self.exchange_open()) };
        let page = Page::switch("main-page", page_index, window, cx);
        let content = if self.bot_profile_open {
            let tab = Page::switch("profile-tab", self.bot_profile_tab as usize, window, cx);
            self.render_bot_profile(tab, cx).into_any_element()
        } else if let Some(view) = &self.exchange_view
            && let Some(line) = self.messages.get(view.index)
            && let Some(dialogue) = &line.dialogue
            && self.exchange_open()
        {
            self.exchange_chat(view, dialogue, shell.message_width, chat_inset, cx)
        } else {
            self.exchange_view = None;
            self.render_chat(&shell, window, cx)
        };

        let right_rail = (panes.right_space > 0.).then(|| self.render_rail(panes, right, rail_page, cx));

        let dragging = self.resize_drag.map(|drag| drag.side);
        let handle = |side: ResizeSide, id, width, settled: bool| {
            if !settled {
                return div().w(px(1.)).h_full().flex_shrink_0().bg(theme::divider()).into_any_element();
            }
            resize_handle(
                id,
                dragging == Some(side),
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
        let left_handle = handle(ResizeSide::Left, "resize-left", panes.sidebar, sidebar_open && left == 1.);
        let right_handle = handle(ResizeSide::Right, "resize-right", panes.rail, rail_open && right == 1.);

        let overlay = match layer {
            Layer::Modal(overlay) => *overlay,
            _ => Overlay::None,
        };
        let preview = (sidebar_open && left == 1. && *layer == Layer::Hidden)
            .then(|| self.render_pinned_preview(panes.sidebar))
            .flatten();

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
            .on_action(cx.listener(Self::on_form_tab))
            .on_action(cx.listener(Self::on_form_tab_prev))
            .map(|el| self.dismiss_menus_on_click(el, cx))
            .when_some(sidebar, |el, sidebar| {
                el.child(crate::motion::drawer(sidebar, panes.left_space, true, sidebar_open))
                    .child(left_handle)
            })
            .child(page.content(div().flex_1().min_w_0().h_full().flex().child(content)))
            .when_some(right_rail, |el, right_rail| {
                el.child(right_handle)
                    .child(crate::motion::drawer(right_rail, panes.right_space, false, rail_open))
            })
            .when(!self.bot_profile_open, |el| {
                el.child(div().absolute().top(px(12.)).right(px(12.)).child(
                    crate::widgets::circle_button(
                        "toggle-rail",
                        if rail_open { "Hide details" } else { "Show details" },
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
            .children(preview)
            .when(*layer == Layer::Profile, |el| {
                el.child(profile_popover_menu(
                    frame,
                    panes.sidebar,
                    self.server_host(),
                    self.bots.len(),
                    self.all_sessions_count,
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
            .when_some(self.render_bot_menu(layer, frame, cx), |el, menu| el.child(menu))
            .children(self.render_dialog(overlay, frame, window, cx).map(|dialog| {
                div()
                    .id("dialog")
                    .absolute()
                    .inset_0()
                    .track_focus(&self.dialog_focus)
                    .role(gpui::Role::Dialog)
                    .aria_label(overlay.title())
                    .child(dialog)
            }))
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

    /// Whether the open conversation between bots still belongs to this chat.
    fn exchange_open(&self) -> bool {
        self.exchange_view.as_ref().is_some_and(|view| {
            self.session_id.as_ref() == Some(&view.session)
                && self.messages.get(view.index).and_then(|line| line.dialogue.as_ref())
                    .is_some_and(|dialogue| dialogue.sent_at == view.sent_at)
        })
    }

    fn render_dialog(
        &mut self,
        overlay: Overlay,
        frame: Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let height = content_size(window).height;
        Some(match overlay {
            Overlay::None => return None,
            Overlay::Bot(tab) => {
                let page = Page::switch("bot-tab", tab as usize, window, cx);
                self.render_bot_dialog(tab, frame, page, cx).into_any_element()
            }
            Overlay::Settings(tab) => {
                let page = Page::switch("settings-tab", tab as usize, window, cx);
                self.render_settings_modal(tab, frame, page, cx).into_any_element()
            }
            Overlay::Connectors => {
                let index = if self.connector_form_provider.is_some() {
                    2
                } else {
                    usize::from(self.connected_tab)
                };
                let page = Page::switch("connector-page", index, window, cx);
                self.render_connectors_modal(frame, page, cx).into_any_element()
            }
            Overlay::Vault => self.render_vault(frame, height - px(36.), cx)?.into_any_element(),
            Overlay::Memory => self.render_memory_modal(frame, cx).into_any_element(),
            Overlay::Routine => self.render_routine_modal(frame, cx).into_any_element(),
            Overlay::CreateBot => self.render_create_bot_modal(height, frame, cx).into_any_element(),
        })
    }

    /// Dismiss only the menus that were open before the click. Its action may
    /// have opened another menu in the meantime.
    fn dismiss_menus_on_click(
        &self,
        el: gpui::Stateful<gpui::Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let profile = self.profile_menu_open;
        let plus = self.composer_plus_open;
        let prompts = self.composer_prompts_open;
        let models = self.provider_settings.picker.open;
        let react = self.react_menu_idx;
        let more = self.more_menu_idx;
        if !(profile || plus || prompts || models || react.is_some() || more.is_some()) {
            return el;
        }
        el.on_click(cx.listener(move |this, _, _, cx| {
            if profile {
                this.profile_menu_open = false;
            }
            if plus {
                this.composer_plus_open = false;
            }
            if models {
                this.provider_settings.picker.open = false;
            }
            if prompts {
                this.composer_prompts_open = false;
            }
            if react == this.react_menu_idx {
                this.react_menu_idx = None;
            }
            if more == this.more_menu_idx {
                this.more_menu_idx = None;
            }
            cx.notify();
        }))
    }
}
