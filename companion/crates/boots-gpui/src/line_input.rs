//! Text fields with IME / native input (`EntityInputHandler`), adapted from GPUI's `input` example.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill,
    point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme;

actions!(
    boots_line_input,
    [
        NewLine,
        Up,
        Down,
        SelectUp,
        SelectDown,
        Backspace,
        Delete,
        DeleteWordBackward,
        DeleteWordForward,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
    ]
);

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
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    scroll_x: Pixels,
    is_selecting: bool,
    masked: bool,
    on_paste_image: Option<Box<dyn Fn(gpui::Image, &mut Window, &mut App) + 'static>>,
}

// A hit on the right half of the last glyph lands at the next caret.
pub(crate) fn word_at(text: &str, at: usize) -> Range<usize> {
    let mut previous = 0..0;
    for (start, part) in text.split_word_bound_indices() {
        let end = start + part.len();
        if at < end {
            if start == at && !previous.is_empty() && !part.chars().any(char::is_alphanumeric)
                && text[previous.clone()].chars().any(char::is_alphanumeric)
            {
                return previous;
            }
            return start..end;
        }
        previous = start..end;
    }
    previous
}

/// Byte offset where Option+Backspace (Ctrl+Backspace elsewhere) should stop.
pub(crate) fn previous_word_boundary(text: &str, offset: usize) -> usize {
    let mut end = offset.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if end == 0 {
        return 0;
    }
    if text[..end].ends_with('\n') {
        return end - 1;
    }
    let mut skipped_space = false;
    for (start, part) in text[..end].split_word_bound_indices().rev() {
        let is_newline = part.contains('\n');
        let is_ws = !is_newline && part.chars().all(char::is_whitespace);
        if is_newline {
            return if skipped_space {
                start + part.len()
            } else {
                start + part.len() - 1
            };
        }
        if is_ws {
            skipped_space = true;
            continue;
        }
        return start;
    }
    0
}

/// Byte offset where Option+Delete (Ctrl+Delete elsewhere) should stop.
pub(crate) fn next_word_boundary(text: &str, offset: usize) -> usize {
    let mut start = offset.min(text.len());
    while !text.is_char_boundary(start) {
        start += 1;
    }
    if start >= text.len() {
        return text.len();
    }
    if text[start..].starts_with('\n') {
        return start + 1;
    }
    let mut skipped_space = false;
    for (rel, part) in text[start..].split_word_bound_indices() {
        let seg_start = start + rel;
        let seg_end = seg_start + part.len();
        let is_newline = part.contains('\n');
        let is_ws = !is_newline && part.chars().all(char::is_whitespace);
        if is_newline {
            return if skipped_space { seg_start } else { seg_start + 1 };
        }
        if is_ws {
            skipped_space = true;
            continue;
        }
        return seg_end;
    }
    text.len()
}

#[test]
fn double_click_selects_unicode_words_at_either_edge() {
    for at in [5, 6, 11] {
        assert_eq!(&"Ahoj světe!"[word_at("Ahoj světe!", at)], "světe");
    }
    assert_eq!(word_at("", 0), 0..0);
    assert_eq!(word_at("one two", 7), 4..7);
    assert_eq!(word_at("one two", 3), 0..3);
    assert_eq!(word_at("👩‍💻", 0), 0.."👩‍💻".len());
}

