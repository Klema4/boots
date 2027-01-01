//! The messages of the open chat.

use super::*;
use chat_list::HEADER;
use crate::motion::{Turn, TurnFrame};

/// What all rows of one frame have in common.
struct Rows {
    session: String,
    width: f32,
    accent: gpui::Hsla,
    shape: BlobShape,
    animate: bool,
    turn: Option<TurnFrame>,
    last_assistant: Option<usize>,
    speaking: Option<usize>,
}

impl BootsApp {
    pub(super) fn render_messages(
        &mut self,
        shell: &Shell,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let bot_name = self.selected_bot_name();
        let shape = self.selected_bot_shape();
        let raw_bot_accent = self.selected_bot_raw_accent();
        let accent = shell.accent;
        let streaming = self.streaming;
        let animate = !cx.reduce_motion() && window.is_window_active();
        let turn = Turn::render(
            &mut self.turn_motion,
            self.messages.last().map_or("", |line| line.text.as_str()),
            streaming,
            animate,
            window,
            cx,
        );
        let rows = Rows {
            session: self.session_id.clone().unwrap_or_default(),
            width: shell.message_width,
            accent,
            shape,
            animate,
            turn,
            last_assistant: self.messages.iter().rposition(|m| m.role == Role::Assistant),
            speaking: self.speech_child.as_ref().map(|(i, _)| *i),
        };
        let session_label = self
            .session_id
            .as_deref()
            .and_then(|sid| self.sessions.iter().find(|s| s.id == sid))
            .and_then(|s| s.title.clone())
            .unwrap_or_else(|| format!("Conversation with {bot_name}"));
        self.sync_chat_list(cx);
        let routines = self.running_routine_notices(accent);
        let chat = div().id("chat-messages").flex_1().min_h(px(0.)).w_full().overflow_hidden();
        if self.messages.is_empty() && routines.is_empty() {
            return chat
                .px(px(shell.chat_inset))
                .pt(px(theme::TOOLBAR_HEIGHT + 12.))
                .pb(px(38.))
                .flex()
                .flex_col()
                .child(empty_chat_hero(
                    bot_name.clone(),
                    self.selected_bot_instructions(),
                    shape,
                    raw_bot_accent,
                    Some(self.effective_chat_model()),
                ));
        }
        chat.child(
            gpui::list(
                self.chat_list.state.clone(),
                cx.processor(move |app, item: usize, window, cx| {
                    if item < HEADER {
                        app.chat_header(shape, raw_bot_accent, session_label.clone(), cx)
                    } else if item - HEADER < app.messages.len() {
                        app.message_row(item - HEADER, &rows, window, cx)
                    } else {
                        let routines = app.running_routine_notices(rows.accent);
                        div().w_full().flex().flex_col().pb(px(38.)).children(routines).into_any_element()
                    }
                }),
            )
            .size_full()
            .px(px(shell.chat_inset)),
        )
    }

    fn chat_header(&self, shape: BlobShape, accent: gpui::Hsla, label: String, cx: &mut Context<Self>) -> AnyElement {
        div()
            .w_full()
            .pt(px(theme::TOOLBAR_HEIGHT + 12.))
            .flex()
            .flex_col()
            .child(context_divider(shape, accent, label))
            .when(self.has_older, |el| {
                el.child(div().w_full().flex_shrink_0().flex().justify_center().pb(px(8.)).child(
                    compact_button(
                        "load-older",
                        "Load earlier messages",
                        None,
                        !self.streaming,
                        cx.listener(|this, _, _, cx| this.load_older_messages(cx)),
                    ),
                ))
            })
            .into_any_element()
    }

    fn message_row(&self, idx: usize, rows: &Rows, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Rows { session, accent, width: message_width, .. } = rows;
        let (accent, message_width) = (*accent, *message_width);
        let streaming = self.streaming;
        let messages = &self.messages;
        let line = &messages[idx];
        let is_user = line.role == Role::User;
        let grouped_prev = idx > 0
            && line.routine.is_none()
            && messages[idx - 1].role == line.role
            && messages[idx - 1].author == line.author;
        let show_actions = Some(idx) == rows.last_assistant && !streaming;
        let msg_id_str = format!(
            "{session}:{}",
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
                selection: crate::widgets::BubbleSelection::new(self.chat_list.selection(idx), window, cx),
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
                keyboard: window.last_input_was_keyboard(),
                spoken: window.is_a11y_active().then(|| {
                    let bot = self.selected_bot().map(|bot| bot.label());
                    let author = if is_user { line.author.clone().or(Some("You".into())) } else { bot };
                    format!("{}: {}", author.unwrap_or_default(), line.text)
                }),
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
                shape: rows.shape,
                animate_status: rows.animate,
                turn: rows.turn.as_ref().filter(|_| {
                    messages.len() - idx == if is_user { 2 } else { 1 }
                }),
                compact: self.prefs.compact_messages,
                react_menu_open: self.react_menu_idx == Some(idx),
                more_menu_open: self.more_menu_idx == Some(idx),
                speaking_this: rows.speaking == Some(idx),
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
    }
}
