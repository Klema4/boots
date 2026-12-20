use std::time::Duration;

use gpui::{
    Easing, Hsla, IntoElement, ParentElement, TimedTransformation, Transformation, div, point, prelude::*,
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

pub fn connector_icon(provider: &str) -> IconName {
    match provider {
        "gmail" => IconName::BrandGmail,
        "outlook" => IconName::Mail,
        "github" => IconName::BrandGithub,
        "google_calendar" => IconName::Calendar,
        "google_drive" => IconName::BrandGoogleDrive,
        "notion" => IconName::BrandNotion,
        "linear" => IconName::Bolt,
        "slack" => IconName::BrandSlack,
        "mcp" => IconName::Plug,
        _ => IconName::Plug,
    }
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