#[test]
fn word_delete_boundaries_handle_unicode_spaces_and_newlines() {
    assert_eq!(previous_word_boundary("", 0), 0);
    assert_eq!(previous_word_boundary("hello world", 11), 6);
    assert_eq!(previous_word_boundary("hello world   ", 14), 6);
    assert_eq!(previous_word_boundary("hello   ", 8), 0);
    assert_eq!(previous_word_boundary("   ", 3), 0);
    assert_eq!(previous_word_boundary("Ahoj světe", "Ahoj světe".len()), 5);
    assert_eq!(previous_word_boundary("Ahoj světe!", "Ahoj světe!".len()), "Ahoj světe".len());
    assert_eq!(previous_word_boundary("foo_bar baz", 11), 8);
    assert_eq!(previous_word_boundary("foo_bar", 7), 0);
    assert_eq!(previous_word_boundary("hello\nworld", 11), 6);
    assert_eq!(previous_word_boundary("hello\n", 6), 5);
    assert_eq!(previous_word_boundary("hello\n   ", 9), 6);
    assert_eq!(previous_word_boundary("hello\n\n", 7), 6);
    assert_eq!(previous_word_boundary("hi 👩‍💻", "hi 👩‍💻".len()), 3);

    assert_eq!(next_word_boundary("", 0), 0);
    assert_eq!(next_word_boundary("hello world", 0), 5);
    assert_eq!(next_word_boundary("   hello world", 0), 8);
    assert_eq!(next_word_boundary("hello world", 5), 11);
    assert_eq!(next_word_boundary("Ahoj světe", 5), "Ahoj světe".len());
    assert_eq!(next_word_boundary("hello\nworld", 5), 6);
    assert_eq!(next_word_boundary("hello   \nworld", 5), 8);
    assert_eq!(next_word_boundary("hello   ", 5), 8);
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
            is_selecting: false,
            masked: false,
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

    fn move_row(&mut self, direction: f32, select: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(layout) = self.area.as_ref().and_then(|area| area.layout.as_ref()) else {
            return;
        };
        let Some(mut pos) = layout.position_for_index(self.cursor_offset()) else {
            return;
        };
        pos.y += layout.line_height() * (direction + 0.5);
        let index = self.index_for_mouse_position(pos);
        if select {
            self.select_to(index, window, cx);
        } else {
            self.move_to(index, window, cx);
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
        Self {
            area: None,
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: "Enter code or password".into(),
            variant: LineInputVariant::Form,
            caret_color: None,
            key_context: "PairingInput",
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.),
            is_selecting: false,
            masked: true,
            on_paste_image: None,
        }
    }

    pub fn composer(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut field = Self::textarea(placeholder, cx);
        field.variant = LineInputVariant::Composer;
        field.caret_color = Some(theme::accent_primary());
        field.key_context = "ComposerInput";
        field
    }

    pub fn insert_newline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    pub fn search(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            area: None,
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: placeholder.into(),
            variant: LineInputVariant::Search,
            caret_color: None,
            key_context: "SearchInput",
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.),
            is_selecting: false,
            masked: false,
            on_paste_image: None,
        }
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
        }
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

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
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

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_text = self.normalize_input(new_text);
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + &new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete_word_backward(
        &mut self,
        _: &DeleteWordBackward,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            let prev = if self.masked {
                0
            } else {
                previous_word_boundary(&self.content, self.cursor_offset())
            };
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete_word_forward(
        &mut self,
        _: &DeleteWordForward,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            let next = if self.masked {
                self.content.len()
            } else {
                next_word_boundary(&self.content, self.cursor_offset())
            };
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.focus(&self.focus_handle, cx);
        window.request_virtual_keyboard();
        let at = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(at, window, cx);
        } else if event.click_count >= 2 {
            self.is_selecting = false;
            self.selected_range = if self.masked || event.click_count > 2 {
                0..self.content.len()
            } else {
                word_at(&self.content, at)
            };
            self.selection_reversed = false;
            window.notify_text_selection_changed(&self.focus_handle);
            cx.notify();
        } else {
            self.move_to(at, window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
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
            self.replace_text_in_range(None, &text, window, cx);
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
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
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
        LineInput::replace_text_in_range(self, range_utf16, new_text, window, cx);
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

struct LineInputElement {
    input: Entity<LineInput>,
}

struct LineInputPrepaint {
    scroll_x: Pixels,
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl Element for LineInputElement {
    type RequestLayoutState = ();
    type PrepaintState = LineInputPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();

        let (display_text, text_color, display_masked) = if content.is_empty() {
            (input.placeholder.clone(), theme::muted(), false)
        } else if input.masked {
            let count = content.graphemes(true).count();
            ("•".repeat(count).into(), theme::on_surface(), true)
        } else {
            (content.clone(), theme::on_surface(), false)
        };
        let to_display_idx = |byte_idx: usize| -> usize {
            if !display_masked {
                return byte_idx;
            }
            let clamped = byte_idx.min(content.len());
            content
                .grapheme_indices(true)
                .take_while(|(i, _)| *i < clamped)
                .count()
                * '•'.len_utf8()
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs =
            if let Some(marked_range) = input.marked_range.as_ref().filter(|_| !display_masked) {
                vec![
                    TextRun {
                        len: marked_range.start,
                        ..run.clone()
                    },
                    TextRun {
                        len: marked_range.end - marked_range.start,
                        underline: Some(UnderlineStyle {
                            color: Some(run.color),
                            thickness: px(1.0),
                            wavy: false,
                        }),
                        ..run.clone()
                    },
                    TextRun {
                        len: display_text.len() - marked_range.end,
                        ..run
                    },
                ]
                .into_iter()
                .filter(|r| r.len > 0)
                .collect()
            } else {
                vec![run]
            };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let cursor_pos = if content_is_empty(input) {
            px(0.)
        } else {
            line.x_for_index(to_display_idx(cursor))
        };
        // Scroll just enough to keep the caret visible. Paint and hit testing
        // share this offset so selections stay aligned in narrow fields.
        let visible = (bounds.size.width - px(2.)).max(px(0.));
        let scroll_x = if input.focus_handle.is_focused(window) {
            input
                .scroll_x
                .min((line.width - visible).max(px(0.)))
                .min(cursor_pos)
                .max(cursor_pos - visible)
        } else {
            px(0.)
        };
        let caret = input.caret_color.unwrap_or_else(theme::accent);
        let (selection, cursor_quad) = if selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() - scroll_x + cursor_pos, bounds.top() + px(1.)),
                        size(
                            px(1.75),
                            (bounds.bottom() - bounds.top() - px(2.)).max(px(14.)),
                        ),
                    ),
                    caret,
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() - scroll_x
                                + line.x_for_index(to_display_idx(selected_range.start)),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() - scroll_x
                                + line.x_for_index(to_display_idx(selected_range.end)),
                            bounds.bottom(),
                        ),
                    ),
                    theme::accent_selection(caret),
                )),
                None,
            )
        };
        LineInputPrepaint {
            scroll_x,
            line: Some(line),
            cursor: cursor_quad,
            selection,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            if let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            let line = prepaint.line.take().unwrap();
            self.input.update(cx, |input, _cx| {
                input.last_layout = Some(line.clone());
                input.last_bounds = Some(bounds);
                input.scroll_x = prepaint.scroll_x;
            });
            line.paint(
                point(bounds.left() - prepaint.scroll_x, bounds.top()),
                window.line_height(),
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            )
            .unwrap();

            if focus_handle.is_focused(window)
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });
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
            .track_focus(&self.focus_handle)
            .tab_stop(true)
            .cursor(CursorStyle::IBeam)
            .flex()
            .items_center()
            .on_action(cx.listener(|this, _: &NewLine, window, cx| {
                this.insert_newline(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Up, w, cx| this.move_row(-1., false, w, cx)))
            .on_action(cx.listener(|this, _: &Down, w, cx| this.move_row(1., false, w, cx)))
            .on_action(cx.listener(|this, _: &SelectUp, w, cx| this.move_row(-1., true, w, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, w, cx| this.move_row(1., true, w, cx)))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word_backward))
            .on_action(cx.listener(Self::delete_word_forward))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                this.select_to(this.previous_boundary(this.cursor_offset()), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                this.select_to(this.next_boundary(this.cursor_offset()), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                this.move_to(0, window, cx);
                this.select_to(this.content.len(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &Home, window, cx| this.move_to(0, window, cx)))
            .on_action(cx.listener(|this, _: &End, window, cx| {
                this.move_to(this.content.len(), window, cx);
            }))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                if !this.masked && !this.selected_range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        this.content[this.selected_range.clone()].to_string(),
                    ));
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, window, cx| {
                if !this.masked && !this.selected_range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        this.content[this.selected_range.clone()].to_string(),
                    ));
                    this.replace_text_in_range(None, "", window, cx);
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

