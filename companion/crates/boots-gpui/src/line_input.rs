//! Text fields with IME / native input (`EntityInputHandler`), adapted from GPUI's `input` example.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Role, SharedString, UTF16Selection, Window, div, fill, point,
    prelude::*, px, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme;

mod history;
mod keys;
mod line;
#[cfg(test)]
mod tests;
mod words;

use history::{Edit, History, Snapshot};
pub(crate) use keys::{
    Copy, Cut, Paste, Platform, Redo, SEND_KEYS, SelectAll, Undo, bind, bindings,
};
use keys::{Erase, Motion, Move, NewLine};
use line::LineInputElement;
pub(crate) use words::word_at;
use words::{next_word_boundary, next_word_start, previous_word_boundary};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LineInputVariant {
    Form,
    Composer,
    Search,
}

#[derive(Default)]
struct TextArea {
    layout: Option<gpui::TextLayout>,
    scroll: gpui::ScrollHandle,
    last_cursor: Option<usize>,
    /// Where the caret wants to be when it passes through shorter rows.
    goal_x: Option<Pixels>,
}

/// What a click selects. Dragging then extends by the same unit.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Character,
    Word,
    Paragraph,
    All,
}

pub struct LineInput {
    area: Option<TextArea>,
    focus_handle: FocusHandle,
    pub content: SharedString,
    placeholder: SharedString,
    variant: LineInputVariant,
    caret_color: Option<gpui::Hsla>,
    key_context: &'static str,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<gpui::ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    scroll_x: Pixels,
    /// The first selected unit while the mouse button is down.
    drag: Option<(Range<usize>, Unit)>,
    masked: bool,
    /// The name for screen readers. Without one they read the placeholder.
    label: Option<SharedString>,
    history: History,
    on_paste_image: Option<Box<dyn Fn(gpui::Image, &mut Window, &mut App) + 'static>>,
}

