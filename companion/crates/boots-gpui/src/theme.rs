//! Colors, sizes and small text helpers.

use gpui::{Hsla, Pixels, hsla, px, rgb, rgba};

/// Comes with each system, so code lines up everywhere.
pub const MONO_FONT: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(target_os = "windows") {
    "Consolas"
} else {
    "DejaVu Sans Mono"
};

// Dimensions in logical pixels, shared by the chat, composer and both panels.
pub const GUTTER: f32 = 16.;
pub const TOOLBAR_HEIGHT: f32 = 60.;
pub const TOOL_BUTTON: f32 = 36.;
pub const TOOL_ICON: f32 = 19.;
pub const COMPOSER_HEIGHT: f32 = 44.;
pub const COMPOSER_BOTTOM: f32 = 14.;
pub const ROW_HEIGHT: f32 = 54.;
pub const CHAT_TEXT: f32 = 15.;
pub const CHAT_LINE: f32 = 22.;
pub const LABEL: f32 = 14.;
pub const CAPTION: f32 = 13.;

pub fn app_bg() -> Hsla {
    rgb(0x121212).into()
}

pub fn sidebar_bg() -> Hsla {
    rgb(0x0e0e0e).into()
}

pub fn chat_bg() -> Hsla {
    rgb(0x121212).into()
}

pub fn rail_bg() -> Hsla {
    rgb(0x121212).into()
}

pub fn surface_card() -> Hsla {
    rgb(0x202020).into()
}

pub fn surface_card_hover() -> Hsla {
    rgb(0x292929).into()
}

pub fn surface_recessed() -> Hsla {
    rgb(0x191919).into()
}

pub fn input_bg() -> Hsla {
    rgb(0x202020).into()
}

pub fn elevated() -> Hsla {
    rgb(0x303030).into()
}

pub fn hover_bg() -> Hsla {
    rgb(0x1a1a1a).into()
}

pub fn hover_strong() -> Hsla {
    rgb(0x343434).into()
}

// A nested control and its parent row can both be hovered at once.
// Keep the control above even the brightest row background.
pub fn nested_control(open: bool) -> Hsla {
    rgb(if open { 0x4b4b4b } else { 0x414141 }).into()
}

pub fn nested_control_hover() -> Hsla {
    rgb(0x585858).into()
}

pub fn selected_bg() -> Hsla {
    rgb(0x202020).into()
}

pub fn control_icon() -> Hsla {
    rgb(0xe4e4e4).into()
}

pub fn divider() -> Hsla {
    rgb(0x202020).into()
}

pub fn border_subtle() -> Hsla {
    rgb(0x393939).into()
}

pub fn border_card() -> Hsla {
    rgb(0x2d2d2d).into()
}

/// Around a control with keyboard focus. Bright enough on every background.
pub fn focus_ring() -> Hsla {
    rgb(0xb8b8b8).into()
}

pub fn border_focus() -> Hsla {
    rgb(0x595959).into()
}

// Text — stronger readability hierarchy
pub fn text_primary() -> Hsla {
    rgb(0xf5f5f5).into()
}

pub fn text_secondary() -> Hsla {
    rgb(0xafafaf).into()
}

pub fn text_muted() -> Hsla {
    rgb(0x969696).into()
}

pub fn text_faint() -> Hsla {
    rgb(0x808080).into()
}

// Chat bubbles & composer
pub fn assistant_bubble() -> Hsla {
    rgb(0x202020).into()
}

pub fn composer_bar_bg() -> Hsla {
    rgb(0x202020).into()
}

pub fn composer_border() -> Hsla {
    rgb(0x404040).into()
}

pub fn code_chip_bg() -> Hsla {
    rgb(0x292929).into()
}

pub fn code_chip_text() -> Hsla {
    rgb(0xc0c0c0).into()
}

pub fn code_block_bg() -> Hsla {
    rgb(0x171717).into()
}

// Brand & status accents
pub fn accent_primary() -> Hsla {
    rgb(0xff9310).into()
}

pub fn user_bubble_text() -> Hsla {
    rgb(0xfafafa).into()
}

pub fn pr_merged_purple() -> Hsla {
    rgb(0xa78bfa).into()
}

pub fn pr_open_green() -> Hsla {
    rgb(0x34d399).into()
}

pub fn unread_blue() -> Hsla {
    rgb(0x6eafff).into()
}

