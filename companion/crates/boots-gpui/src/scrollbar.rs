use gpui::{ScrollHandle, div, point, prelude::*, px};

pub(crate) struct Bar {
    handle: ScrollHandle,
    inset: f32,
}

impl Bar {
    pub fn new(handle: &ScrollHandle, inset: f32) -> Self {
        Self {
            handle: handle.clone(),
            inset,
        }
    }

    fn thumb(&self) -> Option<(f32, f32, f32)> {
        thumb_geometry(
            self.handle.bounds().size.height.as_f32() - self.inset,
            self.handle.max_offset().y.as_f32(),
            -self.handle.offset().y.as_f32(),
        )
    }

    fn top(&self) -> f32 {
        self.handle.bounds().top().as_f32() + self.inset
    }

    pub fn grab(&self, y: f32) -> Option<f32> {
        let (top, height, _) = self.thumb()?;
        let grab = y - self.top() - top;
        if (0.0..=height).contains(&grab) {
            Some(grab)
        } else {
            self.drag(y, height / 2.);
            Some(height / 2.)
        }
    }

    pub fn drag(&self, y: f32, grab: f32) {
        if let Some((_, _, travel)) = self.thumb() {
            let ratio = ((y - self.top() - grab) / travel).clamp(0., 1.);
            self.handle
                .set_offset(point(px(0.), -self.handle.max_offset().y * ratio));
        }
    }

    pub fn track(self, id: &'static str) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .absolute()
            .right(px(2.))
            .top(px(self.inset))
            .bottom_0()
            .w(px(16.))
            .when(self.thumb().is_some(), |el| el.cursor_pointer())
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        if let Some((top, height, _)) = self.thumb() {
                            let rect = gpui::Bounds::new(
                                point(bounds.left() + px(5.), bounds.top() + px(top)),
                                gpui::size(px(6.), px(height)),
                            );
                            window.paint_quad(
                                gpui::fill(rect, crate::theme::text_muted()).corner_radii(px(3.)),
                            );
                        }
                    },
                )
                .size_full(),
            )
    }
}

pub(crate) fn wheel(handle: &ScrollHandle, delta: &gpui::ScrollDelta) -> bool {
    let next = wheel_offset(handle.offset().y, handle.max_offset().y, delta);
    if next == handle.offset().y {
        return false;
    }
    handle.set_offset(point(px(0.), next));
    true
}

fn wheel_offset(
    offset: gpui::Pixels,
    max: gpui::Pixels,
    delta: &gpui::ScrollDelta,
) -> gpui::Pixels {
    (offset + delta.pixel_delta(px(28.)).y).clamp(-max, px(0.))
}

#[test]
fn wheel_moves_once_and_clamps_at_both_ends() {
    use gpui::{ScrollDelta, point};
    let wheel = ScrollDelta::Lines(point(0., -3.));
    let trackpad = ScrollDelta::Pixels(point(px(8.), px(12.5)));
    assert_eq!(wheel_offset(px(0.), px(500.), &wheel), px(-84.));
    assert_eq!(wheel_offset(px(-480.), px(500.), &wheel), px(-500.));
    assert_eq!(wheel_offset(px(-40.), px(500.), &trackpad), px(-27.5));
    assert_eq!(wheel_offset(px(-8.), px(500.), &trackpad), px(0.));
    assert_eq!(wheel_offset(px(0.), px(0.), &wheel), px(0.));
}

fn thumb_geometry(viewport: f32, max: f32, offset: f32) -> Option<(f32, f32, f32)> {
    if max <= 0. || viewport <= 28. {
        return None;
    }
    let height = (viewport * viewport / (viewport + max)).max(28.);
    let travel = viewport - height;
    Some(((offset / max).clamp(0., 1.) * travel, height, travel))
}

#[test]
fn thumb_tracks_the_entire_range() {
    assert_eq!(thumb_geometry(500., 0., 0.), None);
    assert_eq!(thumb_geometry(500., 1500., 750.), Some((187.5, 125., 375.)));
    assert_eq!(
        thumb_geometry(500., 30000., 30000.),
        Some((472., 28., 472.))
    );
}
