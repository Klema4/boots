//! Splits a long reply into more messages.

/// Find boundaries as text arrives. The result is independent of token sizes.
/// Break before the next word, so a trailing newline never creates an empty message.
#[derive(Default)]
pub(super) struct Bubbles {
    len: usize,
    // Only the first three non-indentation characters are needed for a fence.
    line: String,
    fence: bool,
    newlines: usize,
    sentence: bool,
    space: bool,
    inline: bool,
    bold: bool,
    star: bool,
}

impl Bubbles {
    pub fn breaks(&mut self, delta: &str) -> Vec<usize> {
        let mut offsets = vec![];
        for (i, c) in delta.char_indices() {
            if !c.is_whitespace()
                && self.space
                && !self.fence
                && !self.inline
                && !self.bold
                && (self.len >= 320 && self.newlines >= 2
                    || self.len >= 440 && self.newlines >= 1
                    || self.len >= 540 && self.sentence
                    || self.len >= 800)
            {
                offsets.push(i);
                self.len = 0;
            }
            if self.len > 0 || !c.is_whitespace() {
                self.len += 1;
            }
            self.space = c.is_whitespace();
            if !self.space {
                self.sentence = matches!(c, '.' | '?' | '!' | '…' | '。' | '！' | '？');
                self.newlines = 0;
            }
            if c == '\n' {
                if self.line == "```" {
                    self.fence = !self.fence;
                }
                self.line.clear();
                self.newlines += 1;
                self.inline = false;
                self.bold = false;
            } else {
                if self.line.len() < 3 && (!self.line.is_empty() || !self.space) {
                    self.line.push(c);
                }
                if c == '`' {
                    self.inline = !self.inline;
                }
                if c == '*' && self.star && !self.inline {
                    self.bold = !self.bold;
                }
            }
            self.star = c == '*' && !self.star;
        }
        offsets
    }
}

#[test]
fn respects_code_and_unicode_across_deltas() {
    let code = format!("```rs\n{}\n```", "fn příklad() {}\n".repeat(90));
    let text = format!("{}\n\n{code}\n\nKonec.", "ž".repeat(325));
    let mut splitter = Bubbles::default();
    let offsets = splitter.breaks(&text);
    assert_eq!(
        offsets,
        [text.find("```").unwrap(), text.find("Konec").unwrap()]
    );
    let mut incremental = Bubbles::default();
    let singles: Vec<_> = text
        .char_indices()
        .filter_map(|(i, c)| (!incremental.breaks(&c.to_string()).is_empty()).then_some(i))
        .collect();
    assert_eq!(singles, offsets);
    assert!(Bubbles::default().breaks("Ahoj!\n\nJak se máš?").is_empty());
    assert!(
        Bubbles::default()
            .breaks(&format!("{}\n\n", "a".repeat(900)))
            .is_empty()
    );
    assert_eq!(Bubbles::default().breaks(&"věta. ".repeat(100)), [630]);
}
