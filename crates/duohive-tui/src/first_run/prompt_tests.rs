//! The Role prompt of Agent Squad's step in the prompt editor (UI §4.3, §4.4.3).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use duohive_core::command::Command;
use duohive_core::templates::{STARTER_PROMPTS, TemplateInput};
use ratatui::layout::Rect;

use super::tests::{at, click, focused_at, model, press, text, type_text, wiz};
use super::{ROLE_PROMPT, Step, TemplateChoice};
use crate::forms::{LineEdit, editor_layout};
use crate::input::mouse::on_mouse;
use crate::input::{UiEffect, map_key, paste, update};
use crate::model::UiModel;

/// Step 3 of Agent Squad with the Role prompt focused.
fn on_prompt() -> UiModel {
    let mut w = at(TemplateChoice::AgentSquad);
    w.squad.directory = LineEdit::new("~/code/app");
    w.focus = ROLE_PROMPT;
    let mut m = model(w);
    m.screen = Rect::new(0, 0, 120, 40);
    m
}

fn in_editor() -> UiModel {
    let mut m = on_prompt();
    press(&mut m, KeyCode::Enter);
    m
}

fn chord(m: &mut UiModel, code: KeyCode, mods: KeyModifiers) -> Vec<UiEffect> {
    map_key(m, KeyEvent::new(code, mods)).map_or_else(Vec::new, |a| update(m, a))
}

fn save(m: &mut UiModel) {
    assert_eq!(chord(m, KeyCode::Char('s'), KeyModifiers::CONTROL), []);
}

#[test]
fn enter_on_the_role_prompt_opens_the_editor() {
    let m = in_editor();
    let e = wiz(&m).editor.as_ref().expect("the editor");
    assert_eq!(e.title(), "Role prompt · Generalist");
    assert_eq!(e.text_editor().text(), STARTER_PROMPTS[0].1);
    let screen = text(&m);
    assert!(screen.contains("─ Role prompt · Generalist ─"), "{screen}");
    assert!(screen.contains("ctrl+s done"), "{screen}");
    assert!(!screen.contains("step 3 of 3"), "{screen}");
}

#[test]
fn a_click_on_the_role_prompt_opens_the_editor_from_any_field() {
    for focus in 0..=7 {
        let mut m = focused_at(TemplateChoice::AgentSquad, focus);
        click(&mut m, "You are a careful");
        assert!(wiz(&m).editor.is_some(), "from {focus}");
        assert_eq!(wiz(&m).focus, ROLE_PROMPT);
    }
    // With the folder popup open, the path stays as typed.
    let mut m = focused_at(TemplateChoice::AgentSquad, 1);
    type_text(&mut m, "~/code/a");
    assert!(wiz(&m).suggest.open);
    click(&mut m, "Role prompt");
    assert!(wiz(&m).editor.is_some());
    assert_eq!(wiz(&m).squad.directory.text(), "~/code/a");
}

#[test]
fn done_returns_to_step_three_with_the_text() {
    let mut m = in_editor();
    press(&mut m, KeyCode::Enter);
    type_text(&mut m, "Ask first.");
    save(&mut m);
    assert_eq!(wiz(&m).editor, None);
    assert_eq!((wiz(&m).step, wiz(&m).focus), (Step::Form, ROLE_PROMPT));
    let want = format!("{}\nAsk first.", STARTER_PROMPTS[0].1);
    assert_eq!(wiz(&m).squad.prompt.text(), want);
    // On to Create org, past Back.
    press(&mut m, KeyCode::Tab);
    press(&mut m, KeyCode::Tab);
    match press(&mut m, KeyCode::Enter).as_slice() {
        [
            UiEffect::Send(Command::CreateOrg {
                template: TemplateInput::AgentSquad(squad),
                ..
            }),
        ] => assert_eq!(squad.prompt.as_deref(), Some(want.as_str())),
        other => panic!("{other:?}"),
    }
}

#[test]
fn esc_in_the_editor_stays_on_step_three() {
    let mut m = in_editor();
    press(&mut m, KeyCode::Esc);
    assert_eq!(wiz(&m).editor, None);
    assert_eq!(wiz(&m).step, Step::Form);
    assert!(!wiz(&m).ask_quit);
    // With changes it asks, and `y` drops them.
    press(&mut m, KeyCode::Enter);
    type_text(&mut m, "x");
    press(&mut m, KeyCode::Esc);
    assert!(text(&m).contains("Discard your changes?"));
    press(&mut m, KeyCode::Char('y'));
    assert_eq!(wiz(&m).editor, None);
    assert_eq!(wiz(&m).step, Step::Form);
    assert_eq!(wiz(&m).squad.prompt.text(), STARTER_PROMPTS[0].1);
}

#[test]
fn typing_on_the_row_changes_nothing() {
    let mut m = on_prompt();
    type_text(&mut m, "x y");
    press(&mut m, KeyCode::Backspace);
    paste(&mut m, "pasted");
    assert_eq!(wiz(&m).squad.prompt.text(), STARTER_PROMPTS[0].1);
    assert_eq!(wiz(&m).editor, None);
}

#[test]
fn the_hint_says_how_to_edit_the_focused_prompt() {
    let mut m = on_prompt();
    assert!(text(&m).contains("enter edit prompt"));
    press(&mut m, KeyCode::Tab);
    let screen = text(&m);
    assert!(!screen.contains("enter edit prompt"), "{screen}");
    assert!(screen.contains("tab · enter · esc"), "{screen}");
}

#[test]
fn the_row_shows_the_first_line() {
    let mut m = on_prompt();
    m.wizard.as_mut().unwrap().squad.prompt =
        LineEdit::new("One.\nTwo, and a good deal more text.");
    let screen = text(&m);
    assert!(
        screen.contains("[One.↵Two, and a good deal mo]"),
        "{screen}"
    );
}

#[test]
fn q_and_ctrl_c_in_the_editor_do_not_quit() {
    let mut m = in_editor();
    assert_eq!(press(&mut m, KeyCode::Char('q')), []);
    assert_eq!(chord(&mut m, KeyCode::Char('c'), KeyModifiers::CONTROL), []);
    let e = wiz(&m).editor.as_ref().expect("still open");
    assert!(e.text_editor().text().ends_with('q'));
    assert!(!e.asking() && !wiz(&m).ask_quit);
}

#[test]
fn paste_new_line_keys_and_the_mouse_reach_the_editor() {
    let mut m = in_editor();
    paste(&mut m, "\r\nb");
    chord(&mut m, KeyCode::Enter, KeyModifiers::SHIFT);
    chord(&mut m, KeyCode::Enter, KeyModifiers::ALT);
    let want = format!("{}\nb\n\n", STARTER_PROMPTS[0].1);
    let shown = |m: &UiModel| {
        let e = wiz(m).editor.as_ref().expect("the editor");
        (
            e.text_editor().text().to_owned(),
            e.shown(editor_layout(m.screen, 0).text).cursor,
        )
    };
    // The starter prompt takes two rows.
    assert_eq!(shown(&m), (want.clone(), (4, 0)));
    let area = editor_layout(m.screen, 0).text;
    let ev = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.x + 2,
        row: area.y,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(on_mouse(&mut m, ev), []);
    assert_eq!(shown(&m), (want, (0, 2)));
}
