//! A form's prompt: its read-only preview, and the editor it opens (UI §4.4.1, §4.4.3).

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use duohive_core::card::CardChange;
use ratatui::layout::{Position, Rect};

use super::*;
use crate::input::mouse::on_mouse;

/// Billing-api's form with the Own prompt focused and holding `text`.
fn prompt_form(text: &str) -> (Form, Org) {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    set_prompt(&mut f, text);
    (f, org)
}

fn prompt_model_at(f: Form, w: u16, h: u16) -> UiModel {
    let mut ui = model();
    ui.screen = Rect::new(0, 0, w, h);
    ui.dialog = Some(Dialog::Form(Box::new(f)));
    ui
}

fn prompt_model(f: Form) -> UiModel {
    prompt_model_at(f, 100, 30)
}

fn numbered(lines: usize) -> String {
    let rows: Vec<String> = (1..=lines).map(|i| format!("row-{i}")).collect();
    rows.join("\n")
}

/// What the open editor shows.
fn shown(m: &UiModel) -> crate::text_editor::Shown {
    let f = form(m);
    let area = f.editor_text_area().expect("the editor is open");
    f.editor.as_ref().unwrap().shown(area)
}

fn mouse(m: &mut UiModel, kind: MouseEventKind, x: u16, y: u16) {
    let ev = MouseEvent {
        kind,
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(on_mouse(m, ev), []);
}

fn click(m: &mut UiModel, x: u16, y: u16) {
    mouse(m, MouseEventKind::Down(MouseButton::Left), x, y);
}

/// The cell where `needle` starts on screen.
fn cell_of(m: &UiModel, needle: &str) -> Position {
    let screen = screen_text_at(m, m.screen.width, m.screen.height);
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle}\n{screen}"));
    let x = line[..line.find(needle).unwrap()].chars().count();
    Position::new(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
}

#[test]
fn arrows_step_past_the_prompt() {
    let (mut f, org) = prompt_form(&numbered(4));
    press(&mut f, &org, Action::Up);
    assert!(f.focused_is(FieldId::Worktrees));
    f.focus_field(FieldId::Prompt);
    press(&mut f, &org, Action::Down);
    assert!(f.on_save());
}

#[test]
fn enter_opens_the_editor_with_the_prompt() {
    let (f, _) = prompt_form("one\ntwo");
    let mut m = prompt_model(f);
    update(&mut m, Action::DialogEnter);
    let e = form(&m).editor.as_ref().expect("open");
    assert_eq!(e.title(), "Own prompt · billing-api");
    assert_eq!(shown(&m).rows, ["one", "two"]);
    assert_eq!(shown(&m).cursor, (1, 3));
}

#[test]
fn titles_name_the_node() {
    let org = org();
    let title = |mut f: Form| {
        f.focus_field(FieldId::Prompt);
        press(&mut f, &org, Action::DialogEnter);
        f.editor.as_ref().expect("open").title().to_owned()
    };
    let (d, h) = (dirs(), Path::new(HOME));
    assert_eq!(
        title(Form::edit_role(&org, &backend(), &d, h)),
        "Role prompt · Backend"
    );
    assert_eq!(
        title(Form::edit_team(&org, &nn("Payments"), &d, h)),
        "Team prompt · Payments"
    );
    assert_eq!(title(Form::edit_org(&org, &stopped())), "Org prompt");
    let mut nameless = Form::new_agent(&org, &backend(), &d, h);
    nameless.focus_field(FieldId::Name);
    clear(&mut nameless, &org);
    assert_eq!(title(nameless), "Own prompt");
}

#[test]
fn typing_and_pasting_on_the_preview_change_nothing() {
    let (mut f, org) = prompt_form("one\ntwo");
    let before = f.edit(&org);
    for a in [
        Action::Char('x'),
        Action::NewLine,
        Action::Backspace,
        Action::Home,
        Action::DeleteForward,
    ] {
        press(&mut f, &org, a);
    }
    f.paste("pasted", &org);
    assert_eq!(f.edit(&org), before);
    assert!(before.is_some());
}

fn prompt_in(edit: Option<OrgEdit>) -> Option<String> {
    match edit {
        Some(OrgEdit::EditAgent { draft, .. }) => draft.fields.prompt,
        other => panic!("no agent edit: {other:?}"),
    }
}

#[test]
fn done_puts_the_text_in_the_form_and_saves_nothing() {
    let (mut f, org) = prompt_form("one");
    f.screen = Rect::new(0, 0, 100, 30);
    press(&mut f, &org, Action::DialogEnter);
    press(&mut f, &org, Action::DialogEnter);
    typed(&mut f, &org, "two");
    f.paste("\r\nthree\tfour", &org);
    assert_eq!(press(&mut f, &org, Action::Save), FormOutcome::Continue);
    assert!(f.editor.is_none());
    assert!(f.focused_is(FieldId::Prompt));
    assert_eq!(
        prompt_in(f.edit(&org)).as_deref(),
        Some("one\ntwo\nthree four")
    );
    assert!(matches!(
        press(&mut f, &org, Action::Save),
        FormOutcome::Edit(_)
    ));
}

#[test]
fn cancel_leaves_the_form_as_it_was() {
    let (f, org) = prompt_form("one");
    let mut m = prompt_model(f);
    let before = form(&m).edit(&org);
    for a in [
        Action::DialogEnter,
        Action::Char('x'),
        Action::Esc,
        Action::Char('y'),
    ] {
        assert_eq!(update(&mut m, a), []);
    }
    assert!(form(&m).editor.is_none());
    assert_eq!(form(&m).edit(&org), before);
}

#[test]
fn done_with_only_spaces_inherits() {
    let (mut f, org) = prompt_form(" ");
    press(&mut f, &org, Action::DialogEnter);
    press(&mut f, &org, Action::Char(' '));
    press(&mut f, &org, Action::Save);
    assert_eq!(prompt_in(f.edit(&org)), None);
}

#[test]
fn preview_shows_four_rows_from_the_start_and_counts_the_rest() {
    let screen = |lines| screen_text(&prompt_model(prompt_form(&numbered(lines)).0));
    let six = screen(6);
    for row in ["row-1", "row-2", "row-3", "row-4", "… +2 lines"] {
        assert!(six.contains(row), "{row}\n{six}");
    }
    assert!(!six.contains("row-5"), "{six}");
    assert!(screen(5).contains("… +1 line "), "{}", screen(5));
    assert!(!screen(4).contains("… +"), "{}", screen(4));
}

#[test]
fn form_with_a_long_prompt_keeps_buttons_at_80x24() {
    let org = org();
    let mut f = edit_billing(&org, &running());
    set_prompt(&mut f, &numbered(20));
    assert_eq!(f.stacked.len(), 3);
    assert!(f.footer.is_some());
    let screen = screen_text_at(&prompt_model_at(f, 80, 24), 80, 24);
    assert!(screen.contains("[ Save ]"), "{screen}");
    assert!(screen.contains("[ Cancel ]"), "{screen}");
}

#[test]
fn a_card_forms_editor_returns_to_the_form() {
    let org = org();
    let edit = edit_billing(&org, &stopped()).edit(&org).unwrap();
    let card = crate::fixtures::card(1, duohive_core::time::Millis(0), CardChange::Org(edit));
    let mut m = model();
    m.screen = Rect::new(0, 0, 100, 30);
    m.agents.insert(n("billing-api"), stopped());
    let mut f = crate::forms::form_for_card(&card, &m).expect("editable");
    f.focus_field(FieldId::Prompt);
    m.dialog = Some(Dialog::Form(Box::new(f)));
    update(&mut m, Action::DialogEnter);
    update(&mut m, Action::Esc);
    assert!(form(&m).editor.is_none(), "back in the form, not the card");
    update(&mut m, Action::DialogEnter);
    update(&mut m, Action::Char('!'));
    update(&mut m, Action::Save);
    assert_eq!(
        prompt_in(form(&m).edit(&org)),
        Some(format!("{OWN_PROMPT}!"))
    );
}

#[test]
fn prompt_one_row_form_unchanged() {
    let org = org();
    let f = edit_billing(&org, &stopped());
    let screen = screen_text(&prompt_model(f));
    assert!(
        screen.contains("[ Own: Owns the billing service; invoices and retries."),
        "{screen}"
    );
    assert!(!screen.contains('↵'), "{screen}");
}

#[test]
fn prompt_grows_to_two_rows() {
    let (f, _) = prompt_form("first line\nsecond line");
    let screen = screen_text(&prompt_model(f));
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.contains("[ Own: first line"))
        .unwrap_or_else(|| panic!("{screen}"));
    assert!(lines[at + 1].contains("[      second line"), "{screen}");
    assert!(!screen.contains('↵'), "{screen}");
    insta::assert_snapshot!("prompt_two_rows_100x30", screen);
}

