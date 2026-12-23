//! Wrapped rows and vertical moves in the line editor (DSP.5).

use super::*;

/// `text` with the cursor at grapheme `at`.
fn edit_at(text: &str, at: usize) -> LineEdit {
    let mut e = LineEdit::new(text);
    e.home();
    for _ in 0..at {
        e.right();
    }
    e
}

#[test]
fn wrap_breaks_at_newline() {
    assert_eq!(LineEdit::new("ab\ncd").wrap(10), [0..3, 3..5]);
}

#[test]
fn wrap_breaks_at_last_space_that_fits() {
    assert_eq!(LineEdit::new("hello world").wrap(8), [0..6, 6..11]);
}

#[test]
fn wrap_long_word_mid_word() {
    assert_eq!(LineEdit::new("abcdefghij").wrap(4), [0..4, 4..8, 8..10]);
}

#[test]
fn wrap_never_splits_wide_graphemes() {
    assert_eq!(LineEdit::new("日本語").wrap(3), [0..1, 1..2, 2..3]);
    assert_eq!(LineEdit::new("日本語").wrap(5), [0..2, 2..3]);
    assert_eq!(
        LineEdit::new("日本").wrap(1),
        [0..1, 1..2],
        "always progresses"
    );
}

#[test]
fn wrap_trailing_newline_gives_empty_last_row() {
    assert_eq!(LineEdit::new("ab\n").wrap(10), [0..3, 3..3]);
    assert_eq!(LineEdit::new("\n").wrap(10), [0..1, 1..1]);
}

#[test]
fn wrap_empty_text_is_one_row() {
    let rows = LineEdit::new("").wrap(10);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].is_empty());
}

#[test]
fn line_up_down_keep_column_across_a_short_row() {
    // Rows: `abcdef\n` 0..7, `ab\n` 7..10, `abcdef` 10..16.
    let mut e = edit_at("abcdef\nab\nabcdef", 5);
    assert!(e.line_down(80));
    assert_eq!(e.cursor(), 9, "the short row's end, before its newline");
    assert!(e.line_down(80));
    assert_eq!(e.cursor(), 15, "back to the remembered column 5");
    assert!(e.line_up(80));
    assert_eq!(e.cursor(), 9);
}

#[test]
fn line_up_and_down_cross_a_soft_wrap() {
    let mut e = LineEdit::new("hello world");
    assert_eq!(e.cursor(), 11);
    assert!(e.line_up(8));
    assert_eq!(e.cursor(), 5, "column 5 of `hello `");
    assert!(e.line_down(8));
    assert_eq!(e.cursor(), 11);
}

#[test]
fn line_up_on_first_row_returns_false_and_stays() {
    let mut e = edit_at("abc\ndef", 3);
    assert!(!e.line_up(80));
    assert_eq!(e.cursor(), 3);
}

#[test]
fn line_down_on_last_row_returns_false_and_stays() {
    let mut e = edit_at("abc\ndef", 5);
    assert!(!e.line_down(80));
    assert_eq!(e.cursor(), 5);
}

#[test]
fn horizontal_move_clears_remembered_column() {
    let mut e = edit_at("abcdef\nab\nabcdef", 5);
    assert!(e.line_down(80));
    e.left();
    assert_eq!(e.cursor(), 8);
    assert!(e.line_down(80));
    assert_eq!(e.cursor(), 11, "column 1, not the old 5");
}

#[test]
fn typing_clears_remembered_column() {
    let mut e = edit_at("abcdef\nab\nabcdef", 5);
    assert!(e.line_down(80));
    e.insert('x');
    assert!(e.line_down(80));
    // The last row now starts at 11; column 3 (after `abx`) is 14, the old column 5 would be 16.
    assert_eq!(e.cursor(), 14, "column 3 after `abx`");
}

#[test]
fn row_start_and_end_stay_on_the_line() {
    let mut e = LineEdit::new("one\ntwo\nthree");
    e.place(80, 1, 1);
    e.row_end(80);
    assert_eq!(e.cursor(), 7, "after `two`, before its newline");
    e.row_start(80);
    assert_eq!(e.cursor(), 4);
}

#[test]
fn row_end_on_a_wrapped_row_stays_on_that_row() {
    let mut e = LineEdit::new("abcd efgh ijkl");
    e.place(5, 0, 0);
    e.row_end(5);
    assert_eq!(e.cursor_at(5).0, 0);
    assert_eq!(e.cursor(), 4, "before the space the row breaks at");
}

#[test]
fn word_moves_cross_punctuation_and_lines() {
    let mut e = LineEdit::new("run make-test\n  now");
    e.word_left();
    assert_eq!(e.cursor(), 16, "start of `now`");
    e.word_left();
    assert_eq!(e.cursor(), 9, "start of `test`");
    e.word_right();
    assert_eq!(e.cursor(), 13, "end of `test`");
    e.word_right();
    e.word_right();
    assert_eq!(e.cursor(), 19, "stops at the end");
}

#[test]
fn place_clamps_past_the_row_and_past_the_text() {
    let mut e = LineEdit::new("one\ntwo");
    e.place(80, 0, 50);
    assert_eq!(e.cursor(), 3);
    e.place(80, 9, 50);
    assert_eq!(e.cursor(), 7);
}

#[test]
fn place_on_a_wide_character_lands_before_it() {
    let mut e = LineEdit::new("a漢b");
    e.place(80, 0, 2);
    assert_eq!(e.cursor(), 1);
}

#[test]
fn rows_from_gives_the_window_asked_for() {
    let e = LineEdit::new("a\nb\nc\nd");
    assert_eq!(e.rows_from(80, 1, 2), ["b", "c"]);
    assert!(e.rows_from(80, 9, 2).is_empty());
}

#[test]
fn wrap_breaks_a_long_word_after_a_short_one() {
    assert_eq!(
        LineEdit::new("ab cdefghijk").rows_from(4, 0, 9),
        ["ab ", "cdef", "ghij", "k"]
    );
}

#[test]
fn cursor_at_follows_a_wrapped_word() {
    // The first letter of the wrapped word, the second, and the space it broke at.
    assert_eq!(edit_at("aaa bbbb", 4).cursor_at(6), (1, 0));
    assert_eq!(edit_at("aaa bbbb", 5).cursor_at(6), (1, 1));
    assert_eq!(edit_at("aaa bbbb", 3).cursor_at(6), (0, 3));
}

#[test]
fn cursor_at_on_a_newline_ends_its_row() {
    assert_eq!(edit_at("ab\ncd", 2).cursor_at(8), (0, 2));
    assert_eq!(edit_at("ab\ncd", 3).cursor_at(8), (1, 0));
}

#[test]
fn cursor_never_leaves_the_box() {
    // After a full row, and on spaces past the edge.
    for (text, at) in [("abcd", 4), ("abcd  e", 5), ("abcd   ", 7)] {
        let e = edit_at(text, at);
        let (row, col) = e.cursor_at(4);
        assert!(col <= 4 && row < e.wrap(4).len(), "{text:?} {row} {col}");
    }
}

#[test]
fn windows_line_breaks_break_lines_and_stay_in_the_text() {
    let mut e = LineEdit::new("one\r\ntwo\r\n");
    assert_eq!(e.rows_from(80, 0, 9), ["one", "two", ""]);
    assert_eq!(e.cursor_at(80), (2, 0));
    e.place(80, 0, 9);
    assert_eq!(e.cursor_at(80), (0, 3));
    assert_eq!(e.head(80), "one↵two↵");
    assert_eq!(e.text(), "one\r\ntwo\r\n");
}
