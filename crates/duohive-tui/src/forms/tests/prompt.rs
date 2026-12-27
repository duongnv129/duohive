//! A form's prompt, written in its box (UI §4.4.1, §4.4.3).

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use duohive_core::card::CardChange;
use ratatui::layout::{Position, Rect};

use super::*;
use crate::input::mouse::on_mouse;
use crate::render::prompt_area;
use crate::text_editor::Shown;

const QUESTION: &str = "Discard your changes?  y discard · n keep editing";

/// Billing-api's form on a 100×30 screen, the Own prompt focused and holding `text`.
fn prompt_form(text: &str) -> (Form, Org) {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    f.screen = Rect::new(0, 0, 100, 30);
    set_prompt(&mut f, text);
    (f, org)
}

fn prompt_model_at(mut f: Form, w: u16, h: u16) -> UiModel {
    let mut ui = model();
    ui.screen = Rect::new(0, 0, w, h);
    f.screen = ui.screen;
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

fn drawn(m: &UiModel) -> String {
    screen_text_at(m, m.screen.width, m.screen.height)
}

fn area(m: &UiModel) -> Rect {
    prompt_area(m.screen, form(m)).expect("the form has a prompt")
}

/// What the focused prompt shows.
fn shown(m: &UiModel) -> Shown {
    assert!(form(m).focused_is(FieldId::Prompt));
    form(m)
        .field(FieldId::Prompt)
        .unwrap()
        .editor
        .shown(area(m))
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
    let screen = drawn(m);
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle}\n{screen}"));
    let x = line[..line.find(needle).unwrap()].chars().count();
    Position::new(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
}

fn prompt_in(edit: Option<OrgEdit>) -> Option<String> {
    match edit {
        Some(OrgEdit::EditAgent { draft, .. }) => draft.fields.prompt,
        other => panic!("no agent edit: {other:?}"),
    }
}

#[test]
fn typing_goes_straight_into_the_prompt() {
    let (mut f, org) = prompt_form("one");
    press(&mut f, &org, Action::DialogEnter);
    typed(&mut f, &org, "two");
    press(&mut f, &org, Action::NewLine);
    f.paste("three\r\nfour\tfive", &org);
    assert!(f.focused_is(FieldId::Prompt));
    match press(&mut f, &org, Action::Save) {
        FormOutcome::Edit(e) => assert_eq!(
            prompt_in(Some(e)).as_deref(),
            Some("one\ntwo\nthree\nfour five")
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unchanged_prompt_is_saved_byte_for_byte() {
    for text in ["a\tb", "漢字 é\n", "  spaced  \n\n", "a\r\nb"] {
        let (f, org) = prompt_form(text);
        assert_eq!(prompt_in(f.edit(&org)).as_deref(), Some(text));
    }
    let (f, org) = prompt_form("  \n");
    assert_eq!(prompt_in(f.edit(&org)), None, "blank inherits");
}

#[test]
fn arrows_leave_the_prompt_at_its_ends() {
    let (mut f, org) = prompt_form("one\ntwo\nthree");
    press(&mut f, &org, Action::Up);
    press(&mut f, &org, Action::Up);
    assert!(f.focused_is(FieldId::Prompt));
    press(&mut f, &org, Action::Up);
    assert!(f.focused_is(FieldId::Goal));
    press(&mut f, &org, Action::Down);
    press(&mut f, &org, Action::Down);
    press(&mut f, &org, Action::Down);
    assert!(f.focused_is(FieldId::Prompt), "on the last row again");
    press(&mut f, &org, Action::Down);
    assert!(f.on_save());
}

#[test]
fn tab_leaves_the_prompt() {
    let (f, _) = prompt_form("one\ntwo");
    let mut m = prompt_model(f);
    for (code, on) in [
        (KeyCode::BackTab, FieldId::Goal),
        (KeyCode::Tab, FieldId::Prompt),
    ] {
        let a = map_key(&m, KeyEvent::new(code, KeyModifiers::NONE)).expect("mapped");
        update(&mut m, a);
        assert!(form(&m).focused_is(on));
    }
}

#[test]
fn esc_asks_before_a_changed_prompt_is_dropped() {
    let (f, org) = prompt_form("one");
    assert_eq!(f.clone().handle(Action::Esc, &org), FormOutcome::Cancel);
    for leave in ["prompt", "name", "cancel"] {
        let mut f = f.clone();
        press(&mut f, &org, Action::Char('!'));
        let mut how = Action::Esc;
        match leave {
            "name" => f.focus_field(FieldId::Name),
            "cancel" => {
                f.focus = f.fields.len() + 1;
                how = Action::DialogEnter;
            }
            _ => {}
        }
        assert_eq!(press(&mut f, &org, how), FormOutcome::Continue, "{leave}");
        let before = f.edit(&org);
        assert!(f.asking);
        for a in [
            Action::Char('x'),
            Action::DialogEnter,
            Action::Save,
            Action::Tab,
        ] {
            assert_eq!(press(&mut f, &org, a), FormOutcome::Continue);
        }
        f.paste("zzz", &org);
        assert!(f.asking);
        assert_eq!(f.edit(&org), before);
        // A second `esc` keeps editing.
        assert_eq!(press(&mut f, &org, Action::Esc), FormOutcome::Continue);
        assert!(!f.asking);
        press(&mut f, &org, how);
        press(&mut f, &org, Action::Char('n'));
        assert!(!f.asking);
        press(&mut f, &org, how);
        assert_eq!(
            press(&mut f, &org, Action::Char('y')),
            FormOutcome::Cancel,
            "{leave}"
        );
    }
}

#[test]
fn the_question_takes_the_buttons_place_and_clicks() {
    for (label, closes) in [("n keep editing", false), ("y discard", true)] {
        let (f, _) = prompt_form("one");
        let mut m = prompt_model(f);
        update(&mut m, Action::Char('!'));
        update(&mut m, Action::Esc);
        let text = drawn(&m);
        assert!(!text.contains("[ Save ]"), "{text}");
        assert_eq!(text.matches(QUESTION).count(), 2, "row and footer\n{text}");
        let at = cell_of(&m, label);
        click(&mut m, at.x, at.y);
        assert_eq!(m.dialog.is_none(), closes, "{label}");
    }
}

#[test]
fn a_cards_form_asks_only_about_your_own_change() {
    let org = org();
    let edit = edit_billing(&org, &stopped()).edit(&org).unwrap();
    let card = crate::fixtures::card(1, duohive_core::time::Millis(0), CardChange::Org(edit));
    let mut m = model();
    m.agents.insert(n("billing-api"), stopped());
    let mut f = crate::forms::form_for_card(&card, &m).expect("editable");
    f.focus_field(FieldId::Prompt);
    assert_eq!(f.clone().handle(Action::Esc, &org), FormOutcome::Cancel);
    f.handle(Action::Char('!'), &org);
    assert_eq!(f.handle(Action::Esc, &org), FormOutcome::Continue);
    assert_eq!(prompt_in(f.edit(&org)), Some(format!("{OWN_PROMPT}!")));
}

#[test]
fn the_box_grows_then_scrolls() {
    let rows = |lines| {
        let (f, _) = prompt_form(&numbered(lines));
        area(&prompt_model(f)).height
    };
    assert_eq!(rows(1), 3, "never under three");
    assert_eq!(rows(5), 5);
    let (f, _) = prompt_form(&numbered(40));
    let m = prompt_model(f);
    let text = drawn(&m);
    for part in ["Name  ", "row-40", "line 40 of 40", "[ Save ]"] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    assert!(!text.contains("row-1 "), "{text}");
}

#[test]
fn a_small_window_keeps_ten_rows_and_the_buttons() {
    let org = org();
    let mut f = edit_billing(&org, &running());
    set_prompt(&mut f, &numbered(30));
    assert_eq!(f.stacked.len(), 3);
    let mut m = prompt_model_at(f, 80, 24);
    assert_eq!(area(&m).height, 10);
    let text = drawn(&m);
    for part in ["row-21", "row-30", "[ Save ]", "[ Cancel ]", "is running"] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    assert!(!text.contains("Directory"), "{text}");
    insta::assert_snapshot!("prompt_small_window_80x24", text);
    // The fields come back when the prompt is left.
    form_mut(&mut m).focus_field(FieldId::Name);
    let mut all = String::new();
    for id in [FieldId::Cli, FieldId::Directory, FieldId::Worktrees] {
        form_mut(&mut m).focus_field(id);
        all = drawn(&m);
        assert!(all.contains("[ Save ]"), "{all}");
    }
    assert!(all.contains("Directory"), "{all}");
}

#[test]
fn a_prompt_elsewhere_shows_its_start_and_counts_the_rest() {
    let (mut f, _) = prompt_form(&numbered(40));
    f.focus_field(FieldId::Name);
    let m = prompt_model(f);
    let text = drawn(&m);
    let rows = usize::from(area(&m).height);
    assert!(text.contains("row-1 "), "{text}");
    assert!(text.contains(&format!("… +{} lines", 40 - rows)), "{text}");
    assert!(!text.contains("line 40 of 40"), "{text}");
}

#[test]
fn every_form_boxes_its_prompt_under_its_name() {
    let org = org();
    let (d, h) = (dirs(), Path::new(HOME));
    for (title, f) in [
        ("─ Role prompt ─", Form::edit_role(&org, &backend(), &d, h)),
        (
            "─ Team prompt ─",
            Form::edit_team(&org, &nn("Payments"), &d, h),
        ),
        ("─ Org prompt ─", Form::edit_org(&org, &stopped())),
        ("─ Own prompt ─", Form::new_agent(&org, &backend(), &d, h)),
    ] {
        let text = drawn(&prompt_model(f));
        assert!(text.contains(title), "{title}\n{text}");
    }
}

#[test]
fn a_click_puts_the_cursor_in_the_text_from_any_field() {
    for id in [FieldId::Name, FieldId::Worktrees, FieldId::Prompt] {
        let (mut f, _) = prompt_form("uno\ndos");
        f.focus_field(id);
        let mut m = prompt_model(f);
        let at = cell_of(&m, "uno");
        click(&mut m, at.x + 1, at.y);
        assert_eq!(shown(&m).cursor, (0, 1), "{id:?}");
    }
    // A prompt shown from its start is clicked where it shows.
    let (mut f, _) = prompt_form(&numbered(40));
    f.focus_field(FieldId::Name);
    let mut m = prompt_model(f);
    let at = cell_of(&m, "row-2 ");
    click(&mut m, at.x, at.y);
    assert_eq!(shown(&m).line, 2);
}

#[test]
fn a_popup_over_the_box_takes_the_click() {
    let (mut f, org) = prompt_form("uno\ndos");
    f.focus_field(FieldId::Model);
    f.set_models(&claude_lists());
    press(&mut f, &org, Action::DialogEnter);
    let mut m = prompt_model(f);
    let at = cell_of(&m, "haiku");
    click(&mut m, at.x, at.y);
    assert!(form(&m).focused_is(FieldId::Model));
    assert_eq!(text(form(&m), FieldId::Model), "haiku");
}

#[test]
fn the_wheel_scrolls_the_focused_prompt() {
    let (f, _) = prompt_form(&numbered(60));
    let mut m = prompt_model(f);
    let height = shown(&m).rows.len();
    mouse(&mut m, MouseEventKind::ScrollUp, 50, 10);
    assert_eq!(shown(&m).rows[0], format!("row-{}", 60 - height + 1 - 3));
    assert_eq!(shown(&m).line, 57);
    form_mut(&mut m).focus_field(FieldId::Name);
    let before = m.clone();
    mouse(&mut m, MouseEventKind::ScrollUp, 50, 10);
    assert_eq!(m.dialog, before.dialog, "nothing to scroll elsewhere");
}

#[test]
fn a_click_beside_the_form_does_nothing() {
    let (f, _) = prompt_form("one");
    let mut m = prompt_model_at(f, 160, 30);
    update(&mut m, Action::Char('x'));
    let before = m.clone();
    for y in 0..30 {
        click(&mut m, 2, y);
    }
    assert_eq!(m, before);
}

#[test]
fn forms_draw_at_every_size() {
    let org = org();
    let mut f = edit_billing(&org, &running());
    set_prompt(
        &mut f,
        "a long 漢字 word\n\nmore\n5\n6\n7\n8\n9\n10\n11\n12",
    );
    let stops = f.fields.len() + 2;
    for (w, h) in (1..=100)
        .step_by(3)
        .flat_map(|w| (1..=30).map(move |h| (w, h)))
    {
        let mut m = prompt_model_at(f.clone(), w, h);
        for focus in 0..stops {
            form_mut(&mut m).focus = focus;
            drawn(&m);
            click(&mut m, w / 2, h / 2);
            if m.dialog.is_none() {
                m = prompt_model_at(f.clone(), w, h);
            }
        }
    }
}

#[test]
fn prompt_grows_to_two_rows() {
    let (f, _) = prompt_form("first line\nsecond line");
    let m = prompt_model(f);
    let (first, second) = (cell_of(&m, "first line"), cell_of(&m, "second line"));
    assert_eq!((first.x, first.y + 1), (second.x, second.y));
    let text = drawn(&m);
    assert!(!text.contains('↵'), "{text}");
    insta::assert_snapshot!("prompt_two_rows_100x30", text);
}

#[test]
fn editor_keys_map() {
    let (f, _) = prompt_form("one");
    let m = prompt_model(f);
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
        (KeyCode::Tab, none, Some(Action::Tab)),
        (KeyCode::BackTab, none, Some(Action::BackTab)),
        (KeyCode::Char('c'), ctrl, None),
        (KeyCode::Char('q'), none, Some(Action::Char('q'))),
        (KeyCode::Char('s'), ctrl, Some(Action::Save)),
        (KeyCode::Enter, none, Some(Action::DialogEnter)),
        (KeyCode::Enter, KeyModifiers::SHIFT, Some(Action::NewLine)),
    ] {
        assert_eq!(map_key(&m, KeyEvent::new(code, mods)), want, "{code:?}");
    }
}

/// A form too tall for 100×24, its prompt under `stacked` read-only ones and not focused.
fn tall_form(stacked: usize) -> Form {
    let (mut f, _) = prompt_form("one\ntwo\nthree");
    f.stacked = vec![("Org".to_owned(), Some("Be brief.".to_owned())); stacked];
    f
}

#[test]
fn a_clipped_prompt_leaves_the_buttons_their_clicks() {
    let mut clipped = 0;
    for stacked in 0..=12 {
        for button in ["[ Save ]", "[ Cancel ]"] {
            let mut f = tall_form(stacked);
            f.focus_field(FieldId::Name);
            let mut m = prompt_model_at(f, 100, 24);
            let screen = drawn(&m);
            clipped += usize::from(screen.contains("─ Own prompt") && !screen.contains("│ three "));
            let at = cell_of(&m, button);
            let ev = MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: at.x + 2,
                row: at.y,
                modifiers: KeyModifiers::NONE,
            };
            on_mouse(&mut m, ev);
            let on_prompt = matches!(&m.dialog, Some(Dialog::Form(f)) if f.on_prompt());
            assert!(!on_prompt, "{button} under {stacked}\n{screen}");
        }
    }
    assert!(clipped > 0, "the prompt was never cut off");
}

/// The bottom border of the prompt's box.
fn counter(m: &UiModel) -> String {
    let screen = drawn(m);
    let from = screen.find("┌─ Own prompt").expect("the box");
    let edge = screen[from..].lines().find(|l| l.contains("└─")).unwrap();
    edge.split_once('└').unwrap().1.to_owned()
}

#[test]
fn the_counter_says_how_many_words() {
    let at = |text: &str, focused: bool| {
        let (mut f, _) = prompt_form(text);
        if !focused {
            f.focus_field(FieldId::Name);
        }
        counter(&prompt_model_at(f, 100, 30))
    };
    // Written in: always, next to the line.
    assert!(at("", true).contains("─ line 1 of 1 · 0 words ───┘"));
    assert!(at("one", true).contains("─ line 1 of 1 · 1 word ───┘"));
    let spaced = "  Ask   first.\n\n- then  run `make test`\n";
    assert!(at(spaced, true).contains("─ line 4 of 4 · 7 words ───┘"));
    // At rest: the words, after the lines left out if any, and nothing for an empty box.
    assert!(at("Ask first.", false).contains("── 2 words ───┘"));
    assert!(at(&numbered(40), false).contains(" lines · 40 words ───┘"));
    assert!(!at("", false).contains("word"));
}

#[test]
fn the_words_follow_typing() {
    let (f, _) = prompt_form("one");
    let mut m = prompt_model_at(f, 100, 30);
    for (c, want) in [(' ', "1 word "), ('t', "2 words "), ('w', "2 words ")] {
        update(&mut m, Action::Char(c));
        assert!(counter(&m).contains(want), "{c:?} {}", counter(&m));
    }
}