#[test]
fn role_prompt_rows_line_up_under_the_first() {
    // The role form's prompt has its label outside the box, so every row starts after it.
    let org = org();
    let mut f = Form::edit_role(&org, &backend(), &dirs(), Path::new(HOME));
    set_prompt(&mut f, "first line\nsecond line\n3\n4\n5");
    let m = prompt_model(f);
    let (first, second) = (cell_of(&m, "first line"), cell_of(&m, "second line"));
    assert_eq!((first.x, first.y + 1), (second.x, second.y));
    assert_eq!(cell_of(&m, "… +1 line").x, first.x);
}

#[test]
fn click_on_the_preview_opens_the_editor() {
    for row in ["row-1", "row-3"] {
        let (mut f, _) = prompt_form(&numbered(4));
        f.focus_field(FieldId::Name);
        let mut m = prompt_model(f);
        let at = cell_of(&m, row);
        click(&mut m, at.x, at.y);
        assert!(form(&m).editor.is_some(), "{row}");
    }
}

#[test]
fn click_in_the_editor_moves_the_cursor() {
    let (f, _) = prompt_form("uno\ndos");
    let mut m = prompt_model(f);
    update(&mut m, Action::DialogEnter);
    let at = cell_of(&m, "uno");
    click(&mut m, at.x + 1, at.y);
    assert_eq!(shown(&m).cursor, (0, 1));
    let at = cell_of(&m, "ctrl+s done");
    click(&mut m, at.x, at.y);
    assert!(form(&m).editor.is_none(), "the hint is clickable");
}

