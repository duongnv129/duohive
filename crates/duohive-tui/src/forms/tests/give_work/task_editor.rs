//! The Give work task in the shared text editor (UI §4.5, §4.4.3).

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use super::*;
use crate::input::mouse::on_mouse;
use crate::render::task_area;
use crate::text_editor::Shown;

fn numbered(lines: usize) -> String {
    let all: Vec<String> = (1..=lines).map(|i| format!("line {i:02}")).collect();
    all.join("\n")
}

/// The dialog open on `m`'s selection at this size, `task` pasted in.
fn open_with(mut m: UiModel, task: &str, w: u16, h: u16) -> UiModel {
    m.screen = Rect::new(0, 0, w, h);
    space(&mut m);
    paste(&mut m, task);
    m
}

fn two_free() -> UiModel {
    role_model([
        (AgentState::Working, 1),
        (AgentState::Idle, 5),
        (AgentState::Finished, 10),
    ])
}

fn drawn(m: &UiModel) -> String {
    screen_text_at(m, m.screen.width, m.screen.height)
}

fn area(m: &UiModel) -> Rect {
    task_area(m.screen, dialog(m))
}

fn shown(m: &UiModel) -> Shown {
    dialog(m).task.shown(area(m))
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

#[test]
fn the_box_grows_with_the_task_and_the_run_row_stays() {
    let m = open_with(stopped_model(), &numbered(10), 100, 30);
    let text = drawn(&m);
    for i in 1..=10 {
        assert!(text.contains(&format!("│ line {i:02} ")), "{i}\n{text}");
    }
    assert!(text.contains("( ) new worktree"), "{text}");

    let m = open_with(stopped_model(), &numbered(60), 80, 24);
    let text = drawn(&m);
    assert!(text.contains("│ line 60 "), "{text}");
    assert!(!text.contains("│ line 01 "), "{text}");
    for part in [
        "┌─ Give work · billing-api",
        "┌─ Task ─",
        " line 60 of 60 ",
        "( ) new worktree",
        "[ Give work ]  [ Cancel ]",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    // The two borders, 18 rows of text, Run and the buttons.
    assert_eq!(area(&m).height, 18);
    assert!(text.lines().last().unwrap().contains('└'), "{text}");
}

#[test]
fn it_is_as_wide_as_a_form() {
    let mut m = open_with(stopped_model(), "x", 100, 30);
    let task = area(&m);
    update(&mut m, Action::Esc);
    update(&mut m, Action::Char('y'));
    update(&mut m, Action::Edit);
    let prompt = crate::render::prompt_area(m.screen, form(&m)).unwrap();
    assert_eq!((task.x, task.width), (prompt.x, prompt.width));
}

#[test]
fn enter_adds_a_line_and_ctrl_s_gives() {
    let mut m = open_with(stopped_model(), "", 100, 30);
    for a in [
        Action::Char('a'),
        Action::DialogEnter,
        Action::Char('b'),
        Action::NewLine,
        Action::Char('c'),
    ] {
        assert_eq!(update(&mut m, a), []);
    }
    assert_eq!(save(&mut m), given("a\nb\nc", RunIn::Directory));
    assert_eq!(m.dialog, None);
}

#[test]
fn enter_moves_on_from_run_and_presses_the_buttons() {
    let mut m = open_with(stopped_model(), "go", 100, 30);
    key(&mut m, plain(KeyCode::Tab));
    assert_eq!(dialog(&m).focus, GiveFocus::Run);
    assert_eq!(key(&mut m, plain(KeyCode::Enter)), []);
    assert_eq!(dialog(&m).focus, GiveFocus::Give);
    // `←→` swap the buttons.
    key(&mut m, plain(KeyCode::Right));
    assert_eq!(dialog(&m).focus, GiveFocus::Cancel);
    key(&mut m, plain(KeyCode::Left));
    assert_eq!(
        key(&mut m, plain(KeyCode::Enter)),
        given("go", RunIn::Directory)
    );
    // Cancel asks, as `esc` does.
    let mut m = open_with(stopped_model(), "go", 100, 30);
    key(&mut m, plain(KeyCode::BackTab));
    assert_eq!(dialog(&m).focus, GiveFocus::Cancel);
    key(&mut m, plain(KeyCode::Enter));
    assert!(drawn(&m).contains(QUESTION));
    key(&mut m, plain(KeyCode::Char('y')));
    assert_eq!(m.dialog, None);
}

#[test]
fn arrows_move_in_the_task_and_leave_it_downwards() {
    let mut m = open_with(stopped_model(), "one\ntwo", 100, 30);
    assert_eq!(shown(&m).cursor, (1, 3));
    key(&mut m, plain(KeyCode::Up));
    assert_eq!(shown(&m).cursor, (0, 3));
    // Nothing is above the task.
    key(&mut m, plain(KeyCode::Up));
    assert_eq!(shown(&m).cursor, (0, 3));
    assert_eq!(dialog(&m).focus, GiveFocus::Task);
    key(&mut m, plain(KeyCode::Down));
    assert_eq!(dialog(&m).focus, GiveFocus::Task);
    key(&mut m, plain(KeyCode::Down));
    assert_eq!(dialog(&m).focus, GiveFocus::Run);
    key(&mut m, plain(KeyCode::Up));
    assert_eq!(dialog(&m).focus, GiveFocus::Task);
}

/// The first cell of `label` on screen.
fn cell_of(m: &UiModel, label: &str) -> (u16, u16) {
    let text = drawn(m);
    let found = text.lines().enumerate().find_map(|(y, l)| {
        let x = l[..l.find(label)?].chars().count();
        Some((u16::try_from(x).unwrap(), u16::try_from(y).unwrap()))
    });
    found.unwrap_or_else(|| panic!("{label}\n{text}"))
}

fn click(m: &mut UiModel, label: &str) -> Vec<UiEffect> {
    let (column, row) = cell_of(m, label);
    let ev = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    on_mouse(m, ev)
}

#[test]
fn the_rows_and_the_buttons_take_clicks() {
    let mut m = open_with(stopped_model(), "go", 100, 30);
    assert_eq!(click(&mut m, "( ) new worktree"), []);
    assert_eq!(dialog(&m).run, RunIn::NewWorktree);
    assert_eq!(click(&mut m, "( ) ~/code/billing"), []);
    assert_eq!(dialog(&m).run, RunIn::Directory);
    assert_eq!(click(&mut m, "[ Cancel ]"), []);
    assert!(dialog(&m).asking);
    click(&mut m, "n keep editing");
    assert_eq!(
        click(&mut m, "[ Give work ]"),
        given("go", RunIn::Directory)
    );

    let mut m = open_with(two_free(), "go", 100, 30);
    click(&mut m, "tab to pick another");
    assert_eq!(dialog(&m).focus, GiveFocus::Pick);
}

#[test]
fn arrows_pick_an_agent_only_in_goes_to() {
    let mut m = open_with(two_free(), "one\ntwo", 100, 30);
    let first = picked(&m);
    key(&mut m, plain(KeyCode::Up));
    key(&mut m, plain(KeyCode::Down));
    assert_eq!(picked(&m), first);
    let text = drawn(&m);
    assert!(text.contains("tab to pick another"), "{text}");
    assert!(!text.contains("↑↓ pick another"), "{text}");
    key(&mut m, plain(KeyCode::Tab));
    let text = drawn(&m);
    assert!(text.contains("↑↓ pick another"), "{text}");
    assert!(!text.contains("tab to pick another"), "{text}");
    key(&mut m, plain(KeyCode::Down));
    assert_ne!(picked(&m), first);
    key(&mut m, plain(KeyCode::Up));
    assert_eq!(picked(&m), first);
}

#[test]
fn words_and_screens_move_the_cursor() {
    let mut m = open_with(stopped_model(), &numbered(40), 80, 24);
    key(&mut m, KeyEvent::new(KeyCode::Left, KeyModifiers::ALT));
    assert_eq!(shown(&m).cursor.1, 5);
    key(&mut m, plain(KeyCode::PageUp));
    assert_eq!(shown(&m).line, 40 - 18);
    key(&mut m, plain(KeyCode::PageDown));
    assert_eq!(shown(&m).line, 40);
}

#[test]
fn the_task_survives_a_change_of_state() {
    let up_to_line_3 = |m: &mut UiModel| {
        for _ in 0..7 {
            key(m, plain(KeyCode::Up));
        }
    };
    let mut m = open_with(model_in(AgentState::Working), &numbered(10), 100, 30);
    up_to_line_3(&mut m);
    let before = shown(&m);
    assert_eq!(before.line, 3);
    m.apply(Event::AgentStatusChanged {
        agent: n("billing-api"),
        status: status(AgentState::Idle, mins(0)),
    });
    assert!(matches!(dialog(&m).variant, Variant::NextTurn { .. }));
    assert_eq!(dialog(&m).task.text(), numbered(10));
    assert_eq!(shown(&m), before);

    let mut m = open_with(two_free(), &numbered(10), 100, 30);
    up_to_line_3(&mut m);
    m.apply(Event::AgentStatusChanged {
        agent: n("squad-1"),
        status: status(AgentState::Finished, mins(0)),
    });
    assert!(drawn(&m).contains("(3 of 3 free)"));
    assert_eq!(dialog(&m).task.text(), numbered(10));
    assert_eq!(shown(&m), before);
}

#[test]
fn pasting_a_page_keeps_its_lines() {
    let m = open_with(stopped_model(), "a\r\n\tb\r\nc", 100, 30);
    assert_eq!(dialog(&m).task.text(), "a\n b\nc");
}

#[test]
fn a_click_in_the_task_moves_the_cursor() {
    let press = MouseEventKind::Down(MouseButton::Left);
    let mut m = open_with(stopped_model(), "one\ntwo", 100, 30);
    key(&mut m, plain(KeyCode::Tab));
    assert_eq!(dialog(&m).focus, GiveFocus::Run);
    let at = area(&m);
    mouse(&mut m, press, at.x + 1, at.y);
    assert_eq!(dialog(&m).focus, GiveFocus::Task);
    assert_eq!(shown(&m).cursor, (0, 1));
    // The first cell of the text is where the text is drawn.
    let row = drawn(&m).lines().nth(usize::from(at.y)).unwrap().to_owned();
    let from: String = row.chars().skip(usize::from(at.x)).take(3).collect();
    assert_eq!(from, "one");
    // Beside the text, nothing moves.
    mouse(&mut m, press, 0, 0);
    assert_eq!(shown(&m).cursor, (0, 1));
}

#[test]
fn the_wheel_scrolls_a_long_task() {
    let mut m = open_with(stopped_model(), &numbered(60), 80, 24);
    assert_eq!(shown(&m).rows[0], "line 43");
    mouse(&mut m, MouseEventKind::ScrollUp, 40, 10);
    assert_eq!(shown(&m).rows[0], "line 40");
    mouse(&mut m, MouseEventKind::ScrollDown, 40, 10);
    assert_eq!(shown(&m).rows[0], "line 43");
}

#[test]
fn a_task_that_did_not_go_keeps_its_note_until_it_changes() {
    let mut m = open_with(stopped_model(), "x", 100, 30);
    if let Some(Dialog::GiveWork(g)) = &mut m.dialog {
        g.note = Some("not taken".into());
    }
    key(&mut m, plain(KeyCode::Up));
    assert_eq!(dialog(&m).note.as_deref(), Some("not taken"));
    type_text(&mut m, "y");
    assert_eq!(dialog(&m).note, None);
}

#[test]
fn give_work_at_every_size() {
    let press = MouseEventKind::Down(MouseButton::Left);
    for start in [stopped_model(), two_free(), model_in(AgentState::Working)] {
        for w in 1..=100 {
            for h in 1..=30 {
                let mut m = open_with(start.clone(), "a long 漢字 word\n\n", w, h);
                for k in [KeyCode::Up, KeyCode::PageDown] {
                    key(&mut m, plain(k));
                }
                mouse(&mut m, press, w / 2, h / 2);
                drawn(&m);
            }
        }
    }
}

const QUESTION: &str = "Discard your changes?  y discard · n keep editing";

#[test]
fn esc_asks_before_dropping_a_task() {
    for start in [stopped_model(), two_free(), model_in(AgentState::Working)] {
        let mut m = open_with(start, &numbered(30), 80, 24);
        let before = dialog(&m).task.clone();
        key(&mut m, plain(KeyCode::Esc));
        let text = drawn(&m);
        assert!(text.contains(QUESTION), "{text}");
        // Nothing but an answer does anything, and a second `esc` keeps the task.
        for k in [KeyCode::Enter, KeyCode::Tab, KeyCode::Char('x')] {
            assert_eq!(key(&mut m, plain(k)), []);
        }
        paste(&mut m, "pasted");
        let at = area(&m);
        mouse(&mut m, MouseEventKind::Down(MouseButton::Left), at.x, at.y);
        mouse(&mut m, MouseEventKind::ScrollUp, at.x, at.y);
        assert_eq!(dialog(&m).task, before);
        key(&mut m, plain(KeyCode::Esc));
        assert!(!drawn(&m).contains(QUESTION));
        key(&mut m, plain(KeyCode::Esc));
        key(&mut m, plain(KeyCode::Char('n')));
        assert_eq!(dialog(&m).task, before);
        key(&mut m, plain(KeyCode::Esc));
        key(&mut m, plain(KeyCode::Char('y')));
        assert_eq!(m.dialog, None);
    }
}

#[test]
fn a_click_answers_the_question() {
    for (label, closes) in [("n keep editing", false), ("y discard", true)] {
        let mut m = open_with(stopped_model(), "x", 80, 24);
        key(&mut m, plain(KeyCode::Esc));
        assert_eq!(click(&mut m, label), []);
        assert_eq!(m.dialog.is_none(), closes, "{label}");
        assert!(!drawn(&m).contains(QUESTION));
    }
}

#[test]
fn esc_closes_at_once_with_nothing_to_lose() {
    for task in ["", "  \n"] {
        let mut m = open_with(stopped_model(), task, 80, 24);
        key(&mut m, plain(KeyCode::Esc));
        assert_eq!(m.dialog, None, "{task:?}");
    }
    // A role's task that is already with the engine.
    let mut m = open_with(two_free(), "go", 80, 24);
    assert_eq!(save(&mut m).len(), 1);
    key(&mut m, plain(KeyCode::Esc));
    assert_eq!(m.dialog, None);
}

#[test]
fn the_question_survives_a_change_in_the_roles_agents() {
    let mut m = open_with(two_free(), "go", 80, 24);
    key(&mut m, plain(KeyCode::Esc));
    m.apply(Event::AgentStatusChanged {
        agent: n("squad-1"),
        status: status(AgentState::Finished, mins(0)),
    });
    assert!(drawn(&m).contains(QUESTION));
}
