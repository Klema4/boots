//! Icons and how they are drawn.

use std::time::Duration;

use gpui::{
    AnimationExt, Easing, Hsla, IntoElement, ParentElement, TimedTransformation, Transformation, div, point, prelude::*,
    px, svg,
};
pub use tabler_gpui::IconName;
use tabler_gpui::Icon;

/// Tabler outline icon tinted via GPUI `text_color` / `color`.
pub fn icon(name: IconName, size_px: f32, color: Hsla) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .child(Icon::new(name).size_px(size_px).color(color))
}

/// Use a quarter turn for sections and a half turn for dropdowns.
pub fn chevron(base: IconName, expanded: bool, size: f32, color: Hsla) -> impl IntoElement {
    let angle = match base {
        IconName::ChevronDown => std::f32::consts::PI,
        _ => std::f32::consts::FRAC_PI_2,
    };
    svg()
        .path(base.asset_path())
        .size(px(size))
        .flex_shrink_0()
        .text_color(color)
        .with_spring("chevron", crate::motion::response(expanded), move |icon, t| {
            icon.with_transformation(Transformation::rotate(gpui::radians(angle * t)))
        })
}

/// Animated sleep badge for idle bot status card.
pub fn floating_sleep_badge(size_px: f32, color: Hsla) -> impl IntoElement {
    let anim = TimedTransformation::new(Duration::from_millis(2600))
        .from(Transformation::translate(point(px(0.), px(2.))).with_alpha(0.15))
        .to(Transformation::translate(point(px(3.), px(-4.))).with_alpha(0.9))
        .with_easing(Easing::EaseInOut)
        .with_max_fps(30.);

    svg()
        .path(IconName::Zzz.asset_path())
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .text_color(color)
        .with_timed_transformation(anim)
}