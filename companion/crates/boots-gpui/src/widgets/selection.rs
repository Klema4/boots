//! Selecting and copying the text of a message.

use gpui::{
    App, ClipboardItem, Entity, FocusHandle, HighlightStyle, MouseButton, Pixels, Point,
    StyledText, TextLayout, Window, div, prelude::*,
};
use std::{ops::Range, rc::Rc};

use crate::{icons::IconName, line_input, theme};
use gpui::{MouseDownEvent, px};

#[derive(Clone, Copy)]
enum Anchor {
    Caret(usize),
    Word(usize, usize),
}

impl Anchor {
    fn extend(self, text: &str, at: usize) -> Range<usize> {
        match self {
            Self::Caret(start) => start.min(at)..start.max(at),
            Self::Word(start, end) => {
                let word = line_input::word_at(text, at);
                let range = start.min(word.start)..end.max(word.end);
                if at >= end && text[word].trim().is_empty() {
                    start..start + text[range].trim_end().len()
                } else {
                    range
                }
            }
        }
    }
}

/// The selected text of one message. The chat keeps it while the message is off the screen.
pub(crate) struct Selection {
    menu: Option<Point<Pixels>>,
    focus: FocusHandle,
    anchor: Option<Anchor>,
    range: Range<usize>,
}

impl Selection {
    pub fn new(cx: &mut gpui::Context<Self>) -> Self {
        Self { menu: None, focus: cx.focus_handle(), anchor: None, range: 0..0 }
    }
}

impl gpui::Focusable for Selection {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[derive(Default)]
pub(super) struct Runs {
    text: String,
    layouts: Vec<(usize, TextLayout)>,
    selected: Range<usize>,
}

impl Runs {
    pub fn separator(&mut self, text: &str) {
        self.text.push_str(text);
    }

    pub fn prose(&mut self, value: &str, user: bool) -> gpui::AnyElement {
        if !super::links::contains(value) {
            return self.span(value).into_any_element();
        }
        let (display, links) = super::links::parse(value);
        if links.is_empty() {
            return self.span(value).into_any_element();
        }
        let style = HighlightStyle {
            color: Some(gpui::rgb(if user { 0xffffff } else { 0x8ac5ff }).into()),
            underline: Some(gpui::UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..Default::default()
        };
        let id = self.text.len();
        let text = self.styled(
            &display,
            links.iter().map(|link| (link.span.clone(), style)),
        );
        super::links::render(id, text, links)
    }

    pub fn span(&mut self, value: &str) -> StyledText {
        self.styled(value, std::iter::empty())
    }

    fn styled(
        &mut self,
        value: &str,
        styles: impl Iterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> StyledText {
        let start = self.text.len();
        self.text.push_str(value);
        let text = StyledText::new(value.to_owned());
        if value.is_empty() {
            return text;
        }
        self.layouts.push((start, text.layout().clone()));
        let left = self.selected.start.max(start);
        let right = self.selected.end.min(self.text.len());
        if left < right && self.text.is_char_boundary(left) && self.text.is_char_boundary(right) {
            return text.with_highlights(gpui::combine_highlights(
                styles,
                [(
                    left - start..right - start,
                    HighlightStyle {
                        color: Some(gpui::rgb(0xffffff).into()),
                        background_color: Some(gpui::rgb(0x2858ae).into()),
                        ..Default::default()
                    },
                )],
            ));
        }
        if styles.size_hint().1 == Some(0) {
            text
        } else {
            text.with_highlights(styles)
        }
    }

    pub fn selecting(&self) -> bool {
        !self.selected.is_empty()
    }

    // Inline code, bold words and paragraphs have independent GPUI layouts.
    // In the gaps prefer the nearest row, then the nearest span on it.
    fn index(&self, point: Point<Pixels>) -> usize {
        let Some((start, layout)) = self.layouts.iter().min_by_key(|(_, layout)| {
            let b = layout.bounds();
            (
                (point.y - point.y.clamp(b.top(), b.bottom())).abs(),
                (point.x - point.x.clamp(b.left(), b.right())).abs(),
            )
        }) else {
            return 0;
        };
        if point.y < self.layouts.first().unwrap().1.bounds().top() {
            return 0;
        }
        if point.y > self.layouts.last().unwrap().1.bounds().bottom() {
            return self.text.len();
        }
        let local = layout.index_for_position(point).unwrap_or_else(|i| i);
        self.text.floor_char_boundary((start + local).min(self.text.len()))
    }
}

pub(crate) struct BubbleSelection {
    state: Entity<Selection>,
    menu: Option<Point<Pixels>>,
    focus: FocusHandle,
    pub(super) runs: Runs,
}

impl BubbleSelection {
    pub fn new(state: &Entity<Selection>, window: &Window, cx: &App) -> Self {
        let mut runs = Runs::default();
        let selection = state.read(cx);
        if selection.focus.is_focused(window) {
            runs.selected = selection.range.clone();
        }
        Self {
            menu: selection
                .menu
                .filter(|_| selection.focus.is_focused(window)),
            focus: selection.focus.clone(),
            state: state.clone(),
            runs,
        }
    }

    pub(super) fn open_menu(&self) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + use<> {
        let state = self.state.clone();
        // A right click in the bubble padding is outside the inner text hitbox.
        let selected = self.runs.selected.clone();
        move |event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            state.update(cx, |s, cx| {
                s.range = selected.clone();
                window.focus(&s.focus, cx);
                s.anchor = None;
                s.menu = Some(event.position);
                cx.notify();
            });
        }
    }

    pub(super) fn wrap(self, content: impl IntoElement) -> impl IntoElement {
        let state = self.state;
        let runs = Rc::new(self.runs);
        let menu = self
            .menu
            .map(|position| context_menu(position, state.clone(), runs.clone()));
        let escape = state.clone();
        let focus = self.focus;
        let down = state.clone();
        let hit = runs.clone();
        let drag = state.clone();
        let positions = runs.clone();
        let select = state.clone();
        let len = runs.text.len();
        let finish = move |ev: &gpui::MouseUpEvent, _: &mut Window, cx: &mut App| {
            if drag.read(cx).anchor.is_some() {
                drag.update(cx, |s, cx| {
                    let anchor = s.anchor.take().unwrap();
                    let end = positions.index(ev.position);
                    s.range = anchor.extend(&positions.text, end);
                    cx.notify();
                });
            }
        };
        let outside = state.clone();
        let moving = state.clone();
        let layout = runs.clone();
        div()
            .id(("bubble-text", state.entity_id()))
            .track_focus(&focus)
            .key_context("BubbleText")
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                window.focus(&focus, cx);
                let at = hit.index(ev.position);
                down.update(cx, |s, cx| {
                    s.menu = None;
                    s.anchor = None;
                    s.range = match ev.click_count {
                        1 => {
                            s.anchor = Some(Anchor::Caret(at));
                            at..at
                        }
                        2 => {
                            let word = line_input::word_at(&hit.text, at);
                            s.anchor = Some(Anchor::Word(word.start, word.end));
                            word
                        }
                        _ => 0..len,
                    };
                    cx.notify();
                });
            })
            .when(menu.is_none() && runs.selecting(), |el| {
                el.on_mouse_down_out(move |_, _, cx| {
                    outside.update(cx, |s, cx| {
                        s.anchor = None;
                        s.range = 0..0;
                        cx.notify();
                    });
                })
            })
            .when(menu.is_some(), |el| {
                el.on_action(move |_: &crate::app::CancelOverlay, _, cx| {
                    dismiss(&escape, cx);
                })
            })
            .on_mouse_move(move |ev, _, cx| {
                if let Some(anchor) = moving.read(cx).anchor {
                    let end = layout.index(ev.position);
                    let range = anchor.extend(&layout.text, end);
                    if moving.read(cx).range != range {
                        moving.update(cx, |s, cx| {
                            s.range = range;
                            cx.notify();
                        });
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, finish.clone())
            .on_mouse_up_out(MouseButton::Left, finish)
            .on_action(move |_: &line_input::SelectAll, _, cx| {
                select.update(cx, |s, cx| {
                    s.menu = None;
                    s.range = 0..len;
                    cx.notify();
                });
            })
            .on_action(move |_: &line_input::Copy, _, cx| {
                if let Some(value) = runs
                    .text
                    .get(state.read(cx).range.clone())
                    .filter(|v| !v.is_empty())
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(value.to_owned()));
                }
            })
            .child(content)
            .children(menu)
    }
}

fn dismiss(state: &Entity<Selection>, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.menu = None;
        cx.notify();
    });
}

