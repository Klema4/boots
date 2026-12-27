//! GPUI transitions. Saved sizes and navigation state are independent of presentation.
use crate::app::Overlay;
use gpui::{
    Animation, AnimationExt, App, Div, Element, Hsla, IntoElement, SpringAnimation, SpringConfig,
    Stateful, Window, ease_out_quint, prelude::*, rgb,
};
use gpui::{
    AnyElement, Bounds, GlobalElementId, InspectorElementId, Pixels, Point, div, point, px,
};
use std::time::{Duration, Instant};

pub fn fade(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint())
}

fn instant(window: &Window, cx: &App) -> bool {
    cx.reduce_motion() || !window.is_window_active() || window.last_input_was_keyboard()
}

const RESPONSE: SpringConfig = SpringConfig::new(420., 32., 1.);

struct Slide {
    spring: gpui::SpringState,
    open: bool,
    last: Option<Instant>,
}

impl Slide {
    fn new(open: bool) -> Self {
        Self {
            spring: gpui::SpringState {
                position: u8::from(open) as f32,
                velocity: 0.,
            },
            open,
            last: None,
        }
    }

    fn sample(&mut self, open: bool, now: Instant, immediate: bool) -> f32 {
        let target = u8::from(open) as f32;
        if self.open == open
            && let Some(last) = self.last
        {
            self.spring =
                RESPONSE.step(self.spring, target, now.duration_since(last).as_secs_f32());
        }
        // A drawer stops flush with the edge. Preserve velocity on reversal,
        // but never let spring overshoot steal a pixel from the chat.
        if immediate
            || (open && self.spring.position >= 1.)
            || (!open && self.spring.position <= 0.)
            || RESPONSE.is_settled(self.spring, target, 0.001)
        {
            *self = Self::new(open);
        } else {
            self.open = open;
            self.last = Some(now);
        }
        self.spring.position.clamp(0., 1.)
    }
}

pub fn slide(id: &'static str, open: bool, window: &mut Window, cx: &mut App) -> f32 {
    let state = window.use_keyed_state(id, cx, |_, _| Slide::new(open));
    state.update(cx, |slide, cx| {
        // The sidebar shortcut changes the whole layout. Keep the transition
        // for this explicit command, including when keyboard focus is in chat.
        let immediate = cx.reduce_motion() || !window.is_window_active();
        let position = slide.sample(open, cx.background_executor().now(), immediate);
        if slide.last.is_some() {
            window.request_animation_frame();
        }
        position
    })
}

/// Clip the full-width panel as it slides out, so labels don't rewrap.
pub fn drawer(panel: impl IntoElement, space: f32, left: bool, open: bool) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .w(px(space - 1.))
        .h_full()
        .flex()
        .when(left, |el| el.justify_end())
        .overflow_hidden()
        .child(panel)
        .when(!open, |el| el.child(div().absolute().inset_0().occlude()))
}

// Keep the shell, focus and scroll handles in place. Only the arriving page
// moves. A new selection replaces the last transition, with no pending callbacks.
#[derive(Clone, Copy, Default)]
pub struct Page {
    offset: f32,
}

impl Page {
    pub fn switch(id: &'static str, index: usize, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state(id, cx, |_, _| (index, None::<(Instant, f32)>));
        state.update(cx, |(previous, transition), cx| {
            let now = cx.background_executor().now();
            if *previous != index {
                *transition = Some((now, if index > *previous { 1. } else { -1. }));
                *previous = index;
            }
            let Some((start, direction)) = *transition else {
                return Self::default();
            };
            let t = now.duration_since(start).as_secs_f32() / 0.16;
            if instant(window, cx) || t >= 1. {
                *transition = None;
                return Self::default();
            }
            window.request_animation_frame();
            Self {
                offset: direction * (1. - ease_out_quint()(t)),
            }
        })
    }

    pub fn content(self, el: impl IntoElement + Styled) -> AnyElement {
        if self.offset == 0. {
            return el.into_any_element();
        }
        Panel {
            child: el.opacity(1. - 0.4 * self.offset.abs()).into_any_element(),
            offset: point(px(self.offset * 8.), px(0.)),
        }
        .into_any_element()
    }
}

/// Animate the surface inside its anchor so snapping and scroll extents stay fixed.
pub fn reveal(
    id: impl Into<gpui::ElementId>,
    surface: impl IntoElement + Styled + 'static,
) -> impl IntoElement {
    surface.with_animation(id, fade(160), |el, t| el.opacity(t).top(px(-4. * (1. - t))))
}

#[derive(Clone, PartialEq, Default)]
pub enum Layer {
    #[default]
    Hidden,
    Modal(Overlay),
    Profile,
    Plus,
    Prompts,
    Models,
    Bot(String, Point<Pixels>),
    Group(String, Point<Pixels>),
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
        let frame = self.sample(target, cx.background_executor().now(), instant(window, cx));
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
                ) | (Layer::Modal(Overlay::Bot(_)), Layer::Modal(Overlay::Bot(_)))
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
            offset: point(px(0.), px(6. * (1. - self.opacity()))),
        }
    }
}

/// Only a locally submitted turn starts this timeline. The stream and scroll
/// position always use the complete message, even while its newest text fades in.
pub struct Turn {
    sent: Instant,
    reply: Option<Instant>,
    finished: Option<Instant>,
    seen: usize,
    recent: Vec<(std::ops::Range<usize>, Instant)>,
}

pub struct TurnFrame {
    pub sent: f32,
    pub reply: f32,
    pub actions: f32,
    pub highlights: Vec<(std::ops::Range<usize>, f32)>,
}

