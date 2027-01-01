//! Finds words in text: for double clicks, shortcuts and deleting.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

// A hit on the right half of the last glyph lands at the next caret.
pub(crate) fn word_at(text: &str, at: usize) -> Range<usize> {
    let mut previous = 0..0;
    for (start, part) in text.split_word_bound_indices() {
        let end = start + part.len();
        if at < end {
            if start == at && !previous.is_empty() && !part.chars().any(char::is_alphanumeric)
                && text[previous.clone()].chars().any(char::is_alphanumeric)
            {
                return previous;
            }
            return start..end;
        }
        previous = start..end;
    }
    previous
}

/// Where moving or deleting back by a word stops.
pub(crate) fn previous_word_boundary(text: &str, offset: usize) -> usize {
    let mut end = offset.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if end == 0 {
        return 0;
    }
    if text[..end].ends_with('\n') {
        return end - 1;
    }
    let mut skipped_space = false;
    for (start, part) in text[..end].split_word_bound_indices().rev() {
        let is_newline = part.contains('\n');
        let is_ws = !is_newline && part.chars().all(char::is_whitespace);
        if is_newline {
            return if skipped_space {
                start + part.len()
            } else {
                start + part.len() - 1
            };
        }
        if is_ws {
            skipped_space = true;
            continue;
        }
        return start;
    }
    0
}

/// Where moving or deleting forward by a word stops.
pub(crate) fn next_word_boundary(text: &str, offset: usize) -> usize {
    let mut start = offset.min(text.len());
    while !text.is_char_boundary(start) {
        start += 1;
    }
    if start >= text.len() {
        return text.len();
    }
    if text[start..].starts_with('\n') {
        return start + 1;
    }
    let mut skipped_space = false;
    for (rel, part) in text[start..].split_word_bound_indices() {
        let seg_start = start + rel;
        let seg_end = seg_start + part.len();
        let is_newline = part.contains('\n');
        let is_ws = !is_newline && part.chars().all(char::is_whitespace);
        if is_newline {
            return if skipped_space { seg_start } else { seg_start + 1 };
        }
        if is_ws {
            skipped_space = true;
            continue;
        }
        return seg_end;
    }
    text.len()
}

/// The start of the next word, where Ctrl+Right stops on Windows.
pub(crate) fn next_word_start(text: &str, offset: usize) -> usize {
    let blank = |c: char| c.is_whitespace() && c != '\n';
    // Starting among spaces, the word after them is the next one.
    let end = if text[offset..].starts_with(blank) {
        offset
    } else {
        next_word_boundary(text, offset)
    };
    text.len() - text[end..].trim_start_matches(blank).len()
}

#[test]
fn double_click_selects_unicode_words_at_either_edge() {
    for at in [5, 6, 11] {
        assert_eq!(&"Ahoj světe!"[word_at("Ahoj světe!", at)], "světe");
    }
    assert_eq!(word_at("", 0), 0..0);
    assert_eq!(word_at("one two", 7), 4..7);
    assert_eq!(word_at("one two", 3), 0..3);
    assert_eq!(word_at("👩‍💻", 0), 0.."👩‍💻".len());
}

#[test]
fn word_delete_boundaries_handle_unicode_spaces_and_newlines() {
    assert_eq!(previous_word_boundary("", 0), 0);
    assert_eq!(previous_word_boundary("hello world", 11), 6);
    assert_eq!(previous_word_boundary("hello world   ", 14), 6);
    assert_eq!(previous_word_boundary("hello   ", 8), 0);
    assert_eq!(previous_word_boundary("   ", 3), 0);
    assert_eq!(previous_word_boundary("Ahoj světe", "Ahoj světe".len()), 5);
    assert_eq!(previous_word_boundary("Ahoj světe!", "Ahoj světe!".len()), "Ahoj světe".len());
    assert_eq!(previous_word_boundary("foo_bar baz", 11), 8);
    assert_eq!(previous_word_boundary("foo_bar", 7), 0);
    assert_eq!(previous_word_boundary("hello\nworld", 11), 6);
    assert_eq!(previous_word_boundary("hello\n", 6), 5);
    assert_eq!(previous_word_boundary("hello\n   ", 9), 6);
    assert_eq!(previous_word_boundary("hello\n\n", 7), 6);
    assert_eq!(previous_word_boundary("hi 👩‍💻", "hi 👩‍💻".len()), 3);

    assert_eq!(next_word_boundary("", 0), 0);
    assert_eq!(next_word_boundary("hello world", 0), 5);
    assert_eq!(next_word_boundary("   hello world", 0), 8);
    assert_eq!(next_word_boundary("hello world", 5), 11);
    assert_eq!(next_word_boundary("Ahoj světe", 5), "Ahoj světe".len());
    assert_eq!(next_word_boundary("hello\nworld", 5), 6);
    assert_eq!(next_word_boundary("hello   \nworld", 5), 8);
    assert_eq!(next_word_boundary("hello   ", 5), 8);
}

#[test]
fn ctrl_right_on_windows_stops_before_the_next_word() {
    let text = "Ahoj krásný  světe\nkonec";
    let starts: Vec<_> = ["krásný", "světe", "\n", "konec"].map(|word| text.find(word).unwrap()).into();
    let mut at = 0;
    for start in starts {
        at = next_word_start(text, at);
        assert_eq!(at, start);
    }
    assert_eq!(next_word_start(text, at), text.len());
    assert_eq!(next_word_start("one two", 3), 4);
    assert_eq!(next_word_start("", 0), 0);
}
