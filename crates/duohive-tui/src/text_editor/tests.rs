//! Moving, scrolling and pasting in the shared text editor (UI §4.4.3).

use ratatui::layout::{Position, Rect};

use super::TextEditor;
use crate::input::Action;

fn area() -> Rect {
    Rect::new(2, 2, 20, 5)
}

fn editor(text: &str) -> TextEditor {
    TextEditor::new(text)
}

#[test]
fn a_new_width_keeps_the_cursor_on_the_same_character() {
    let mut e = editor(&"word ".repeat(30));
    e.handle(Action::WordLeft, area());
    e.handle(Action::Char('X'), area());
    for w in [7, 60, 20] {
        let _ = e.shown(Rect::new(2, 2, w, 5));
    }
    e.handle(Action::Char('Y'), Rect::new(2, 2, 60, 5));
    assert!(e.text().ends_with("XYword "), "{}", e.text());
}

#[test]
fn the_view_follows_the_cursor_and_counts_lines() {
    let mut e = editor("1\n2\n3\n4\n5\n6\n7\n8");
    let s = e.shown(area());
    assert_eq!((s.rows.len(), s.line, s.total), (5, 8, 8));
    assert_eq!(s.rows[4], "8");
    e.handle(Action::PageUp, area());
    assert_eq!(e.shown(area()).line, 3);
    e.handle(Action::PageUp, area());
    assert_eq!(e.shown(area()).rows[0], "1");
}

#[test]
fn the_wheel_scrolls_and_pulls_the_cursor_along() {
    let mut e = editor("1\n2\n3\n4\n5\n6\n7\n8");
    e.wheel(true, 3, area());
    let s = e.shown(area());
    assert_eq!((s.rows[0].as_str(), s.line), ("1", 5));
}

#[test]
fn a_click_places_the_cursor_and_ignores_the_frame() {
    let mut e = editor("one\ntwo");
    e.click(Position::new(3, 2), area());
    assert_eq!(e.shown(area()).cursor, (0, 1));
    e.click(Position::new(0, 0), area());
    assert_eq!(e.shown(area()).cursor, (0, 1), "outside the text: unmoved");
    e.click(Position::new(9, 6), area());
    assert_eq!(e.shown(area()).cursor, (1, 3), "below the text: its end");
}

#[test]
fn paste_keeps_line_breaks_and_turns_tabs_to_spaces() {
    let mut e = editor("");
    e.paste("a\r\nb\tc", area());
    assert_eq!(e.text(), "a\nb c");
}

#[test]
fn a_tab_counts_and_shows_as_one_space_and_stays_in_the_text() {
    let e = editor("a\tb");
    let s = e.shown(area());
    assert_eq!((s.rows[0].as_str(), s.cursor), ("a b", (0, 3)));
    assert_eq!(e.text(), "a\tb");
}

#[test]
fn a_taller_view_fills_with_the_lines_above() {
    let mut e = editor("1\n2\n3\n4\n5\n6");
    e.handle(Action::Left, Rect::new(2, 2, 20, 2));
    assert_eq!(e.shown(area()).rows, ["2", "3", "4", "5", "6"]);
}

#[test]
fn at_rest_it_shows_its_start_and_a_click_lands_there() {
    let area = Rect::new(0, 0, 20, 3);
    let mut e = TextEditor::new("1\n2\n3\n4\n5\n6");
    assert_eq!(e.at_rest(area).rows, ["1", "2", "3"]);
    assert_eq!(e.at_rest(area).total, 6);
    e.click_at_rest(Position::new(0, 1), area);
    assert_eq!(e.shown(area).line, 2);
}

#[test]
fn it_knows_its_first_and_last_row() {
    let mut e = TextEditor::new("one two");
    // Wrapped in five cells: `one` and `two`.
    assert!(e.on_last_row(5) && !e.on_first_row(5));
    assert!(e.on_last_row(20) && e.on_first_row(20));
    e.handle(Action::Up, Rect::new(0, 0, 5, 3));
    assert!(e.on_first_row(5) && !e.on_last_row(5));
}