#[test]
fn wheel_in_the_editor_scrolls_three_lines() {
    let (f, _) = prompt_form(&numbered(60));
    let mut m = prompt_model(f);
    update(&mut m, Action::DialogEnter);
    let height = shown(&m).rows.len();
    mouse(&mut m, MouseEventKind::ScrollUp, 50, 10);
    assert_eq!(shown(&m).rows[0], format!("row-{}", 60 - height + 1 - 3));
    assert_eq!(shown(&m).line, 57);
}

#[test]
fn a_click_beside_the_editor_does_nothing() {
    let (f, _) = prompt_form("one");
    let mut m = prompt_model_at(f, 160, 30);
    update(&mut m, Action::DialogEnter);
    update(&mut m, Action::Char('x'));
    let before = m.clone();
    for y in 0..30 {
        click(&mut m, 2, y);
    }
    assert_eq!(m, before);
}

#[test]
fn editor_keys_map() {
    let (f, _) = prompt_form("one");
    let mut m = prompt_model(f);
    update(&mut m, Action::DialogEnter);
    let (none, ctrl, alt) = (KeyModifiers::NONE, KeyModifiers::CONTROL, KeyModifiers::ALT);
    for (code, mods, want) in [
        (KeyCode::Left, alt, Some(Action::WordLeft)),
        (KeyCode::Left, ctrl, Some(Action::WordLeft)),
        (KeyCode::Char('b'), alt, Some(Action::WordLeft)),
        (KeyCode::Right, alt, Some(Action::WordRight)),
        (KeyCode::Right, ctrl, Some(Action::WordRight)),
        (KeyCode::Char('f'), alt, Some(Action::WordRight)),
        (KeyCode::PageUp, none, Some(Action::PageUp)),
        (KeyCode::PageDown, none, Some(Action::PageDown)),
        (KeyCode::Tab, none, None),
        (KeyCode::BackTab, none, None),
        (KeyCode::Char('c'), ctrl, None),
        (KeyCode::Char('q'), none, Some(Action::Char('q'))),
        (KeyCode::Char('s'), ctrl, Some(Action::Save)),
        (KeyCode::Enter, none, Some(Action::DialogEnter)),
        (KeyCode::Enter, KeyModifiers::SHIFT, Some(Action::NewLine)),
    ] {
        assert_eq!(map_key(&m, KeyEvent::new(code, mods)), want, "{code:?}");
    }
}
