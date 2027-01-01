//! Conversations between bots, opened from a message.

use crate::a11y::Control;
use super::*;
use boots_client::Dialogue;
use chrono::{DateTime, Local};
use gpui::AnyElement;

pub(super) struct View {
    pub session: String,
    pub index: usize,
    pub sent_at: i64,
    focus: FocusHandle,
    pub(super) scroll: ScrollHandle,
}

fn timestamp(seconds: i64) -> String {
    let Some(time) = DateTime::from_timestamp(seconds, 0) else {
        return String::new();
    };
    time.with_timezone(&Local)
        .format("%a, %-d %b · %H:%M")
        .to_string()
}

struct Participant {
    name: String,
    shape: BlobShape,
    color: gpui::Hsla,
}

impl Participant {
    fn avatar(&self, size: f32) -> impl IntoElement + use<> {
        div().size(px(size)).flex_shrink_0().child(Avatar::new(
            self.shape,
            self.color,
            size,
            AvatarMotion::Static,
        ))
    }

    fn label(&self, size: f32, limit: f32) -> impl IntoElement + use<> {
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(size * 0.3))
            .child(self.avatar(size))
            .child(
                div()
                    .min_w_0()
                    .max_w(px(limit))
                    .truncate()
                    .child(self.name.clone()),
            )
    }

    fn bubble(&self, text: &str, width: f32, incoming: bool) -> impl IntoElement + use<> {
        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_end()
            .gap(px(9.))
            .when(!incoming, |el| el.flex_row_reverse())
            .child(self.avatar(22.))
            .child(
                div()
                    .min_w_0()
                    .max_w(px((width * 0.78).min(640.)))
                    .bg(theme::assistant_bubble())
                    .rounded(theme::radius_bubble())
                    .border_1()
                    .border_color(theme::border_card())
                    .px(px(14.))
                    .py(px(10.))
                    .text_color(theme::text_primary())
                    .child(crate::widgets::render_assistant_content(text)),
            )
    }
}

impl BootsApp {
    fn participants(&self, d: &Dialogue) -> (Participant, Participant) {
        let sender = Participant {
            name: d.sender.clone(),
            shape: self.selected_bot_shape(),
            color: self.selected_bot_raw_accent(),
        };
        let idx = if d.recipient_id.is_empty() {
            let mut matching = self
                .bots
                .iter()
                .enumerate()
                .filter(|(_, b)| b.name == d.recipient && b.owned && !b.shared);
            matching
                .next()
                .filter(|_| matching.next().is_none())
                .map(|(i, _)| i)
        } else {
            self.bots.iter().position(|b| b.id == d.recipient_id)
        };
        let bot = idx.and_then(|i| self.bots.get(i));
        let recipient = Participant {
            name: d.recipient.clone(),
            shape: BlobShape::from_bot(
                bot.and_then(|b| b.avatar_shape.as_deref()),
                &d.recipient_id,
                idx.unwrap_or_default(),
            ),
            color: theme::bot_accent_for_index(
                idx.unwrap_or_default(),
                bot.and_then(|b| b.accent_color.as_deref()),
            ),
        };
        (sender, recipient)
    }

    pub(super) fn exchange_link(
        &self,
        index: usize,
        d: &Dialogue,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (sender, recipient) = self.participants(d);
        let limit = ((width - 148.) / 2.).max(32.);
        let sent_at = d.sent_at;
        let pending = self.streaming
            && index + 1 == self.messages.len()
            && self.messages[index].tool_calls.iter().any(|c| !c.done);
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(20.))
            .pb(px(10.))
            .gap(px(13.))
            .text_size(px(12.))
            .text_color(theme::text_secondary())
            .child(timestamp(sent_at))
            .child(
                div()
                    .id(("exchange", index))
                    .button("Open the chat between the bots")
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .py(px(5.))
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme::text_primary()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let Some(session) = this.session_id.clone() else {
                            return;
                        };
                        let focus = cx.focus_handle();
                        window.focus(&focus, cx);
                        this.exchange_view = Some(View {
                            session,
                            index,
                            sent_at,
                            focus,
                            scroll: ScrollHandle::new(),
                        });
                        cx.notify();
                    }))
                    .child("Chat between")
                    .child(recipient.label(16., limit))
                    .child("and")
                    .child(sender.label(16., limit))
                    .when(pending, |el| el.child("…"))
                    .when(!pending && (d.interrupted || d.reply.is_none()), |el| {
                        el.child(icons::icon(
                            icons::IconName::AlertCircle,
                            14.,
                            theme::danger_text(),
                        ))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn exchange_chat(
        &self,
        view: &View,
        d: &Dialogue,
        width: f32,
        inset: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (sender, recipient) = self.participants(d);
        let limit = ((width - 120.) / 2.).max(36.);
        let waiting = self.streaming
            && view.index + 1 == self.messages.len()
            && self.messages[view.index].tool_calls.iter().any(|c| !c.done);
        let mut bubbles = d
            .messages()
            .enumerate()
            .map(|(i, text)| {
                if i % 2 == 0 {
                    sender.bubble(text, width, true)
                } else {
                    recipient.bubble(text, width, false)
                }
            })
            .collect::<Vec<_>>();
        if waiting || d.interrupted || d.reply.is_none() {
            let text = if waiting {
                "Waiting for a reply…"
            } else {
                "Conversation interrupted."
            };
            let next_sender = bubbles.len() % 2 == 0;
            let speaker = if next_sender { &sender } else { &recipient };
            bubbles.push(speaker.bubble(text, width, next_sender));
        }
        div()
            .id("exchange-chat")
            .track_focus(&view.focus)
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::chat_bg())
            .text_color(theme::text_primary())
            .child(
                div()
                    .id("exchange-scroll")
                    .track_scroll(&view.scroll)
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .px(px(inset))
                    .pt(px(78.))
                    .pb(px(78.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_center()
                            .text_color(theme::text_secondary())
                            .text_size(px(12.))
                            .child(timestamp(d.sent_at)),
                    )
                    .children(bubbles),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .child(fade_top(theme::chat_bg(), 76.)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(9.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .h(px(41.))
                            .px(px(12.))
                            .rounded_full()
                            .bg(theme::surface_card())
                            .border_1()
                            .border_color(theme::border_card())
                            .shadow_md()
                            .text_size(px(14.))
                            .child(sender.label(23., limit))
                            .child(icons::icon(
                                icons::IconName::ArrowsExchange,
                                16.,
                                theme::text_muted(),
                            ))
                            .child(recipient.label(23., limit)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .child(fade_bottom(theme::chat_bg(), 76.)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(14.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("close-exchange")
                            .button("Close chat")
                            .rounded_full()
                            .bg(theme::surface_card())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::surface_card_hover()))
                            .px(px(17.))
                            .py(px(8.))
                            .text_size(px(14.))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.exchange_view = None;
                                window.focus(&this.composer_field.read(cx).focus_handle(cx), cx);
                                cx.notify();
                            }))
                            .child("Close chat"),
                    ),
            )
            .into_any_element()
    }
}
