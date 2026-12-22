//! GPUI presentation transitions. Layout never depends on the animation clock.
use crate::app::Overlay;
use gpui::{
    Animation, App, Div, Element, Hsla, IntoElement, SpringAnimation, SpringConfig,
    Stateful, Window, ease_out_quint, prelude::*, rgb,
};
use gpui::{
    AnyElement, Bounds, GlobalElementId, InspectorElementId, Pixels, Point, div, point, px,
};
use std::time::{Duration, Instant};

pub fn fade(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint())
}

#[derive(Clone, PartialEq, Default)]
pub enum Layer {
    #[default]
    Hidden,
    Modal(Overlay),
    Profile,
    Plus,
    Prompts,
    Bot(String, Point<Pixels>),
}

#[derive(Default)]
pub struct Presence {
    mounted: Layer,
    progress: f32,
    last: Option<Instant>,
    opening: bool,
}

#[derive(Clone, Copy)]
pub struct Frame {
    progress: f32,
    closing: bool,
}

impl Presence {
    // Logical dismissal takes effect immediately. Keep just the presentation
    // until the last frame, without a timer that could close a newer surface.
    pub fn render(&mut self, target: Layer, window: &Window, cx: &App) -> (Layer, Frame) {
        let instant =
            cx.reduce_motion() || !window.is_window_active() || window.last_input_was_keyboard();
        let frame = self.sample(target, Instant::now(), instant);
        if self.last.is_some() {
            window.request_animation_frame();
        }
        (self.mounted.clone(), frame)
    }

    fn sample(&mut self, target: Layer, now: Instant, instant: bool) -> Frame {
        let opening = target != Layer::Hidden;
        let same = self.mounted == target
            || matches!(
                (&self.mounted, &target),
                (
                    Layer::Modal(Overlay::Settings(_)),
                    Layer::Modal(Overlay::Settings(_))
                )
            );
        if opening {
            if !same {
                self.progress = 0.;
                self.last = None;
            }
            self.mounted = target;
        }

        let ms = match (&self.mounted, opening) {
            (Layer::Modal(_), true) => 200.,
            (Layer::Modal(_), false) => 150.,
            (_, true) => 150.,
            (_, false) => 125.,
        };
        let goal = if opening { 1. } else { 0. };
        if instant {
            self.progress = goal;
        } else if opening == self.opening
            && let Some(last) = self.last
        {
            let step = now.duration_since(last).as_secs_f32() * 1000. / ms;
            self.progress = (self.progress + if opening { step } else { -step }).clamp(0., 1.);
        }
        self.opening = opening;
        self.last = (self.progress != goal).then_some(now);
        if !opening && self.progress == 0. {
            self.mounted = Layer::Hidden;
        }
        Frame {
            progress: self.progress,
            closing: !opening,
        }
    }
}

impl Frame {
    fn opacity(self) -> f32 {
        // The same timeline runs backwards on dismissal, including mid-entry.
        gpui::ease_in_out(self.progress)
    }

    pub fn surface(self, el: Stateful<Div>) -> Stateful<Div> {
        el.opacity(self.opacity()).when(self.closing, |el| {
            el.child(div().absolute().inset_0().occlude())
        })
    }

    pub fn panel(self, el: impl IntoElement) -> impl IntoElement {
        Panel {
            child: el.into_any_element(),
            offset: px(6. * (1. - self.opacity())),
        }
    }
}

// Offset during prepaint so layout stays fixed and hitboxes follow the panel.
struct Panel {
    child: AnyElement,
    offset: Pixels,
}

impl Element for Panel {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<gpui::ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_element_offset(point(px(0.), self.offset), |window| {
            self.child.prepaint(window, cx);
        });
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

// Match the switch thumb. GPUI preserves velocity on reversal and resolves
// directly to the target when the OS requests reduced motion.
pub fn response(active: bool) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(420., 32., 1.)).to(if active { 1. } else { 0. })
}

// Mouse feedback on high-frequency controls should never lag behind the pointer.
pub trait Feedback: Sized {
    fn feedback(self, base: Hsla, hover: Hsla, enabled: bool) -> Self;
}

impl Feedback for Stateful<Div> {
    fn feedback(self, base: Hsla, hover: Hsla, enabled: bool) -> Self {
        self.bg(base).when(enabled, |button| {
            let pressed = hover.blend(Hsla::from(rgb(0)).opacity(0.18));
            button
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::SettingsTab;

    #[test]
    fn closing_keeps_the_panel_until_the_last_frame() {
        let start = Instant::now();
        let mut state = Presence::default();
        let modal = Layer::Modal(Overlay::Connectors);
        let at = |ms| start + Duration::from_millis(ms);
        state.sample(modal.clone(), start, false);
        assert_eq!(state.sample(modal.clone(), at(210), false).opacity(), 1.);
        assert!(state.last.is_none());
        let close = state.sample(Layer::Hidden, at(600), false);
        assert!(close.closing && close.opacity() == 1.);
        let mid = state.sample(Layer::Hidden, at(675), false);
        assert!(state.mounted == modal);
        assert!(mid.opacity() > 0. && mid.opacity() < 1.);
        state.sample(Layer::Hidden, at(750), false);
        assert!(state.mounted == Layer::Hidden && state.last.is_none());
    }

    #[test]
    fn rapid_reversal_never_restarts_or_unmounts_the_new_menu() {
        let mut state = Presence::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        state.sample(Layer::Plus, start, false);
        let entering = state.sample(Layer::Plus, at(80), false);
        let closing = state.sample(Layer::Hidden, at(85), false);
        assert_eq!(entering.opacity(), closing.opacity());
        let leaving = state.sample(Layer::Hidden, at(120), false);
        assert!(leaving.opacity() < closing.opacity());
        let reopened = state.sample(Layer::Plus, at(121), false);
        assert_eq!(leaving.opacity(), reopened.opacity());
        assert_eq!(state.sample(Layer::Plus, at(350), false).opacity(), 1.);
        assert!(state.mounted == Layer::Plus && state.last.is_none());
    }

    #[test]
    fn changing_tabs_preserves_the_shell_and_reduced_motion_settles_immediately() {
        let mut state = Presence::default();
        let start = Instant::now();
        let settings = |tab| Layer::Modal(Overlay::Settings(tab));
        let general = state.sample(settings(SettingsTab::General), start, true);
        let account = state.sample(settings(SettingsTab::Account), start, false);
        assert_eq!(general.opacity(), 1.);
        assert_eq!(account.opacity(), 1.);
        assert_eq!(state.sample(Layer::Hidden, start, true).opacity(), 0.);
        assert!(state.mounted == Layer::Hidden && state.last.is_none());
    }
}
