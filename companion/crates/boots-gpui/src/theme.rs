use gpui::{Hsla, Pixels, px, rgb};

// Background layers
pub fn app_bg() -> Hsla {
    rgb(0x050505).into()
}

pub fn sidebar_bg() -> Hsla {
    rgb(0x0a0a0a).into()
}

pub fn chat_bg() -> Hsla {
    rgb(0x121212).into()
}

pub fn panel_bg() -> Hsla {
    rgb(0x141414).into()
}

pub fn input_bg() -> Hsla {
    rgb(0x1a1a1a).into()
}

pub fn elevated() -> Hsla {
    rgb(0x1f1f1f).into()
}

pub fn hover_bg() -> Hsla {
    rgb(0x222222).into()
}

pub fn selected_bg() -> Hsla {
    rgb(0x2a2a2a).into()
}

// Text
pub fn text_primary() -> Hsla {
    rgb(0xf4f4f5).into()
}

pub fn text_secondary() -> Hsla {
    rgb(0xa1a1aa).into()
}

pub fn text_muted() -> Hsla {
    rgb(0x71717a).into()
}

// Brand / bubbles
pub fn accent_primary() -> Hsla {
    rgb(0x3b82f6).into()
}

pub fn user_bubble() -> Hsla {
    rgb(0xea580c).into()
}

pub fn user_bubble_text() -> Hsla {
    rgb(0xfff7ed).into()
}

pub fn assistant_bubble() -> Hsla {
    rgb(0x1e1e1e).into()
}

pub fn composer_bar_bg() -> Hsla {
    rgb(0x1a1a1a).into()
}

pub fn border_subtle() -> Hsla {
    rgb(0x27272a).into()
}

pub fn border_focus() -> Hsla {
    rgb(0x52525b).into()
}

// Legacy aliases (line_input)
#[allow(dead_code)]
pub fn bg() -> Hsla {
    app_bg()
}

#[allow(dead_code)]
pub fn surface() -> Hsla {
    panel_bg()
}

pub fn muted() -> Hsla {
    text_muted()
}

pub fn accent() -> Hsla {
    accent_primary()
}

pub fn on_surface() -> Hsla {
    text_primary()
}

// Spacing scale (px)
#[allow(dead_code)]
pub fn space_1() -> Pixels {
    px(4.)
}

#[allow(dead_code)]
pub fn space_2() -> Pixels {
    px(8.)
}

#[allow(dead_code)]
pub fn space_3() -> Pixels {
    px(12.)
}

#[allow(dead_code)]
pub fn space_4() -> Pixels {
    px(16.)
}

#[allow(dead_code)]
pub fn space_5() -> Pixels {
    px(20.)
}

#[allow(dead_code)]
pub fn space_6() -> Pixels {
    px(24.)
}

#[allow(dead_code)]
pub fn radius_sm() -> Pixels {
    px(6.)
}

pub fn radius_md() -> Pixels {
    px(8.)
}

pub fn radius_lg() -> Pixels {
    px(12.)
}

pub fn sidebar_width() -> Pixels {
    px(300.)
}

pub fn right_rail_width() -> Pixels {
    px(280.)
}

pub fn pairing_card_width() -> Pixels {
    px(420.)
}

/// Parse `#RRGGBB` bot accent from API; fallback indigo.
pub fn bot_accent(hex: Option<&str>) -> Hsla {
    let Some(raw) = hex else {
        return rgb(0x6366f1).into();
    };
    let h = raw.trim().trim_start_matches('#');
    if h.len() != 6 {
        return rgb(0x6366f1).into();
    }
    let parse = |s: &str| u8::from_str_radix(s, 16).ok();
    let r = parse(&h[0..2]).unwrap_or(99);
    let g = parse(&h[2..4]).unwrap_or(102);
    let b = parse(&h[4..6]).unwrap_or(241);
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).into()
}

pub fn truncate_preview(text: &str, max_chars: usize) -> String {
    let t = text.trim();
    if t.is_empty() {
        return String::new();
    }
    if t.chars().count() <= max_chars {
        return t.to_string();
    }
    format!("{}…", t.chars().take(max_chars).collect::<String>())
}

pub fn bot_initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}