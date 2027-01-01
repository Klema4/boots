//! Links inside messages.

use gpui::{
    AnyElement, ClickEvent, CursorStyle, HitboxBehavior, MouseButton, StyledText, canvas, div,
    prelude::*,
};
use std::ops::Range;

pub(super) struct Link {
    pub span: Range<usize>,
    url: String,
}

pub(super) fn contains(text: &str) -> bool {
    text.contains("://")
}

// Consume only balanced parentheses so a URL can contain e.g. a Wikipedia title.
pub(super) fn parse(input: &str) -> (String, Vec<Link>) {
    let mut display = String::new();
    let mut links = Vec::new();
    let mut rest = input;
    let mut scan = 0;
    while let Some(i) = rest[scan..].find("://") {
        let colon = scan + i;
        scan = colon + 3;
        let Some(start) = [5, 4]
            .into_iter()
            .filter_map(|len| colon.checked_sub(len))
            .find(|&at| {
                rest.get(at..colon).is_some_and(|s| {
                    s.eq_ignore_ascii_case("https") || s.eq_ignore_ascii_case("http")
                })
            })
        else {
            continue;
        };
        let prefix = &rest[..start];
        if prefix.ends_with(char::is_alphanumeric) {
            continue;
        }
        // A Markdown label can itself be a URL. Parse the destination first.
        if prefix.ends_with('[')
            && rest[scan..]
                .split_whitespace()
                .next()
                .is_some_and(|s| s.contains("]("))
        {
            continue;
        }
        let mut depth = 0;
        let mut end = scan;
        for c in rest[scan..].chars() {
            match c {
                '(' => depth += 1,
                ')' if depth > 0 => depth -= 1,
                ')' | '<' | '>' | '"' | '\'' | '`' | '“' | '”' | '»' | '}' | '\\' => break,
                c if c.is_whitespace() || c.is_control() => break,
                _ => {}
            }
            end += c.len_utf8();
        }
        let md = prefix
            .strip_suffix("](")
            .and_then(|s| s.rsplit_once('['))
            .filter(|(_, label)| {
                !label.is_empty() && !label.contains(['\n', ']']) && rest[end..].starts_with(')')
            });
        let raw = &rest[start..end];
        let target = if md.is_some() {
            raw
        } else {
            raw.trim_end_matches(['.', ',', ';', ':', '!', '?', '…', '*', ']'])
        };
        let Ok(url) = url::Url::parse(target) else {
            continue;
        };
        if !url.has_host() || !url.username().is_empty() || url.password().is_some() {
            continue;
        }
        let (before, label) = md.unwrap_or((prefix, target));
        display.push_str(before);
        let at = display.len();
        display.push_str(label);
        links.push(Link {
            span: at..display.len(),
            url: url.into(),
        });
        rest = &rest[start + target.len() + usize::from(md.is_some())..];
        scan = 0;
    }
    display.push_str(rest);
    (display, links)
}

pub(super) fn render(id: usize, text: StyledText, links: Vec<Link>) -> AnyElement {
    let layout = text.layout().clone();
    let cursor = layout.clone();
    let links = std::rc::Rc::new(links);
    let hover = links.clone();
    // GPUI InteractiveText also activates on right-click and dragging within a
    // link. Check both endpoints of a primary click against the actual glyphs.
    div()
        .id(("chat-links", id))
        .min_w_0()
        .max_w_full()
        .relative()
        .child(text)
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hit, window, _| {
                    if let Ok(i) = cursor.index_for_position(window.mouse_position())
                        && hover.iter().any(|link| link.span.contains(&i))
                    {
                        window.set_cursor_style(CursorStyle::PointingHand, &hit);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .on_click(move |event, _, cx| {
            let ClickEvent::Mouse(click) = event else {
                return;
            };
            if click.down.button != MouseButton::Left || click.down.click_count != 1 {
                return;
            }
            if let Ok(i) = layout.index_for_position(click.down.position)
                && layout.index_for_position(click.up.position) == Ok(i)
                && let Some(link) = links.iter().find(|link| link.span.contains(&i))
            {
                cx.open_url(&link.url);
            }
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_and_markdown_ranges_use_display_bytes() {
        let article = "https://pmc.ncbi.nlm.nih.gov/articles/PMC10584673/";
        let (text, links) = parse(&format!(
            "📚 [{article}]({article}) a [článek zde](https://example.org/a_(b)?x=1#ref)."
        ));
        assert_eq!(text, format!("📚 {article} a článek zde."));
        assert_eq!(links.len(), 2);
        assert_eq!(&text[links[0].span.clone()], article);
        assert_eq!(links[0].url, article);
        assert_eq!(&text[links[1].span.clone()], "článek zde");
        assert_eq!(links[1].url, "https://example.org/a_(b)?x=1#ref");
    }

    #[test]
    fn plain_web_links_exclude_surrounding_punctuation() {
        let (text, links) = parse("Viz (https://example.org/a_(b)), http://example.com/.");
        assert_eq!(links.len(), 2);
        assert_eq!(&text[links[0].span.clone()], "https://example.org/a_(b)");
        assert_eq!(links[1].url, "http://example.com/");
    }

    #[test]
    fn only_web_addresses_without_credentials_are_active() {
        let raw = "file:///tmp/test ftp://example.org https://user@example.com https://";
        let (text, links) = parse(raw);
        assert_eq!(text, raw);
        assert!(links.is_empty());
    }
}