impl Turn {
    pub fn new(sent: Instant) -> Self {
        Self {
            sent,
            reply: None,
            finished: None,
            seen: 0,
            recent: Vec::new(),
        }
    }

    pub fn render(
        active: &mut Option<Self>,
        text: &str,
        streaming: bool,
        animate: bool,
        window: &Window,
        cx: &App,
    ) -> Option<TurnFrame> {
        if !animate {
            *active = None;
            return None;
        }
        let turn = active.as_mut()?;
        let now = cx.background_executor().now();
        if !streaming {
            turn.finished.get_or_insert(now);
        }
        let frame = turn.sample(text, now);
        if frame.sent < 1. || frame.reply < 1. || frame.actions < 1. || !frame.highlights.is_empty()
        {
            window.request_animation_frame();
        } else if !streaming {
            *active = None;
        }
        Some(frame)
    }

    fn sample(&mut self, text: &str, now: Instant) -> TurnFrame {
        let progress = |start, ms: f32| {
            let t = (now.saturating_duration_since(start).as_secs_f32() * 1000. / ms).min(1.);
            1. - (1. - t).powi(3)
        };
        let sent = progress(self.sent, 300.);
        // Group all deltas received between two paints. Never dim earlier words
        // again, even if the server flushes many tokens in one batch.
        if text.len() > self.seen {
            if self.reply.is_some() {
                self.recent.push((self.seen..text.len(), now));
            } else if !text.trim().is_empty() {
                self.reply = Some(now);
            }
            self.seen = text.len();
        }
        let reply = match self.reply {
            Some(start) => progress(start, 230.),
            None => progress(self.sent + Duration::from_millis(75), 260.),
        };
        self.recent
            .retain(|(_, at)| now.duration_since(*at) < Duration::from_millis(180));
        let highlights = self
            .recent
            .iter()
            .map(|(range, at)| (range.clone(), progress(*at, 180.)))
            .collect();
        TurnFrame {
            sent,
            reply,
            actions: self.finished.map_or(1., |start| progress(start, 180.)),
            highlights,
        }
    }
}

pub fn arrive(row: impl IntoElement + Styled, progress: f32, distance: f32) -> AnyElement {
    if progress >= 1. {
        return row.into_any_element();
    }
    Panel {
        child: row.opacity(progress).into_any_element(),
        offset: point(px(0.), px(distance * (1. - progress))),
    }
    .into_any_element()
}

// Offset during prepaint so layout stays fixed and hitboxes follow the panel.
struct Panel {
    child: AnyElement,
    offset: Point<Pixels>,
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
        window.with_element_offset(self.offset, |window| {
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
    SpringAnimation::new(RESPONSE).to(if active { 1. } else { 0. })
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
    use crate::app::{BotTab, SettingsTab};

    #[test]
    fn drawer_reverses_in_place_and_stops_at_each_edge() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut slide = Slide::new(true);
        assert_eq!(slide.sample(true, start, false), 1.);
        assert!(slide.last.is_none());
        assert_eq!(slide.sample(false, at(10), false), 1.);
        let mid = slide.sample(false, at(70), false);
        assert!(mid > 0. && mid < 1.);
        let speed = slide.spring.velocity;
        assert!(speed < 0.);
        assert_eq!(slide.sample(true, at(80), false), mid);
        assert_eq!(slide.spring.velocity, speed);
        for ms in (90..=500).step_by(10) {
            assert!((0. ..=1.).contains(&slide.sample(true, at(ms), false)));
        }
        assert!(slide.last.is_none());
        assert_eq!(slide.sample(false, at(600), false), 1.);
        assert_eq!(slide.sample(false, at(640), true), 0.);
        assert!(slide.last.is_none());
        assert_eq!(slide.sample(true, at(650), true), 1.);
    }

    #[test]
    fn sent_message_leads_the_status_and_first_reply_has_its_own_entrance() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut turn = Turn::new(start);
        let early = turn.sample("", at(50));
        assert!(early.sent > 0. && early.sent < 1.);
        assert_eq!(early.reply, 0.);
        assert_eq!(turn.sample(" ", at(350)).reply, 1.);
        let first = turn.sample(" Hello", at(400));
        assert_eq!(first.sent, 1.);
        assert_eq!(first.reply, 0.);
        assert!(turn.sample(" Hello", at(480)).reply > 0.);
        assert_eq!(turn.sample(" Hello", at(650)).reply, 1.);
    }

    #[test]
    fn only_fresh_bytes_fade_and_repaints_do_not_restart_them() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut turn = Turn::new(start);
        turn.sample("Pří", start);
        let text = "Příliš\r\n🌱";
        let frame = turn.sample(text, at(250));
        assert_eq!(frame.highlights.len(), 1);
        assert_eq!(&text[frame.highlights[0].0.clone()], "liš\r\n🌱");
        let frame = turn.sample("Příliš\r\n🌱!", at(290));
        assert_eq!(frame.reply, 1.);
        assert_eq!(frame.highlights.len(), 2);
        assert!(frame.highlights[0].1 > frame.highlights[1].1);
        assert_eq!(turn.sample("Příliš\r\n🌱!", at(430)).highlights.len(), 1);
        assert!(turn.sample("Příliš\r\n🌱!", at(480)).highlights.is_empty());
    }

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
        let bot = |tab| Layer::Modal(Overlay::Bot(tab));
        state.sample(bot(BotTab::Settings), start, true);
        assert_eq!(
            state.sample(bot(BotTab::Sharing), start, false).opacity(),
            1.
        );
        assert_eq!(state.sample(Layer::Hidden, start, true).opacity(), 0.);
        assert!(state.mounted == Layer::Hidden && state.last.is_none());
    }
}
