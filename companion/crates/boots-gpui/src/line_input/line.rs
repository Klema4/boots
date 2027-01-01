//! Draws the text, caret and selection of a field.

use super::*;
use gpui::{
    Element, ElementId, ElementInputHandler, GlobalElementId, PaintQuad, ShapedLine, Style, TextRun,
    UnderlineStyle, relative,
};

/// Lays out and paints a field with one line.
pub(super) struct LineInputElement {
    pub(super) input: Entity<LineInput>,
}

pub(super) struct LineInputPrepaint {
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

        let cursor_pos = if content.is_empty() {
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
