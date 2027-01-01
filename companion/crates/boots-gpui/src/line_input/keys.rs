//! Keyboard shortcuts of text fields.
//!
//! macOS moves by words with Option and by lines with Command. Windows and
//! Linux use Ctrl for words and Home and End for lines.

use gpui::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};

actions!(boots_line_input, [NewLine, SelectAll, Paste, Cut, Copy, Undo, Redo]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    /// The start of the next word. Windows stops there instead of at a word's end.
    NextWord,
    LineStart,
    LineEnd,
    Up,
    Down,
    PageUp,
    PageDown,
    Start,
    End,
}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = boots_line_input, no_json)]
pub struct Move {
    pub to: Motion,
    pub select: bool,
}

/// Deletes the selection, or everything from the caret to the target.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = boots_line_input, no_json)]
pub struct Erase {
    pub to: Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
    pub const CURRENT: Self = if cfg!(target_os = "macos") {
        Self::Mac
    } else if cfg!(target_os = "windows") {
        Self::Windows
    } else {
        Self::Linux
    };

    /// The key that goes with C and V.
    pub fn main(self, key: &str) -> String {
        format!("{}-{key}", if self == Self::Mac { "cmd" } else { "ctrl" })
    }
}

pub const SEND_KEYS: &str = if cfg!(target_os = "macos") { "⌘↩" } else { "Ctrl+Enter" };

/// Every text field. `LineInput` sets one of these as its key context.
const FIELDS: &str = "TextArea || TextInput || ComposerInput || PairingInput || SearchInput";
const AREAS: &str = "TextArea || ComposerInput";
/// The text of a message, which can be selected and copied but not changed.
const BUBBLE: &str = "BubbleText";

fn motions(platform: Platform) -> Vec<(&'static str, Motion)> {
    use Motion::*;
    let mut keys = vec![
        ("left", Left),
        ("right", Right),
        ("up", Up),
        ("down", Down),
        ("home", LineStart),
        ("end", LineEnd),
        ("pageup", PageUp),
        ("pagedown", PageDown),
    ];
    keys.extend(match platform {
        Platform::Mac => vec![
            ("alt-left", WordLeft),
            ("alt-right", WordRight),
            ("cmd-left", LineStart),
            ("cmd-right", LineEnd),
            ("cmd-up", Start),
            ("cmd-down", End),
            ("cmd-home", Start),
            ("cmd-end", End),
            // Every native Mac text field has these too.
            ("ctrl-a", LineStart),
            ("ctrl-e", LineEnd),
            ("ctrl-b", Left),
            ("ctrl-f", Right),
            ("ctrl-p", Up),
            ("ctrl-n", Down),
        ],
        Platform::Windows => vec![
            ("ctrl-left", WordLeft),
            ("ctrl-right", NextWord),
            ("ctrl-home", Start),
            ("ctrl-end", End),
        ],
        Platform::Linux => vec![
            ("ctrl-left", WordLeft),
            ("ctrl-right", WordRight),
            ("ctrl-home", Start),
            ("ctrl-end", End),
        ],
    });
    keys
}

fn erasures(platform: Platform) -> Vec<(&'static str, Motion)> {
    use Motion::*;
    let mut keys = vec![("backspace", Left), ("shift-backspace", Left), ("delete", Right)];
    keys.extend(match platform {
        Platform::Mac => vec![
            ("alt-backspace", WordLeft),
            ("alt-delete", WordRight),
            ("cmd-backspace", LineStart),
            ("cmd-delete", LineEnd),
            ("ctrl-h", Left),
            ("ctrl-d", Right),
            ("ctrl-k", LineEnd),
        ],
        _ => vec![("ctrl-backspace", WordLeft), ("ctrl-delete", WordRight)],
    });
    keys
}

/// A shortcut for one place, or for the whole app without a context.
pub fn bind(key: &str, action: impl Action, context: Option<&str>, cx: &App) -> KeyBinding {
    let context = context.map(|it| KeyBindingContextPredicate::parse(it).expect("valid context").into());
    KeyBinding::load(key, Box::new(action), context, false, None, cx).expect("valid shortcut")
}

pub fn bindings(platform: Platform, cx: &App) -> Vec<KeyBinding> {
    let fields = |key: &str, action: Box<dyn Action>| {
        let context = KeyBindingContextPredicate::parse(FIELDS).expect("valid context");
        KeyBinding::load(key, action, Some(context.into()), false, None, cx).expect("valid shortcut")
    };
    let mut all = Vec::new();
    for (key, to) in motions(platform) {
        all.push(fields(key, Box::new(Move { to, select: false })));
        // The letters have no variant with Shift.
        if !key.starts_with("ctrl-") || platform != Platform::Mac {
            all.push(fields(&shifted(key), Box::new(Move { to, select: true })));
        }
    }
    for (key, to) in erasures(platform) {
        all.push(fields(key, Box::new(Erase { to })));
    }
    let main = |key| platform.main(key);
    all.extend([
        fields(&main("a"), Box::new(SelectAll)),
        fields(&main("c"), Box::new(Copy)),
        fields(&main("x"), Box::new(Cut)),
        fields(&main("v"), Box::new(Paste)),
        // Pasted text is always plain.
        fields(&main("shift-v"), Box::new(Paste)),
        fields(&main("z"), Box::new(Undo)),
        fields(&main("shift-z"), Box::new(Redo)),
        bind("enter", NewLine, Some("TextArea"), cx),
        bind("shift-enter", NewLine, Some(AREAS), cx),
        bind(&main("a"), SelectAll, Some(BUBBLE), cx),
        bind(&main("c"), Copy, Some(BUBBLE), cx),
    ]);
    if platform == Platform::Mac {
        all.push(fields("shift-delete", Box::new(Erase { to: Motion::Right })));
    } else {
        all.extend([
            fields("ctrl-y", Box::new(Redo)),
            fields("ctrl-insert", Box::new(Copy)),
            bind("ctrl-insert", Copy, Some(BUBBLE), cx),
            fields("shift-insert", Box::new(Paste)),
            fields("shift-delete", Box::new(Cut)),
        ]);
    }
    all
}

fn shifted(key: &str) -> String {
    match key.rsplit_once('-') {
        Some((modifiers, key)) => format!("{modifiers}-shift-{key}"),
        None => format!("shift-{key}"),
    }
}