const INPUT_CONTEXTS: [&str; 5] = [
    "TextArea",
    "TextInput",
    "ComposerInput",
    "PairingInput",
    "SearchInput",
];

/// The key that goes with C and V: Command on macOS, Ctrl elsewhere.
macro_rules! main_key {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}
pub(crate) use main_key;

/// The modifier for word deletion: Option on macOS, Ctrl elsewhere.
macro_rules! word_key {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("alt-", $key) } else { concat!("ctrl-", $key) }
    };
}

pub const SEND_KEYS: &str = if cfg!(target_os = "macos") { "⌘↩" } else { "Ctrl+Enter" };

pub fn register_line_input_bindings(cx: &mut App) {
    let mut bindings = Vec::new();
    for ctx in INPUT_CONTEXTS {
        let c = Some(ctx);
        bindings.extend([
            gpui::KeyBinding::new("backspace", Backspace, c),
            gpui::KeyBinding::new("delete", Delete, c),
            gpui::KeyBinding::new(word_key!("backspace"), DeleteWordBackward, c),
            gpui::KeyBinding::new(word_key!("delete"), DeleteWordForward, c),
            gpui::KeyBinding::new("left", Left, c),
            gpui::KeyBinding::new("right", Right, c),
            gpui::KeyBinding::new("shift-left", SelectLeft, c),
            gpui::KeyBinding::new("shift-right", SelectRight, c),
            gpui::KeyBinding::new(main_key!("a"), SelectAll, c),
            gpui::KeyBinding::new(main_key!("v"), Paste, c),
            gpui::KeyBinding::new(main_key!("c"), Copy, c),
            gpui::KeyBinding::new(main_key!("x"), Cut, c),
            gpui::KeyBinding::new("home", Home, c),
            gpui::KeyBinding::new("end", End, c),
        ]);
    }
    let bubble = Some("BubbleText");
    bindings.extend([
        gpui::KeyBinding::new(main_key!("c"), Copy, bubble),
        gpui::KeyBinding::new(main_key!("a"), SelectAll, bubble),
        gpui::KeyBinding::new("ctrl-c", Copy, bubble),
        gpui::KeyBinding::new("ctrl-a", SelectAll, bubble),
    ]);
    bindings.push(gpui::KeyBinding::new("enter", NewLine, Some("TextArea")));
    for area in [Some("TextArea"), Some("ComposerInput")] {
        bindings.extend([
            gpui::KeyBinding::new("shift-enter", NewLine, area),
            gpui::KeyBinding::new("up", Up, area),
            gpui::KeyBinding::new("down", Down, area),
            gpui::KeyBinding::new("shift-up", SelectUp, area),
            gpui::KeyBinding::new("shift-down", SelectDown, area),
        ]);
    }
    cx.bind_keys(bindings);
}

pub fn labeled_field(label: impl Into<SharedString>, input: Entity<LineInput>) -> impl IntoElement {
    let label = label.into();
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
                .child(label),
        )
        .child(input)
}

fn content_is_empty(input: &LineInput) -> bool {
    input.content.is_empty()
}
