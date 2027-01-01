//! The right-click menu of a bot and its groups.

use crate::a11y::Control;
use super::*;

impl BootsApp {
    pub(super) fn show_bot_menu(&mut self, id: String, event: &gpui::MouseDownEvent, cx: &mut Context<Self>) {
        self.prepare_modal();
        self.group_menu_open = false;
        self.bot_menu = Some(Layer::Bot(id, event.position));
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn bot_action(&mut self, bot_id: String, action: BotAction, cx: &mut Context<Self>) {
        self.bot_menu = None;
        cx.notify();
        if !self.bots.iter().any(|bot| bot.id == bot_id) {
            return;
        }
        if action == BotAction::TogglePin {
            self.toggle_pin_bot(bot_id, cx);
            return;
        }
        if self.streaming {
            self.show_toast("Wait for current reply to finish", cx);
            return;
        }
        self.prepare_modal();
        let switching = self.selected_bot_id.as_ref() != Some(&bot_id);
        if switching {
            if let (Some(prev_bot), Some(prev_sid)) = (&self.selected_bot_id, &self.session_id) {
                self.last_session_by_bot
                    .insert(prev_bot.clone(), prev_sid.clone());
            }
            self.stop_speaking();
            self.selected_bot_id = Some(bot_id.clone());
            self.refresh_computer(cx);
            self.messages.clear();
            self.sessions.clear();
            self.session_id = None;
            self.continuation_token = None;
            self.reply_preview = None;
            self.attachments.clear();
            self.sync_edit_fields_from_selected_bot(cx);
            self.sync_composer_theme(cx);
            self.fetch_connectors(cx);
        }

        self.bot_profile_open = false;
        if action == BotAction::NewChat {
            self.create_new_session_for_bot(&bot_id, cx);
        } else if self.session_id.is_none() {
            self.session_request_seq = self.session_request_seq.wrapping_add(1);
            self.load_sessions_for_bot(&bot_id, true, cx);
        }
    }

    pub(super) fn assign_group(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        let layout = self.groups_mut();
        if !layout.groups.iter().any(|g| g.name == name)
            && let Err(message) = layout.edit("", Some(name))
        {
            self.show_error(message, cx);
            return;
        }
        if layout.group_of(id).is_some_and(|group| group.name != name) {
            layout.move_bot(id, name, usize::MAX);
        }
        self.prefs.save();
        self.bot_menu = None;
        cx.notify();
    }

    pub(super) fn group_picker(&self, id: &str, cx: &Context<Self>) -> impl IntoElement {
        let layout = self.groups();
        let groups = layout.groups.iter().filter(|g| !g.name.is_empty()).map(|g| g.name.clone());
        let current = layout.group_of(id).filter(|g| !g.name.is_empty()).map(|g| &g.name);
        let target = id.to_owned();
        let submit_id = id.to_owned();
        let options = div().flex().flex_col().gap(px(6.))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    let name = this.group_field.read(cx).text();
                    if !name.trim().is_empty() {
                        this.assign_group(&submit_id, &name, cx);
                    }
                }
            }))
            .child(div().id("group-options").max_h(px(180.)).overflow_y_scroll()
                .children(groups.enumerate().map(|(index, name)| {
                    let target = id.to_owned();
                    let active = current == Some(&name);
                    div().id(("group-option", index))
                    .choice(gpui::Role::MenuItemRadio, name.clone(), active).h(px(32.)).px(px(10.))
                        .rounded(theme::radius_md()).flex().items_center().justify_between()
                        .text_size(px(14.)).text_color(theme::text_primary())
                        .cursor_pointer().hover(|s| s.bg(theme::hover_strong()))
                        .child(div().min_w_0().truncate().child(name.clone()))
                        .when(active, |row| row.child(icons::icon(icons::IconName::Check, 14., theme::text_secondary())))
                        .on_click(cx.listener(move |this, _, _, cx| this.assign_group(&target, &name, cx)))
                })))
            .when(current.is_some(), |col| {
                let target = id.to_owned();
                col.child(crate::widgets::popover_menu_item(
                    "remove-group", icons::IconName::X, "Remove from group", false,
                    cx.listener(move |this, _, _, cx| this.assign_group(&target, "", cx)),
                ))
            })
            .child(line_input::labeled_field("New group", self.group_field.clone()))
            .child(div().flex().justify_between().p(px(4.))
                .child(compact_button("group-back", "Back", None, true,
                    cx.listener(|this, _, _, cx| {
                        this.group_menu_open = false;
                        cx.notify();
                    })))
                .child(compact_button("create-group", "Create group", Some(self.effective_accent()), true,
                    cx.listener(move |this, _, _, cx| {
                        let name = this.group_field.read(cx).text();
                        if !name.trim().is_empty() {
                            this.assign_group(&target, &name, cx);
                        }
                    }))));
        crate::motion::reveal("group-picker", options)
    }

    pub(super) fn edit_group(&mut self, old: &str, new: Option<&str>, cx: &mut Context<Self>) {
        if let Err(message) = self.groups_mut().edit(old, new) {
            self.show_error(message, cx);
            return;
        }
        if old.is_empty() {
            self.search_field.update(cx, |field, cx| field.clear(cx));
            self.scroll_to_group(new.unwrap_or_default().trim());
        }
        self.prefs.save();
        self.bot_menu = None;
        cx.notify();
    }

    pub(super) fn render_bot_menu(
        &self,
        layer: &Layer,
        frame: Frame,
        cx: &Context<Self>,
    ) -> Option<gpui::AnyElement> {
        use icons::IconName;
        if let Layer::Group(name, position) = layer {
            let submit_name = name.clone();
            let creating = name.is_empty();
            let old = name.clone();
            let remove = name.clone();
            let editor = div().id("edit-group").occlude().w(px(272.)).p(px(12.))
                .rounded(theme::radius_card()).bg(theme::popover_bg()).shadow_lg()
                .border_1().border_color(theme::composer_border())
                .flex().flex_col().gap(px(10.))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.bot_menu = None;
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        let name = this.group_field.read(cx).text();
                        this.edit_group(&submit_name, Some(&name), cx);
                    }
                }))
                .child(line_input::labeled_field(if creating { "New group" } else { "Group name" }, self.group_field.clone()))
                .child(div().flex().items_center().justify_between()
                    .when(!creating, |row| row.child(div().w(px(124.)).child(crate::widgets::popover_menu_item(
                        "delete-group", IconName::FolderMinus, "Ungroup", true,
                        cx.listener(move |this, _, _, cx| this.edit_group(&remove, None, cx)),
                    ))))
                    .when(creating, |row| row.child(compact_button("group-cancel", "Cancel", None, true,
                        cx.listener(|this, _, _, cx| { this.bot_menu = None; cx.notify(); }))))
                    .child(compact_button("rename-group", if creating { "Create group" } else { "Rename" }, Some(self.effective_accent()), true,
                        cx.listener(move |this, _, _, cx| {
                            let name = this.group_field.read(cx).text();
                            this.edit_group(&old, Some(&name), cx);
                        }))));
            return Some(gpui::anchored().position(*position).snap_to_window_with_margin(px(8.))
                .child(frame.surface(editor)).into_any_element());
        }
        let Layer::Bot(id, position) = layer else {
            return None;
        };
        let bot = self.bots.iter().find(|bot| &bot.id == id)?;
        let pinned = self.prefs.pinned_bot_ids.contains(id);
        let items = [
            ("bot-open", IconName::Message, "Open chat", BotAction::Open),
            (
                "bot-new",
                IconName::MessagePlus,
                "New chat",
                BotAction::NewChat,
            ),
            ("bot-memory", IconName::Brain, "Memory", BotAction::Memory),
            ("bot-vault", IconName::Key, "Vault", BotAction::Vault),
            (
                "bot-edit",
                IconName::Settings,
                "Bot settings",
                BotAction::Edit,
            ),
            (
                "bot-share",
                IconName::Share,
                if bot.owned { "Share bot" } else { "Bot access" },
                BotAction::Share,
            ),
            ("bot-group", IconName::Folder, "Move to group…", BotAction::Group),
            (
                "bot-pin",
                IconName::Pin,
                if pinned { "Unpin" } else { "Pin" },
                BotAction::TogglePin,
            ),
            ("bot-menu-archive", IconName::Archive, "Archive bot", BotAction::Archive),
            ("bot-menu-delete", IconName::Trash, "Delete bot", BotAction::Delete),
        ];
        let menu = div()
            .id("bot-context-menu")
            .occlude()
            .w(px(if self.group_menu_open { 248. } else { 196. }))
            .p(px(6.))
            .rounded(theme::radius_card())
            .bg(theme::popover_bg())
            .border_1()
            .border_color(theme::composer_border())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.bot_menu = None;
                cx.notify();
            }))
            .child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .truncate()
                    .text_size(px(theme::CAPTION))
                    .text_color(theme::text_secondary())
                    .child(bot.name.clone()),
            )
            .when(self.group_menu_open, |menu| menu.child(self.group_picker(id, cx)))
            .when(!self.group_menu_open, |menu| menu.children(
                items
                    .into_iter()
                    .filter(|(_, _, _, action)| *action != BotAction::Vault || (bot.owned && !bot.shared))
                    .filter(|(_, _, _, action)| bot.owned || !matches!(action, BotAction::Edit | BotAction::Archive | BotAction::Delete))
                    .map(|(key, icon, label, action)| {
                        let target = id.clone();
                        crate::widgets::popover_menu_item(
                            key,
                            icon,
                            label,
                            action == BotAction::Delete,
                            cx.listener(move |this, _, window, cx| match action {
                                BotAction::Group => {
                                    this.group_menu_open = true;
                                    this.group_field.update(cx, |field, cx| field.clear(cx));
                                    window.focus(&this.group_field.read(cx).focus_handle(cx), cx);
                                    cx.notify();
                                }
                                BotAction::Archive | BotAction::Delete => {
                                    this.confirm_remove_bot(target.clone(), action == BotAction::Delete, window, cx);
                                }
                                BotAction::Vault => this.open_vault(target.clone(), None, window, cx),
                                BotAction::Memory => this.open_memory(target.clone(), window, cx),
                                BotAction::Edit | BotAction::Share => {
                                    this.bot_action(target.clone(), BotAction::Open, cx);
                                    if this.selected_bot_id.as_ref() == Some(&target)
                                        && !this.streaming
                                    {
                                        let tab = if action == BotAction::Share {
                                            BotTab::Sharing
                                        } else {
                                            BotTab::Settings
                                        };
                                        this.open_bot_dialog(tab, window, cx);
                                    }
                                }
                                _ => this.bot_action(target.clone(), action, cx),
                            }),
                        )
                    }),
            ));
        Some(
            gpui::anchored()
                .position(*position)
                .snap_to_window_with_margin(px(8.))
                .child(frame.surface(menu))
                .into_any_element(),
        )
    }
}
