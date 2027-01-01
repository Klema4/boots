//! The scrolled list of messages. Only the rows on the screen are drawn, so a
//! long chat costs as much as a short one. GPUI keeps the heights of the rest.

use super::*;
use crate::widgets::Selection;
use gpui::{FollowMode, ListAlignment, ListOffset, ListState};

/// The list has one row before the messages (title) and one after (routines).
pub(super) const HEADER: usize = 1;
const AROUND: usize = HEADER + 1;
/// GPUI scrolls lists by 20 px for a line of the wheel, the rest of the app by 28.
const WHEEL_EXTRA: f32 = 8.;

pub(super) struct ChatList {
    pub state: ListState,
    session: Option<String>,
    compact: bool,
    rows: Vec<Row>,
}

/// What belongs to a message and must survive while it is off the screen.
struct Row {
    key: i64,
    size: RowSize,
    selection: Entity<Selection>,
}

/// The parts of a message that change its height.
#[derive(PartialEq)]
struct RowSize {
    text: usize,
    images: usize,
    reactions: usize,
    tools: usize,
    expanded: bool,
    choices: bool,
}

impl RowSize {
    fn of(line: &ChatLine) -> Self {
        Self {
            text: line.text.len(),
            images: line.images.len(),
            reactions: line.reactions.len(),
            tools: line.tool_calls.len(),
            expanded: line.tools_expanded,
            choices: line.choices.is_some(),
        }
    }
}

fn key((index, line): (usize, &ChatLine)) -> i64 {
    line.seq.unwrap_or(-1 - index as i64)
}

impl ChatList {
    pub fn new() -> Self {
        let state = ListState::new(AROUND, ListAlignment::Top, px(200.)).measure_all();
        state.set_follow_mode(FollowMode::Tail);
        Self { state, session: None, compact: false, rows: Vec::new() }
    }

    pub fn selection(&self, index: usize) -> &Entity<Selection> {
        &self.rows[index].selection
    }

    fn on_screen(&self, item: usize) -> bool {
        self.state.item_is_above_viewport(item) == Some(false)
            && self.state.item_is_below_viewport(item) == Some(false)
    }
}

impl BootsApp {
    /// Tells the list which messages came, went or changed since the last frame.
    pub(super) fn sync_chat_list(&mut self, cx: &mut Context<Self>) {
        let list = &mut self.chat_list;
        let lines = &self.messages;
        let other_chat = list.session != self.session_id;
        if other_chat || (lines.is_empty() && !list.rows.is_empty()) {
            list.session.clone_from(&self.session_id);
            list.rows.clear();
            list.state.reset(AROUND);
            list.state.set_follow_mode(FollowMode::Tail);
        }
        if list.compact != self.prefs.compact_messages {
            list.compact = self.prefs.compact_messages;
            list.state.remeasure();
        }

        let same = |(row, line): &(&Row, (usize, &ChatLine))| row.key == key(*line);
        let start = list.rows.iter().zip(lines.iter().enumerate()).take_while(same).count();
        let end = list.rows[start..]
            .iter()
            .rev()
            .zip(lines.iter().enumerate().skip(start).rev())
            .take_while(same)
            .count();
        let gone = start..list.rows.len() - end;
        let new = start..lines.len() - end;
        if !gone.is_empty() || !new.is_empty() {
            let added: Vec<_> = lines
                .iter()
                .enumerate()
                .take(new.end)
                .skip(new.start)
                .map(|(index, line)| Row {
                    key: key((index, line)),
                    size: RowSize::of(line),
                    selection: cx.new(Selection::new),
                })
                .collect();
            // A row with a selection stays alive when it is scrolled away.
            let focus: Vec<_> = added.iter().map(|row| Some(row.selection.focus_handle(cx))).collect();
            list.state.splice_focusable(gone.start + HEADER..gone.end + HEADER, focus);
            list.rows.splice(gone, added);
            // Also makes the list measure the new rows.
            list.state.remeasure_items(0..HEADER);
        }

        for (index, line) in lines.iter().enumerate() {
            let size = RowSize::of(line);
            if list.rows[index].size != size {
                list.rows[index].size = size;
                let item = index + HEADER;
                // The list measures what is on the screen in every frame.
                if !list.on_screen(item) {
                    list.state.remeasure_items(item..item + 1);
                }
            }
        }
    }

    /// Shows the newest message and stays there until the user scrolls up.
    pub(super) fn follow_chat(&self) {
        self.chat_list.state.set_follow_mode(FollowMode::Tail);
    }

    pub(crate) fn chat_at_bottom(&self) -> bool {
        self.chat_list.state.is_following_tail()
    }

    /// Puts a message at the top of the chat.
    pub(super) fn scroll_to_message(&mut self, index: usize, cx: &mut Context<Self>) {
        self.sync_chat_list(cx);
        self.chat_list.state.scroll_to(ListOffset { item_ix: index + HEADER, offset_in_item: px(0.) });
    }

    pub(super) fn scroll_chat_page(&mut self, pages: f32, cx: &mut Context<Self>) {
        if self.screen != Screen::Main || self.overlay != Overlay::None {
            return;
        }
        let list = &self.chat_list.state;
        let page = list.viewport_bounds().size.height - px(theme::TOOLBAR_HEIGHT + 40.);
        list.scroll_by(page.max(px(0.)) * pages);
        cx.notify();
    }

    /// Runs after the list has handled the same event.
    pub(super) fn on_chat_wheel(&mut self, event: &gpui::ScrollEvent, cx: &mut Context<Self>) {
        if let gpui::ScrollDelta::Lines(lines) = event.delta {
            self.chat_list.state.scroll_by(px(-lines.y * WHEEL_EXTRA));
            cx.notify();
        }
        cx.stop_propagation();
    }

    pub(super) fn chat_bar(&self) -> crate::scrollbar::Bar {
        crate::scrollbar::Bar::new(&self.chat_list.state, theme::TOOLBAR_HEIGHT)
    }
}
