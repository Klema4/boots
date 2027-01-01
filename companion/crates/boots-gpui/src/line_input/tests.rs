//! Presses real keys in a real field. The shortcuts of every platform are
//! tested on every platform.

use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext};

struct Form(Entity<LineInput>);

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(300.)).child(self.0.clone())
    }
}

/// A focused field with this text and the caret at its end.
fn open<'a>(
    platform: Platform,
    text: &str,
    cx: &'a mut TestAppContext,
    build: fn(&mut Context<LineInput>) -> LineInput,
) -> (Entity<LineInput>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        let keys = bindings(platform, cx);
        cx.bind_keys(keys);
    });
    let (form, cx) = cx.add_window_view(|_, cx| Form(cx.new(build)));
    let field = form.read_with(cx, |form, _| form.0.clone());
    let text = text.to_owned();
    cx.update(|window, cx| {
        let focus = field.read(cx).focus_handle.clone();
        window.focus(&focus, cx);
        window.activate_window();
        field.update(cx, |field, cx| field.set_content(text, cx));
    });
    cx.run_until_parked();
    (field, cx)
}

fn line(cx: &mut Context<LineInput>) -> LineInput {
    LineInput::new("", "Name", cx)
}

fn area(cx: &mut Context<LineInput>) -> LineInput {
    LineInput::textarea("Notes", cx)
}

/// The text with `|` at the caret, or around the selection.
fn state(field: &Entity<LineInput>, cx: &mut VisualTestContext) -> String {
    field.read_with(cx, |field, _| {
        let mut text = field.content.to_string();
        let range = field.selected_range.clone();
        text.insert(range.end, '|');
        if !range.is_empty() {
            text.insert(range.start, '|');
        }
        text
    })
}

/// Presses the keys one by one and checks the field after each of them.
fn press(field: &Entity<LineInput>, cx: &mut VisualTestContext, steps: &[(&str, &str)]) {
    for (keys, expected) in steps {
        cx.simulate_keystrokes(keys);
        assert_eq!(state(field, cx), *expected, "after {keys}");
    }
}

#[gpui::test]
fn mac_moves_and_deletes_by_words_and_lines(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Mac, "krásný nový svět", cx, line);
    press(&field, cx, &[
        ("alt-left", "krásný nový |svět"),
        ("alt-shift-left", "krásný |nový |svět"),
        ("right", "krásný nový |svět"),
        ("cmd-left", "|krásný nový svět"),
        ("alt-right", "krásný| nový svět"),
        ("cmd-shift-right", "krásný| nový svět|"),
        ("left", "krásný| nový svět"),
        ("ctrl-e", "krásný nový svět|"),
        ("alt-backspace", "krásný nový |"),
        ("cmd-a", "|krásný nový |"),
        ("cmd-left", "|krásný nový "),
        ("alt-delete", "| nový "),
        ("cmd-delete", "|"),
        ("cmd-z", "| nový "),
        ("cmd-right", " nový |"),
        ("cmd-backspace", "|"),
    ]);
}

#[gpui::test]
fn windows_moves_and_deletes_by_words_and_lines(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Windows, "krásný nový svět", cx, line);
    press(&field, cx, &[
        ("ctrl-left", "krásný nový |svět"),
        ("ctrl-shift-left", "krásný |nový |svět"),
        ("home", "|krásný nový svět"),
        ("ctrl-right", "krásný |nový svět"),
        ("ctrl-shift-right", "krásný |nový |svět"),
        ("shift-end", "krásný |nový svět|"),
        ("end", "krásný nový svět|"),
        ("ctrl-backspace", "krásný nový |"),
        ("ctrl-a", "|krásný nový |"),
        ("ctrl-home", "|krásný nový "),
        ("ctrl-delete", "| nový "),
        ("ctrl-shift-end", "| nový |"),
        ("backspace", "|"),
        ("ctrl-z", "| nový |"),
        ("ctrl-y", "|"),
    ]);
}

#[gpui::test]
fn linux_stops_at_the_end_of_a_word(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Linux, "one two", cx, line);
    press(&field, cx, &[
        ("ctrl-home", "|one two"),
        ("ctrl-right", "one| two"),
        ("ctrl-shift-right", "one| two|"),
        ("ctrl-delete", "one|"),
    ]);
}

