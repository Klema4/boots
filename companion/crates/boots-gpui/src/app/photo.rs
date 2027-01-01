//! A picture over the whole window, with zoom and panning.

use super::*;
use crate::icons::IconName as Icon;
use crate::widgets::circle_button;
use gpui::{AnimationExt, ScrollDelta, rgba};

const LARGEST: f32 = 8.;
/// After a click.
const CLOSER: f32 = 2.5;

/// A photo over the whole window. Pinch, scroll the wheel or click to look closer.
pub(super) struct Photo {
    image: Arc<Image>,
    view: View,
    drag: Option<Drag>,
    /// So that Esc reaches the app and typing does not reach the message under the photo.
    pub(super) focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

struct Drag {
    last: gpui::Point<gpui::Pixels>,
    moved: bool,
    on_photo: bool,
}

/// How a photo of a known size lies in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    zoom: f32,
    /// Of its center from the center of the window.
    x: f32,
    y: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { zoom: 1., x: 0., y: 0. }
    }
}

/// The size at which a whole photo fits. Small ones do not grow into a blur.
fn fit(photo: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let room = ((window.0 - 64.).max(1.), (window.1 - 112.).max(1.));
    let scale = (room.0 / photo.0).min(room.1 / photo.1).min(2.);
    (photo.0 * scale, photo.1 * scale)
}

impl View {
    /// Zooms so that the point under the pointer, measured from the center of the window, stays there.
    fn zoom_to(&mut self, zoom: f32, at: (f32, f32), size: (f32, f32), window: (f32, f32)) {
        let zoom = zoom.clamp(1., LARGEST);
        let by = zoom / self.zoom;
        self.x = at.0 - (at.0 - self.x) * by;
        self.y = at.1 - (at.1 - self.y) * by;
        self.zoom = zoom;
        self.pan((0., 0.), size, window);
    }

    /// Moves a photo that is larger than the window, up to its edges.
    fn pan(&mut self, by: (f32, f32), size: (f32, f32), window: (f32, f32)) {
        let room = |size: f32, window: f32| ((size * self.zoom - window) / 2.).max(0.);
        let (rx, ry) = (room(size.0, window.0), room(size.1, window.1));
        self.x = (self.x + by.0).clamp(-rx, rx);
        self.y = (self.y + by.1).clamp(-ry, ry);
    }
}

impl BootsApp {
    pub(super) fn open_photo(&mut self, image: Arc<Image>, window: &mut Window, cx: &mut Context<Self>) {
        let focus = cx.focus_handle();
        let previous_focus = window.focused(cx);
        window.focus(&focus, cx);
        self.photo = Some(Photo { image, view: View::default(), drag: None, focus, previous_focus });
        cx.notify();
    }

    /// Whether there was one to close.
    pub(super) fn close_photo(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(photo) = self.photo.take() else { return false };
        if let Some(previous) = photo.previous_focus {
            window.focus(&previous, cx);
        }
        cx.notify();
        true
    }

