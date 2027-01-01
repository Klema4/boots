//! Questions from a bot with answers to click.

use crate::a11y::{Control, Role};
use crate::{
    app::BootsApp,
    icons::{self, IconName},
    theme,
    widgets::compact_button,
};
use boots_client::Question;
use gpui::{AnimationExt, AnyElement, Context, Hsla, div, prelude::*, px};

#[derive(Clone)]
pub(crate) struct Choices {
    prompt: Question,
    selected: Vec<usize>,
}

impl Choices {
    pub fn new(prompt: Question) -> Self {
        Self {
            prompt,
            selected: Vec::new(),
        }
    }

    fn toggle(&mut self, index: usize) {
        if index >= self.prompt.options.len() {
            return;
        }
        if self.selected.contains(&index) {
            self.selected.retain(|i| *i != index);
        } else {
            if !self.prompt.multiple {
                self.selected.clear();
            }
            self.selected.push(index);
            self.selected.sort_unstable();
        }
    }

    pub fn has_answer(&self) -> bool {
        !self.selected.is_empty()
    }

    pub fn answer(&self, extra: &str) -> String {
        self.selected
            .iter()
            .map(|&i| self.prompt.options[i].as_str())
            .chain((!extra.is_empty()).then_some(extra))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn render(&self, accent: Hsla, cx: &Context<BootsApp>) -> AnyElement {
        let multiple = self.prompt.multiple;
        let hint = if multiple {
            "Choose one or more"
        } else {
            "Choose one"
        };
        div()
            .mt(px(12.))
            .mb(px(4.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(theme::CAPTION))
                    .text_color(theme::text_secondary())
                    .child(format!("{hint} or type your answer")),
            )
            .children(self.prompt.options.iter().enumerate().map(|(i, label)| {
                let active = self.selected.contains(&i);
                let marker = div()
                    .size(px(16.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(if multiple { 5. } else { 8. }))
                    .border_1()
                    .when(active && multiple, |el| {
                        el.child(icons::icon(IconName::Check, 12., theme::user_bubble_text()))
                    })
                    .when(active && !multiple, |el| {
                        el.child(
                            div()
                                .size(px(7.))
                                .rounded_full()
                                .bg(theme::user_bubble_text()),
                        )
                    })
                    .with_spring("choice", crate::motion::response(active), move |el, t| {
                        let fill = theme::accent_surface(accent).opacity(t.clamp(0., 1.));
                        el.bg(theme::input_bg().blend(fill))
                            .border_color(theme::text_muted().blend(fill))
                    });
                div()
                    .id(("question-option", i))
                    .choice(Role::RadioButton, label.clone(), active)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .text_size(px(14.))
                    .text_color(theme::text_primary())
                    .bg(if active {
                        theme::hover_strong()
                    } else {
                        theme::elevated()
                    })
                    .hover(|el| el.bg(theme::hover_strong()))
                    .child(marker)
                    .child(div().min_w(px(0.)).flex_1().child(label.clone()))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(q) = app
                            .messages
                            .last_mut()
                            .and_then(|line| line.choices.as_mut())
                        {
                            q.toggle(i);
                            cx.notify();
                        }
                    }))
            }))
            .child(div().mt(px(5.)).flex().justify_end().child(compact_button(
                "send-choices",
                "Send answer",
                Some(accent),
                self.has_answer(),
                cx.listener(|app, _, _, cx| app.send_message(cx)),
            )))
            .into_any_element()
    }
}

#[test]
fn single_replaces_and_multiple_toggles() {
    let mut q = Choices::new(Question {
        question: "What?".into(),
        options: vec!["A".into(), "B".into()],
        multiple: false,
    });
    q.toggle(0);
    q.toggle(1);
    assert_eq!(q.answer(""), "B");
    q.prompt.multiple = true;
    q.toggle(0);
    assert_eq!(q.answer("details"), "A\nB\ndetails");
    q.toggle(1);
    assert_eq!(q.answer(""), "A");
    q.toggle(0);
    assert!(!q.has_answer());
}
