//! The prompt editor's layout, Done, Cancel and its question (UI §4.4.3).

use ratatui::layout::Rect;

use crate::forms::{EditorOutcome, PromptEditor, editor_layout};
use crate::input::Action;

fn screen(w: u16, h: u16) -> Rect {
    Rect::new(0, 0, w, h)
}

#[test]
fn text_follows_the_window_up_to_eighty_columns() {
    assert_eq!(editor_layout(screen(80, 24), 0).text.width, 74);
    assert_eq!(editor_layout(screen(100, 30), 0).text.width, 80);
    let wide = editor_layout(screen(200, 50), 0);
    assert_eq!(wide.text.width, 80);
    assert_eq!(wide.frame, Rect::new(58, 1, 84, 48), "centred, full height");
}

#[test]
fn stacked_prompts_take_rows_from_the_text() {
    assert_eq!(editor_layout(screen(80, 24), 0).text.height, 18);
    assert_eq!(editor_layout(screen(80, 24), 3).text.height, 14);
}

#[test]
fn a_tiny_screen_gives_an_empty_text_area_not_a_panic() {
    for (w, h) in [(0, 0), (1, 1), (5, 3), (80, 4)] {
        let l = editor_layout(screen(w, h), 3);
        let mut e = PromptEditor::new("Own prompt".into(), "one two\nthree");
        e.handle(Action::Up, l.text);
        e.handle(Action::PageDown, l.text);
        e.wheel(false, 3, l.text);
        let _ = e.shown(l.text);
        assert_eq!(
            e.handle(Action::Save, l.text),
            EditorOutcome::Done("one two\nthree".into())
        );
    }
}

fn area() -> Rect {
    Rect::new(2, 2, 20, 5)
}

fn editor(text: &str) -> PromptEditor {
    PromptEditor::new("Own prompt".into(), text)
}

#[test]
fn enter_and_the_new_line_key_add_a_line() {
    let mut e = editor("a");
    e.handle(Action::DialogEnter, area());
    e.handle(Action::NewLine, area());
    e.handle(Action::Char('b'), area());
    assert_eq!(
        e.handle(Action::Save, area()),
        EditorOutcome::Done("a\n\nb".into())
    );
}

#[test]
fn done_without_a_change_returns_the_same_bytes() {
    for text in ["a\tb", "漢字 é\n", "  spaced  \n\n", ""] {
        assert_eq!(
            editor(text).handle(Action::Save, area()),
            EditorOutcome::Done(text.into())
        );
    }
}

#[test]
fn esc_closes_an_unchanged_text_and_asks_about_a_changed_one() {
    assert_eq!(
        editor("a").handle(Action::Esc, area()),
        EditorOutcome::Cancel
    );
    let mut e = editor("a");
    e.handle(Action::Char('b'), area());
    assert_eq!(e.handle(Action::Esc, area()), EditorOutcome::Continue);
    assert!(e.asking());
    assert_eq!(e.handle(Action::Esc, area()), EditorOutcome::Continue);
    assert!(!e.asking(), "a second esc keeps editing");
}

#[test]
fn while_asking_only_y_n_and_esc_answer() {
    let mut e = editor("a");
    e.handle(Action::Char('b'), area());
    e.handle(Action::Esc, area());
    for a in [Action::Char('x'), Action::DialogEnter, Action::Save] {
        assert_eq!(e.handle(a, area()), EditorOutcome::Continue);
        assert!(e.asking());
    }
    e.paste("zzz", area());
    e.handle(Action::Char('n'), area());
    assert!(!e.asking());
    assert_eq!(
        e.clone().handle(Action::Save, area()),
        EditorOutcome::Done("ab".into())
    );
    e.handle(Action::Esc, area());
    assert_eq!(e.handle(Action::Char('y'), area()), EditorOutcome::Cancel);
}