    pub(super) fn render_photo(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let photo = self.photo.as_ref()?;
        let viewport = super::content_size(window);
        let caption = (window.viewport_size().height - viewport.height).as_f32();
        let space = (viewport.width.as_f32(), viewport.height.as_f32());
        // It is already decoded for the chat, so its size is known at once.
        let natural = photo.image.clone().get_render_image(window, cx).map(|data| data.size(0));
        let size = natural.map_or((1., 1.), |s| fit((s.width.0.max(1) as f32, s.height.0.max(1) as f32), space));
        let view = photo.view;
        let (w, h) = (size.0 * view.zoom, size.1 * view.zoom);
        let (left, top) = ((space.0 - w) / 2. + view.x, (space.1 - h) / 2. + view.y);
        let from_center = move |p: gpui::Point<gpui::Pixels>| (p.x.as_f32() - space.0 / 2., p.y.as_f32() - caption - space.1 / 2.);
        let inside = move |p: gpui::Point<gpui::Pixels>| {
            (left..=left + w).contains(&p.x.as_f32()) && (top..=top + h).contains(&(p.y.as_f32() - caption))
        };
        let dragging = photo.drag.is_some();

        Some(
            div()
                .id("photo")
                .track_focus(&photo.focus)
                .absolute()
                .inset_0()
                .occlude()
                .overflow_hidden()
                .bg(rgba(0x000000e6))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(photo) = &mut this.photo {
                            photo.drag = Some(Drag { last: e.position, moved: false, on_photo: inside(e.position) });
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_move(cx.listener(move |this, e: &gpui::MouseMoveEvent, _, cx| {
                    cx.stop_propagation();
                    let Some(photo) = &mut this.photo else { return };
                    let Some(drag) = &mut photo.drag else { return };
                    if e.pressed_button != Some(MouseButton::Left) {
                        // The button was let go outside the window. A tap can also report a move like this.
                        if drag.moved {
                            photo.drag = None;
                            cx.notify();
                        }
                        return;
                    }
                    let by = e.position - drag.last;
                    let by = (by.x.as_f32(), by.y.as_f32());
                    // A hand shakes a little during a click.
                    if !drag.moved && by.0.hypot(by.1) < 4. {
                        return;
                    }
                    drag.moved = true;
                    drag.last = e.position;
                    photo.view.pan(by, size, space);
                    cx.notify();
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseUpEvent, window, cx| {
                        cx.stop_propagation();
                        let Some(photo) = &mut this.photo else { return };
                        match photo.drag.take() {
                            Some(Drag { moved: false, on_photo: true, .. }) => {
                                let zoom = if photo.view.zoom > 1. { 1. } else { CLOSER };
                                photo.view.zoom_to(zoom, from_center(e.position), size, space);
                            }
                            Some(Drag { moved: false, .. }) => {
                                this.close_photo(window, cx);
                            }
                            _ => {}
                        }
                        cx.notify();
                    }),
                )
                .on_scroll(cx.listener(move |this, e: &gpui::ScrollEvent, _, cx| {
                    cx.stop_propagation();
                    let Some(photo) = &mut this.photo else { return };
                    match e.delta {
                        // A trackpad moves the photo, like everywhere else on a Mac. A wheel can only zoom.
                        ScrollDelta::Pixels(by) if !e.modifiers.platform && !e.modifiers.control => {
                            photo.view.pan((by.x.as_f32(), by.y.as_f32()), size, space);
                        }
                        delta => {
                            let by = delta.pixel_delta(px(40.)).y.as_f32();
                            photo.view.zoom_to(photo.view.zoom * (by * 0.005).exp(), from_center(e.position), size, space);
                        }
                    }
                    cx.notify();
                }))
                .on_pinch(cx.listener(move |this, e: &gpui::PinchEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(photo) = &mut this.photo {
                        photo.view.zoom_to(photo.view.zoom * (1. + e.delta), from_center(e.position), size, space);
                        cx.notify();
                    }
                }))
                .when(natural.is_some(), |el| {
                    el.child(
                        div()
                            .absolute()
                            .left(px(left))
                            .top(px(top))
                            .w(px(w))
                            .h(px(h))
                            .cursor(match (dragging, view.zoom > 1.) {
                                (true, true) => CursorStyle::ClosedHand,
                                (false, true) => CursorStyle::OpenHand,
                                _ => CursorStyle::PointingHand,
                            })
                            .child(gpui::img(photo.image.clone()).size_full()),
                    )
                })
                .child(
                    div()
                        .absolute()
                        .top(px(14.))
                        .right(px(14.))
                        .rounded_full()
                        .bg(theme::surface_card())
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(circle_button(
                            "photo-close",
                            "Close",
                            Icon::X,
                            false,
                            cx.listener(|this, _, window, cx| {
                                this.close_photo(window, cx);
                            }),
                        )),
                )
                .with_animation("photo-in", crate::motion::fade(160), |el, t| el.opacity(t)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1000., 800.);

    #[test]
    fn a_photo_fits_and_small_ones_stay_sharp() {
        let (w, h) = fit((4000., 3000.), WINDOW);
        assert!(w <= 936. && h <= 688.01 && (w / h - 4. / 3.).abs() < 0.001);
        assert_eq!(fit((100., 50.), WINDOW), (200., 100.));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let size = (900., 675.);
        let mut view = View::default();
        let at = (200., -100.);
        view.zoom_to(3., at, size, WINDOW);
        // The same point of the photo, before and after.
        assert!(((at.0 - view.x) / view.zoom - at.0).abs() < 0.01);
        assert!(((at.1 - view.y) / view.zoom - at.1).abs() < 0.01);
        view.zoom_to(0.2, at, size, WINDOW);
        assert_eq!(view, View::default());
    }

    #[test]
    fn a_photo_moves_only_up_to_its_edges() {
        let mut view = View::default();
        view.pan((50., 50.), (900., 675.), WINDOW);
        assert_eq!(view, View::default());
        view.zoom_to(2., (0., 0.), (900., 675.), WINDOW);
        view.pan((9999., -9999.), (900., 675.), WINDOW);
        assert_eq!((view.x, view.y), (400., -275.));
    }
}