fn context_menu(
    position: Point<Pixels>,
    state: Entity<Selection>,
    runs: Rc<Runs>,
) -> impl IntoElement {
    let outside = state.clone();
    let len = runs.text.len();
    let copy = |range: Range<usize>| {
        let state = state.clone();
        let runs = runs.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            if let Some(text) = runs.text.get(range.clone()) {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
            }
            dismiss(&state, cx);
        }
    };
    let menu = div()
        .id("bubble-context-menu")
        .occlude()
        .shadow_lg()
        .w(px(184.))
        .p(px(6.))
        .rounded(px(16.))
        .bg(theme::popover_bg())
        .border_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .gap(px(2.))
        .cursor_default()
        .on_mouse_down_out(move |_, _, cx| dismiss(&outside, cx))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(|_, _, cx| cx.stop_propagation())
        .when(runs.selecting(), |el| {
            el.child(super::popover_menu_item(
                "copy-selection",
                IconName::Copy,
                "Copy selection",
                false,
                copy(runs.selected.clone()),
            ))
        })
        .child(super::popover_menu_item(
            "copy-message",
            IconName::Message,
            "Copy message",
            false,
            copy(0..len),
        ))
        .child(super::popover_menu_item(
            "select-all",
            IconName::SelectAll,
            "Select all",
            false,
            move |_, window, cx| {
                state.update(cx, |s, cx| {
                    window.focus(&s.focus, cx);
                    s.range = 0..len;
                    s.menu = None;
                    cx.notify();
                });
            },
        ));
    div().absolute().size(px(0.)).child(gpui::deferred(
        gpui::anchored()
            .position(position)
            .snap_to_window_with_margin(px(8.))
            .child(crate::motion::reveal("text-menu-open", menu)),
    ))
}

#[test]
fn copied_text_preserves_paragraphs_and_code_without_markdown_delimiters() {
    let mut runs = Runs::default();
    let _ = super::assistant_content(
        "Příliš **žluťoučký** kůň.\n\nViz `kód`, PR (#123).\n```rs\nlet x = 1;\n    x\n```\nKonec.",
        &[],
        &mut runs,
    );
    assert_eq!(
        runs.text,
        "Příliš žluťoučký kůň.\n\nViz kód, PR (#123).\nlet x = 1;\n    x\nKonec."
    );
}

#[test]
fn double_click_drag_extends_by_whole_words_in_both_directions() {
    let text = "Příliš žluťoučký kůň.";
    let word = line_input::word_at(text, text.find('ť').unwrap());
    let anchor = Anchor::Word(word.start, word.end);
    assert_eq!(&text[anchor.extend(text, word.start)], "žluťoučký");
    assert_eq!(&text[anchor.extend(text, 1)], "Příliš žluťoučký");
    assert_eq!(&text[anchor.extend(text, text.find('ů').unwrap())], "žluťoučký kůň");
}