#[gpui::test]
fn clipboard_works_on_both_platforms(cx: &mut TestAppContext) {
    for (platform, keys) in [
        (Platform::Mac, ["cmd-a", "cmd-x", "cmd-v", "cmd-c", "cmd-shift-v"]),
        (Platform::Windows, ["ctrl-a", "shift-delete", "shift-insert", "ctrl-insert", "ctrl-v"]),
    ] {
        let (field, cx) = open(platform, "boots", cx, line);
        let [all, cut, paste, copy, plain] = keys;
        press(&field, cx, &[
            (all, "|boots|"),
            (cut, "|"),
            (paste, "boots|"),
            (all, "|boots|"),
            (copy, "|boots|"),
            (plain, "boots|"),
            (plain, "bootsboots|"),
        ]);
    }
}

#[gpui::test]
fn undo_goes_back_by_words(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Mac, "", cx, line);
    cx.simulate_input("one two");
    press(&field, cx, &[
        ("backspace", "one tw|"),
        ("backspace", "one t|"),
        ("cmd-z", "one two|"),
        ("cmd-z", "one|"),
        ("cmd-z", "|"),
        ("cmd-z", "|"),
        ("cmd-shift-z", "one|"),
        ("cmd-shift-z", "one two|"),
        ("cmd-shift-z", "one t|"),
        ("cmd-shift-z", "one t|"),
    ]);
    // A new edit drops what could be redone.
    cx.simulate_keystrokes("cmd-z");
    cx.simulate_input("!");
    press(&field, cx, &[("cmd-shift-z", "one two!|"), ("cmd-z", "one two|")]);
}

#[gpui::test]
fn undo_takes_a_composed_letter_as_one_step(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Mac, "ka", cx, line);
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "ˇ", None, window, cx);
            field.replace_text_in_range(None, "č", window, cx);
        })
    });
    press(&field, cx, &[("cmd-z", "ka|"), ("cmd-shift-z", "kač|")]);
}

#[gpui::test]
fn a_password_hides_its_words_and_never_leaves_the_field(cx: &mut TestAppContext) {
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    let (field, cx) = open(Platform::Mac, "my secret", cx, |cx| LineInput::password("Password", cx));
    press(&field, cx, &[
        ("alt-left", "|my secret"),
        ("alt-right", "my secret|"),
        ("cmd-a", "|my secret|"),
        ("cmd-c", "|my secret|"),
        ("cmd-x", "|my secret|"),
    ]);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("before"));
    press(&field, cx, &[("alt-backspace", "|"), ("cmd-z", "|")]);
}

#[gpui::test]
fn a_text_area_moves_by_rows(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Windows, "first line\nab\nthird line", cx, area);
    press(&field, cx, &[
        ("up", "first line\nab|\nthird line"),
        // The caret comes back to the column where it started.
        ("up", "first line|\nab\nthird line"),
        ("home", "|first line\nab\nthird line"),
        ("up", "|first line\nab\nthird line"),
        ("shift-down", "|first line\n|ab\nthird line"),
        ("ctrl-end", "first line\nab\nthird line|"),
        ("down", "first line\nab\nthird line|"),
        ("shift-home", "first line\nab\n|third line|"),
        ("enter", "first line\nab\n\n|"),
        ("ctrl-a", "|first line\nab\n\n|"),
    ]);
}

#[gpui::test]
fn home_and_end_stay_on_a_wrapped_row(cx: &mut TestAppContext) {
    let text = "word ".repeat(40);
    let (field, cx) = open(Platform::Windows, &text, cx, area);
    cx.simulate_keystrokes("ctrl-home end");
    let end = field.read_with(cx, |field, _| field.cursor_offset());
    assert!(end > 0 && end < text.len(), "end of the first row, not of the text: {end}");
    cx.simulate_keystrokes("end");
    assert_eq!(field.read_with(cx, |field, _| field.cursor_offset()), end);
    cx.simulate_keystrokes("home");
    assert_eq!(field.read_with(cx, |field, _| field.cursor_offset()), 0);
}

#[gpui::test]
fn clicks_select_words_and_paragraphs(cx: &mut TestAppContext) {
    let (field, cx) = open(Platform::Mac, "one two\nthree", cx, area);
    let at = cx.update(|_, cx| {
        let layout = field.read(cx).area.as_ref().unwrap().layout.clone().unwrap();
        layout.position_for_index(5).unwrap() + point(px(1.), px(5.))
    });
    for (clicks, expected) in [(2, "one |two|\nthree"), (3, "|one two|\nthree"), (4, "|one two\nthree|")] {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count: clicks,
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        assert_eq!(state(&field, cx), expected, "{clicks} clicks");
    }
}