pub fn switch_off_bg() -> Hsla {
    rgb(0x343434).into()
}

pub fn thumb_white() -> Hsla {
    rgb(0xf5f5f5).into()
}

// Palette for bots without a custom accent color (matching swatch hexes)
const BOT_PALETTE_HEX: [&str; 6] = [
    "#ff9310", // Orange
    "#2086ff", // Blue
    "#10c96f", // Green
    "#ec3589", // Pink
    "#11bca6", // Teal
    "#9353f8", // Violet
];

/// Legacy aliases for `line_input`
pub fn muted() -> Hsla {
    text_muted()
}

pub fn accent() -> Hsla {
    accent_primary()
}

pub fn on_surface() -> Hsla {
    text_primary()
}

// ---------------------------------------------------------------------------
// Radii
// ---------------------------------------------------------------------------

pub fn radius_md() -> Pixels {
    px(10.)
}

pub fn radius_lg() -> Pixels {
    px(12.)
}

pub fn radius_card() -> Pixels {
    px(14.)
}

pub fn radius_bubble() -> Pixels {
    px(20.)
}

pub fn radius_user_bubble() -> Pixels {
    px(20.)
}

pub fn pairing_card_width() -> Pixels {
    px(440.)
}

// ---------------------------------------------------------------------------
// Surfaces & helpers
// ---------------------------------------------------------------------------

pub fn danger_bg() -> Hsla {
    rgb(0x3f2222).into()
}

pub fn danger_text() -> Hsla {
    rgb(0xf87171).into()
}

pub fn modal_backdrop() -> Hsla {
    rgba(0x000000a8).into()
}

pub fn modal_bg() -> Hsla {
    rgb(0x121212).into()
}

pub fn cover_color(accent: Hsla, brightness: f32) -> Hsla {
    hsla(
        accent.h,
        accent.s,
        accent.l.clamp(0.42, 0.64) * brightness,
        1.,
    )
}

pub fn popover_bg() -> Hsla {
    rgb(0x202020).into()
}

pub fn parse_hex_color(raw: &str) -> Option<Hsla> {
    let h = raw.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).into())
}

pub fn relative_time(unix_ts: i64) -> String {
    let now = chrono::Utc::now().timestamp();
    let diff = (now - unix_ts).max(0);
    if diff < 60 {
        "just now".into()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86400)
    }
}

pub fn accent_from_mode(bot_accent: Hsla, mode: crate::prefs::AccentMode) -> Hsla {
    mode.override_hex()
        .map(|hex| rgb(hex).into())
        .unwrap_or(bot_accent)
}

pub fn bot_accent_hex_for_index(index: usize, hex: Option<&str>) -> String {
    if let Some(raw) = hex {
        let h = raw.trim().trim_start_matches('#');
        if h.len() == 6 && !h.eq_ignore_ascii_case("6366f1") {
            return format!("#{}", h.to_ascii_lowercase());
        }
    }
    BOT_PALETTE_HEX[index % BOT_PALETTE_HEX.len()].to_string()
}

pub fn bot_accent_for_index(index: usize, hex: Option<&str>) -> Hsla {
    let resolved = bot_accent_hex_for_index(index, hex);
    parse_hex_color(&resolved).unwrap_or_else(accent_primary)
}

pub fn accent_surface(accent: Hsla) -> Hsla {
    if accent.s < 0.08 {
        return rgb(0x535353).into();
    }
    let l = (accent.l * 0.74).clamp(0.30, 0.45);
    let s = (accent.s * 0.92).clamp(0.45, 0.92);
    hsla(accent.h, s, l, 1.0)
}

pub fn accent_button(accent: Hsla) -> Hsla {
    if accent.s < 0.08 {
        return rgb(0x646464).into();
    }
    let l = (accent.l * 0.82).clamp(0.34, 0.50);
    let s = accent.s.clamp(0.55, 0.98);
    hsla(accent.h, s, l, 1.0)
}

pub fn accent_selection(accent: Hsla) -> Hsla {
    hsla(accent.h, accent.s.min(0.9), 0.52, 0.28)
}

pub fn truncate_preview(text: &str, max_chars: usize) -> String {
    let single_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.is_empty() {
        return String::new();
    }
    if single_line.chars().count() <= max_chars {
        return single_line;
    }
    format!(
        "{}…",
        single_line.chars().take(max_chars).collect::<String>()
    )
}