impl LineInput {
    pub fn new(
        initial: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            area: None,
            focus_handle: cx.focus_handle(),
            content: initial.into(),
            placeholder: placeholder.into(),
            variant: LineInputVariant::Form,
            caret_color: None,
            key_context: "TextInput",
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.),
            drag: None,
            masked: false,
            label: None,
            history: History::default(),
            on_paste_image: None,
        }
    }

    pub fn textarea(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut field = Self::new("", placeholder, cx);
        field.key_context = "TextArea";
        field.area = Some(TextArea::default());
        field
    }

    fn normalize_input(&self, text: &str) -> String {
        if self.area.is_some() {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.replace(['\n', '\r'], "")
        }
    }

    pub fn password(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut input = Self::new("", placeholder, cx);
        input.masked = true;
        input
    }

    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        self.masked = masked;
        self.last_layout = None;
        cx.notify();
    }

    pub fn pairing_code(cx: &mut Context<Self>) -> Self {
        let mut field = Self::password("Enter code or password", cx);
        field.key_context = "PairingInput";
        field
    }

    pub fn composer(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut field = Self::textarea(placeholder, cx);
        field.variant = LineInputVariant::Composer;
        field.caret_color = Some(theme::accent_primary());
        field.key_context = "ComposerInput";
        field
    }

    pub fn insert_newline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(self.selected_range.clone(), "\n", Edit::Typing, window, cx);
    }

    pub fn search(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut field = Self::new("", placeholder, cx);
        field.variant = LineInputVariant::Search;
        field.key_context = "SearchInput";
        field
    }

    pub fn set_on_paste_image(
        &mut self,
        handler: impl Fn(gpui::Image, &mut Window, &mut App) + 'static,
    ) {
        self.on_paste_image = Some(Box::new(handler));
    }

    pub fn set_caret_color(&mut self, color: gpui::Hsla, cx: &mut Context<Self>) {
        self.caret_color = Some(color);
        cx.notify();
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn text(&self) -> String {
        self.content.to_string()
    }

    /// Update displayed text when no window handle is available (e.g. async task).
    pub fn set_content(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.content = text;
        if let Some(area) = &mut self.area {
            area.layout = None;
            area.scroll.set_offset(point(px(0.), px(0.)));
            area.last_cursor = None;
            area.goal_x = None;
        }
        self.history = History::default();
        let len = self.content.len();
        self.selected_range = len..len;
        self.selection_reversed = false;
        self.marked_range = None;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_content("", cx);
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn select(&mut self, range: Range<usize>, reversed: bool, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = range;
        self.selection_reversed = reversed;
        if let Some(area) = &mut self.area {
            area.goal_x = None;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.select(offset..offset, false, window, cx);
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let anchor = if self.selection_reversed {
            self.selected_range.end
        } else {
            self.selected_range.start
        };
        self.select(anchor.min(offset)..anchor.max(offset), offset < anchor, window, cx);
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        if let Some(area) = &self.area {
            let Some(layout) = &area.layout else { return 0 };
            let index = layout.index_for_position(position).unwrap_or_else(|i| i);
            return self
                .content
                .floor_char_boundary(index.min(self.content.len()));
        }
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        let raw_idx = line.closest_index_for_x(position.x - bounds.left() + self.scroll_x);
        if self.masked {
            let bullets = raw_idx / '•'.len_utf8();
            self.content
                .grapheme_indices(true)
                .nth(bullets)
                .map(|(i, _)| i)
                .unwrap_or(self.content.len())
        } else {
            raw_idx
        }
    }

    /// The text between the line breaks around a position.
    fn paragraph_at(&self, at: usize) -> Range<usize> {
        let start = self.content[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = self.content[at..].find('\n').map_or(self.content.len(), |i| at + i);
        start..end
    }

    /// The first or last position on the row with the caret, as it is wrapped on screen.
    fn row_edge(&self, end: bool) -> usize {
        let at = self.cursor_offset();
        let paragraph = self.paragraph_at(at);
        let layout = self.area.as_ref().and_then(|area| area.layout.as_ref());
        if let Some(layout) = layout
            && let Some(caret) = layout.position_for_index(at)
        {
            let bounds = layout.bounds();
            let x = if end { bounds.right() + px(1.) } else { bounds.left() };
            let mut index = self.index_for_mouse_position(point(x, caret.y + layout.line_height() / 2.));
            // A wrapped row ends where the next one starts. Stay on this one.
            if end && layout.position_for_index(index).is_some_and(|next| next.y > caret.y) {
                index = self.previous_boundary(index);
            }
            return index.clamp(paragraph.start, paragraph.end);
        }
        if end { paragraph.end } else { paragraph.start }
    }

    /// Where the caret lands this many rows away, and the column it aims for.
    fn row_away(&self, rows: f32) -> (usize, Option<Pixels>) {
        let edge = if rows < 0. { 0 } else { self.content.len() };
        let Some(area) = &self.area else {
            return (edge, None);
        };
        let Some(layout) = &area.layout else {
            return (edge, None);
        };
        let Some(caret) = layout.position_for_index(self.cursor_offset()) else {
            return (edge, None);
        };
        let x = area.goal_x.unwrap_or(caret.x);
        let y = caret.y + layout.line_height() * (rows + 0.5);
        let bounds = layout.bounds();
        if y < bounds.top() || y > bounds.bottom() {
            return (edge, None);
        }
        (self.index_for_mouse_position(point(x, y)), Some(x))
    }

    fn target(&self, motion: Motion) -> (usize, Option<Pixels>) {
        let at = self.cursor_offset();
        let len = self.content.len();
        let page = self.area.as_ref().map_or(1., |area| {
            let rows = area.layout.as_ref().map_or(1., |layout| {
                area.scroll.bounds().size.height / layout.line_height()
            });
            (rows - 1.).max(1.).floor()
        });
        let index = match motion {
            Motion::Up => return self.row_away(-1.),
            Motion::Down => return self.row_away(1.),
            Motion::PageUp => return self.row_away(-page),
            Motion::PageDown => return self.row_away(page),
            Motion::Left => self.previous_boundary(at),
            Motion::Right => self.next_boundary(at),
            // Stopping at words would reveal where they are in a hidden password.
            Motion::WordLeft | Motion::LineStart if self.masked => 0,
            Motion::WordRight | Motion::NextWord | Motion::LineEnd if self.masked => len,
            Motion::WordLeft => previous_word_boundary(&self.content, at),
            Motion::WordRight => next_word_boundary(&self.content, at),
            Motion::NextWord => next_word_start(&self.content, at),
            Motion::LineStart => self.row_edge(false),
            Motion::LineEnd => self.row_edge(true),
            Motion::Start => 0,
            Motion::End => len,
        };
        (index, None)
    }

    fn on_move(&mut self, action: &Move, window: &mut Window, cx: &mut Context<Self>) {
        // Without pages of its own, the field lets the chat scroll.
        let scrolls = self.area.as_ref().is_some_and(|area| area.scroll.max_offset().y > px(0.));
        if matches!(action.to, Motion::PageUp | Motion::PageDown) && !action.select && !scrolls {
            return cx.propagate();
        }
        if !action.select && !self.selected_range.is_empty() {
            // An arrow only drops the selection.
            match action.to {
                Motion::Left => return self.move_to(self.selected_range.start, window, cx),
                Motion::Right => return self.move_to(self.selected_range.end, window, cx),
                _ => {}
            }
        }
        let (index, goal_x) = self.target(action.to);
        if action.select {
            self.select_to(index, window, cx);
        } else {
            self.move_to(index, window, cx);
        }
        if let Some(area) = &mut self.area {
            area.goal_x = goal_x;
        }
    }

    fn on_erase(&mut self, action: &Erase, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            return self.edit(self.selected_range.clone(), "", Edit::Other, window, cx);
        }
        let at = self.cursor_offset();
        let mut index = self.target(action.to).0;
        if index == at {
            // At the edge of a line, join it with its neighbour.
            index = match action.to {
                Motion::LineStart => self.previous_boundary(at),
                Motion::LineEnd => self.next_boundary(at),
                _ => at,
            };
        }
        if index != at {
            // Letters go back together, a word or a line on its own.
            let edit = match action.to {
                Motion::Left | Motion::Right => Edit::Deleting,
                _ => Edit::Other,
            };
            self.edit(at.min(index)..at.max(index), "", edit, window, cx);
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            content: self.content.clone(),
            selected: self.selected_range.clone(),
            reversed: self.selection_reversed,
        }
    }

    /// Remembers the text before an edit, so that it can be undone.
    fn record(&mut self, text: &str, edit: Edit, cx: &App) {
        // Hidden text is never kept. Composing an accent is one edit.
        if self.masked || self.marked_range.is_some() {
            return;
        }
        let before = &self.content[..self.selected_range.start];
        let new_word = text.starts_with(char::is_whitespace) && !before.ends_with(char::is_whitespace);
        let joins = edit == Edit::Deleting || !new_word;
        let now = cx.background_executor().now();
        self.history.record(self.snapshot(), edit, joins, now);
    }

    /// Every change of the text by the user ends here.
    fn edit(
        &mut self,
        range: Range<usize>,
        text: &str,
        edit: Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.normalize_input(text);
        self.record(&text, edit, cx);
        self.content = [&self.content[..range.start], &text, &self.content[range.end..]]
            .concat()
            .into();
        let caret = range.start + text.len();
        self.marked_range = None;
        self.history.finish(edit, caret, cx.background_executor().now());
        self.select(caret..caret, false, window, cx);
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn restore(&mut self, snapshot: Option<Snapshot>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snapshot) = snapshot else {
            return;
        };
        self.content = snapshot.content;
        self.select(snapshot.selected, snapshot.reversed, window, cx);
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_range.is_none() {
            let step = self.history.undo(self.snapshot());
            self.restore(step, window, cx);
        }
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_range.is_none() {
            let step = self.history.redo(self.snapshot());
            self.restore(step, window, cx);
        }
    }

    fn unit_at(&self, at: usize, unit: Unit) -> Range<usize> {
        match unit {
            Unit::Character => at..at,
            Unit::Word => word_at(&self.content, at),
            Unit::Paragraph => self.paragraph_at(at),
            Unit::All => 0..self.content.len(),
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        window.request_virtual_keyboard();
        let at = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(at, window, cx);
            let anchor = if self.selection_reversed {
                self.selected_range.end
            } else {
                self.selected_range.start
            };
            self.drag = Some((anchor..anchor, Unit::Character));
            return;
        }
        let unit = match event.click_count {
            0 | 1 => Unit::Character,
            _ if self.masked => Unit::All,
            2 => Unit::Word,
            3 if self.area.is_some() => Unit::Paragraph,
            _ => Unit::All,
        };
        let range = self.unit_at(at, unit);
        self.select(range.clone(), false, window, cx);
        self.drag = Some((range, unit));
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.drag = None;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((anchor, unit)) = self.drag.clone() {
            let over = self.unit_at(self.index_for_mouse_position(event.position), unit);
            let range = anchor.start.min(over.start)..anchor.end.max(over.end);
            self.select(range, over.start < anchor.start, window, cx);
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        // A hidden password must not reach the clipboard.
        let copied = !self.masked && !self.selected_range.is_empty();
        if copied {
            let text = self.content[self.selected_range.clone()].to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        copied
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        if let Some(handler) = self.on_paste_image.take() {
            if let Some(image) = item.entries().iter().find_map(|entry| match entry {
                gpui::ClipboardEntry::Image(img) => Some(img.clone()),
                _ => None,
            }) {
                handler(image, window, cx);
                self.on_paste_image = Some(handler);
                return;
            }
            self.on_paste_image = Some(handler);
        }
        if let Some(text) = item.text() {
            self.edit(self.selected_range.clone(), &text, Edit::Other, window, cx);
        }
    }
}

impl Focusable for LineInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for LineInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        if self.masked {
            return Some("•".repeat(self.content[range].encode_utf16().count()));
        }
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.range_from_utf16(&range_utf16);
        self.select(range, false, window, cx);
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        self.edit(range, new_text, Edit::Typing, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_text = self.normalize_input(new_text);
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.record(&new_text, Edit::Typing, cx);

        self.content =
            (self.content[0..range.start].to_owned() + &new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        let now = cx.background_executor().now();
        self.history.finish(Edit::Typing, self.cursor_offset(), now);
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if let Some(area) = &self.area {
            let layout = area.layout.as_ref()?;
            let start = layout.position_for_index(self.offset_from_utf16(range_utf16.start))?;
            return Some(Bounds::new(start, size(px(1.), layout.line_height())));
        }
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.text != self.content {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() - self.scroll_x + last_layout.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() - self.scroll_x + last_layout.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        if self.area.is_some() {
            return Some(self.offset_to_utf16(self.index_for_mouse_position(point)));
        }
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.text != self.content {
            return None;
        }
        let utf8_index = last_layout.closest_index_for_x(line_point.x + self.scroll_x);
        Some(self.offset_to_utf16(utf8_index))
    }
}

impl LineInput {
    fn render_area(
        &self,
        entity: Entity<Self>,
        scroll: gpui::ScrollHandle,
    ) -> impl IntoElement + use<> {
        let empty = self.content.is_empty();
        let composer = self.variant == LineInputVariant::Composer;
        let caret_color = self.caret_color.unwrap_or_else(theme::accent);
        let text = if empty {
            self.placeholder.clone()
        } else if self.content.ends_with('\n') {
            // Give the final empty line a layout and a caret position.
            format!("{}\u{200b}", self.content).into()
        } else {
            self.content.clone()
        };
        let mut highlights = Vec::new();
        if !self.selected_range.is_empty() {
            highlights.push((
                self.selected_range.clone(),
                gpui::HighlightStyle {
                    background_color: Some(theme::accent_selection(theme::accent())),
                    ..Default::default()
                },
            ));
        }
        let text = gpui::StyledText::new(text).with_highlights(highlights);
        let layout = text.layout().clone();
        let focus = self.focus_handle.clone();
        let cursor = self.cursor_offset();
        let show_caret = self.selected_range.is_empty();

        div()
            .id("area-scroll")
            .w_full()
            .max_h(px(120.))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(
                div()
                    .relative()
                    .w_full()
                    .min_h(px(if composer { 20. } else { 120. }))
                    .pr(px(2.))
                    .text_color(if empty {
                        theme::muted()
                    } else {
                        theme::text_primary()
                    })
                    .child(text)
                    .child(
                        gpui::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, cx| {
                                window.handle_input(
                                    &focus,
                                    ElementInputHandler::new(bounds, entity.clone()),
                                    cx,
                                );
                                let focused = focus.is_focused(window);
                                let pos = layout.position_for_index(cursor);
                                let height = layout.line_height();
                                entity.update(cx, |input, cx| {
                                    let Some(area) = input.area.as_mut() else {
                                        return;
                                    };
                                    area.layout = Some(layout);
                                    // Only follow the caret on edits or navigation, so wheel scrolling is independent.
                                    if focused
                                        && area.last_cursor != Some(cursor)
                                        && let Some(pos) = pos
                                    {
                                        area.last_cursor = Some(cursor);
                                        let viewport = scroll.bounds();
                                        let dy = (viewport.top() - pos.y).max(px(0.))
                                            + (viewport.bottom() - pos.y - height).min(px(0.));
                                        if dy != px(0.) {
                                            scroll.set_offset(scroll.offset() + point(px(0.), dy));
                                            cx.notify();
                                        }
                                    }
                                });
                                if focused
                                    && show_caret
                                    && let Some(pos) = pos
                                {
                                    window.paint_quad(fill(
                                        Bounds::new(pos, size(px(1.75), height)),
                                        caret_color,
                                    ));
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
    }
}

impl Render for LineInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(_window);
        let entity = cx.entity().clone();

        let (min_h, bg, rounded, px_val, py_val, text_sz) = match self.variant {
            LineInputVariant::Composer => (
                px(28.),
                gpui::transparent_black(),
                theme::radius_lg(),
                px(0.),
                px(4.),
                px(14.),
            ),
            LineInputVariant::Search => (
                px(32.),
                gpui::transparent_black(),
                theme::radius_md(),
                px(4.),
                px(4.),
                px(13.),
            ),
            LineInputVariant::Form => (
                px(38.),
                theme::input_bg(),
                theme::radius_lg(),
                px(15.),
                px(8.),
                px(theme::LABEL),
            ),
        };

        div()
            .id(("line-input", entity.entity_id()))
            .key_context(self.key_context)
            .role(if self.masked {
                Role::PasswordInput
            } else if self.variant == LineInputVariant::Search {
                Role::SearchInput
            } else if self.area.is_some() {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            })
            .aria_label(self.label.clone().unwrap_or_else(|| self.placeholder.clone()))
            .aria_placeholder(self.placeholder.clone())
            .when(!self.masked, |el| el.aria_value(self.content.clone()))
            .track_focus(&self.focus_handle)
            .tab_stop(true)
            .cursor(CursorStyle::IBeam)
            .flex()
            .items_center()
            .on_action(cx.listener(|this, _: &NewLine, window, cx| {
                this.insert_newline(window, cx);
            }))
            .on_action(cx.listener(Self::on_move))
            .on_action(cx.listener(Self::on_erase))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                this.select(0..this.content.len(), false, window, cx);
            }))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                this.copy(cx);
            }))
            .on_action(cx.listener(|this, _: &Cut, window, cx| {
                if this.copy(cx) {
                    this.edit(this.selected_range.clone(), "", Edit::Other, window, cx);
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .min_h(min_h)
            .px(px_val)
            .py(py_val)
            .bg(bg)
            .text_size(text_sz)
            .line_height(px(20.))
            .when(self.variant == LineInputVariant::Form, |el| {
                el.border_1()
                    .border_color(if focused {
                        theme::border_focus()
                    } else {
                        theme::border_subtle()
                    })
                    .rounded(rounded)
            })
            .text_color(theme::text_primary())
            .child(if let Some(area) = &self.area {
                self.render_area(entity, area.scroll.clone())
                    .into_any_element()
            } else {
                LineInputElement { input: entity }.into_any_element()
            })
    }
}

/// A field under its name. Screen readers use the same name.
#[derive(IntoElement)]
pub struct LabeledField {
    label: SharedString,
    input: Entity<LineInput>,
}

pub fn labeled_field(label: impl Into<SharedString>, input: Entity<LineInput>) -> LabeledField {
    LabeledField {
        label: label.into(),
        input,
    }
}

impl RenderOnce for LabeledField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label.clone();
        self.input.update(cx, |input, _| input.label = Some(label));
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .pl(px(14.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(theme::text_secondary())
                    .child(self.label),
            )
            .child(self.input)
    }
}
