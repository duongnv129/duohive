//! The Role prompt of Agent Squad's step, written in its text box (UI §4.3, §4.4.3).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use duohive_core::command::Command;
use duohive_core::templates::{STARTER_PROMPTS, TemplateInput};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::{Position, Rect};

use super::tests::{at, click, focused_at, model, press, text, type_text, wiz};
use super::{ROLE_PROMPT, Step, TemplateChoice};
use crate::fixtures::{ctx, render_lines};
use crate::forms::LineEdit;
use crate::input::mouse::on_mouse;
use crate::input::{UiEffect, map_key, paste, update};
use crate::model::{Dialog, UiModel};
use crate::render::render;

/// Step 3 of Agent Squad with the Role prompt focused, the cursor at its end.
fn on_prompt() -> UiModel {
    let mut w = at(TemplateChoice::AgentSquad);
    w.squad.directory = LineEdit::new("~/code/app");
    w.focus = ROLE_PROMPT;
    let mut m = model(w);
    m.screen = Rect::new(0, 0, 120, 40);
    m
}

fn chord(m: &mut UiModel, code: KeyCode, mods: KeyModifiers) -> Vec<UiEffect> {
    map_key(m, KeyEvent::new(code, mods)).map_or_else(Vec::new, |a| update(m, a))
}

fn ctrl_s(m: &mut UiModel) -> Vec<UiEffect> {
    chord(m, KeyCode::Char('s'), KeyModifiers::CONTROL)
}

fn prompt(m: &UiModel) -> &str {
    wiz(m).squad.prompt.text()
}

/// The cell `needle` starts at on `m`'s screen.
fn cell_of(m: &UiModel, needle: &str) -> Position {
    let rows = render_lines(m, &ctx(), m.screen.width, m.screen.height);
    let found = rows.iter().zip(0..).find_map(|(r, y)| {
        let before = &r[..r.find(needle)?];
        Some(Position::new(
            u16::try_from(before.chars().count()).unwrap(),
            y,
        ))
    });
    found.unwrap_or_else(|| panic!("{needle:?} not shown\n{}", rows.join("\n")))
}

fn mouse(m: &mut UiModel, kind: MouseEventKind, at: Position) {
    let ev = MouseEvent {
        kind,
        column: at.x,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(on_mouse(m, ev), []);
}

const LEFT: MouseEventKind = MouseEventKind::Down(MouseButton::Left);

fn sent_prompt(effects: &[UiEffect]) -> Option<&str> {
    match effects {
        [
            UiEffect::Send(Command::CreateOrg {
                template: TemplateInput::AgentSquad(squad),
                ..
            }),
        ] => squad.prompt.as_deref(),
        other => panic!("{other:?}"),
    }
}

fn long() -> String {
    let lines: Vec<String> = (1..=40).map(|i| format!("rule {i}.")).collect();
    lines.join("\n")
}

#[test]
fn the_role_prompt_is_written_in_the_step() {
    let mut m = on_prompt();
    press(&mut m, KeyCode::Enter);
    type_text(&mut m, "Ask first.");
    let want = format!("{}\nAsk first.", STARTER_PROMPTS[0].1);
    assert_eq!(prompt(&m), want);
    assert_eq!((wiz(&m).step, wiz(&m).focus), (Step::Form, ROLE_PROMPT));
    let screen = text(&m);
    for shown in [
        "step 3 of 3",
        "▌┌─ Role prompt ─",
        "│ Ask first. ",
        "line 2 of 2",
        "enter new line · tab ",
    ] {
        assert!(screen.contains(shown), "{shown}\n{screen}");
    }
    // `tab` moves on: past Back to Create org.
    press(&mut m, KeyCode::Tab);
    press(&mut m, KeyCode::Tab);
    let sent = press(&mut m, KeyCode::Enter);
    assert_eq!(sent_prompt(&sent), Some(want.as_str()));
}

#[test]
fn paste_and_the_new_line_keys_keep_their_lines() {
    let mut m = on_prompt();
    paste(&mut m, "\r\nb");
    chord(&mut m, KeyCode::Enter, KeyModifiers::SHIFT);
    chord(&mut m, KeyCode::Enter, KeyModifiers::ALT);
    assert_eq!(prompt(&m), format!("{}\nb\n\n", STARTER_PROMPTS[0].1));
}

#[test]
fn ctrl_s_creates_the_org() {
    let mut m = on_prompt();
    type_text(&mut m, " Really.");
    let want = format!("{} Really.", STARTER_PROMPTS[0].1);
    assert_eq!(sent_prompt(&ctrl_s(&mut m)), Some(want.as_str()));
    // Not while a field is wrong.
    let mut m = on_prompt();
    m.wizard.as_mut().unwrap().squad.size = LineEdit::new("0");
    assert_eq!(ctrl_s(&mut m), []);
    // In replace mode it asks first, as `Replace org` does.
    let mut m = on_prompt();
    m.wizard.as_mut().unwrap().replace = true;
    assert_eq!(ctrl_s(&mut m), []);
    assert!(matches!(m.dialog, Some(Dialog::Confirm(_))));
}

#[test]
fn arrows_leave_the_prompt_at_its_ends() {
    let mut m = on_prompt();
    // Narrow enough for the starter prompt to take two rows.
    m.screen = Rect::new(0, 0, 80, 24);
    press(&mut m, KeyCode::Up);
    assert_eq!(wiz(&m).focus, ROLE_PROMPT);
    press(&mut m, KeyCode::Up);
    assert_eq!(wiz(&m).focus, ROLE_PROMPT - 1);
    press(&mut m, KeyCode::Down);
    press(&mut m, KeyCode::Down);
    assert_eq!(wiz(&m).focus, ROLE_PROMPT);
    press(&mut m, KeyCode::Down);
    assert_eq!(wiz(&m).focus, ROLE_PROMPT + 1);
}

#[test]
fn esc_goes_back_and_keeps_the_text() {
    let mut m = on_prompt();
    type_text(&mut m, " x");
    let want = format!("{} x", STARTER_PROMPTS[0].1);
    press(&mut m, KeyCode::Esc);
    assert_eq!(wiz(&m).step, Step::Template);
    assert!(!wiz(&m).ask_quit);
    press(&mut m, KeyCode::Enter);
    assert_eq!(wiz(&m).step, Step::Form);
    assert_eq!(prompt(&m), want);
}

#[test]
fn q_and_ctrl_c_in_the_prompt_do_not_quit() {
    let mut m = on_prompt();
    assert_eq!(press(&mut m, KeyCode::Char('q')), []);
    assert_eq!(chord(&mut m, KeyCode::Char('c'), KeyModifiers::CONTROL), []);
    assert!(prompt(&m).ends_with('q'));
    assert!(!wiz(&m).ask_quit);
}

#[test]
fn a_click_puts_the_cursor_in_the_text_from_any_field() {
    for focus in 0..=7 {
        let mut m = focused_at(TemplateChoice::AgentSquad, focus);
        m.screen = Rect::new(0, 0, 120, 40);
        let at = cell_of(&m, "are a careful");
        mouse(&mut m, LEFT, at);
        assert_eq!(wiz(&m).focus, ROLE_PROMPT, "from {focus}");
        type_text(&mut m, "X");
        assert!(prompt(&m).starts_with("You Xare a careful"), "from {focus}");
    }
}

#[test]
fn a_click_on_the_border_leaves_the_typed_path_alone() {
    let mut m = focused_at(TemplateChoice::AgentSquad, 1);
    type_text(&mut m, "~/code/a");
    assert!(wiz(&m).suggest.open);
    click(&mut m, "┘  │");
    assert_eq!(wiz(&m).focus, ROLE_PROMPT);
    assert!(!wiz(&m).suggest.open);
    assert_eq!(wiz(&m).squad.directory.text(), "~/code/a");
}

#[test]
fn a_long_prompt_fits_a_small_window_and_the_wheel_scrolls_it() {
    let mut m = on_prompt();
    m.screen = Rect::new(0, 0, 80, 24);
    m.wizard.as_mut().unwrap().squad.prompt = crate::text_editor::TextEditor::new(&long());
    let screen = |m: &UiModel| render_lines(m, &ctx(), 80, 24).join("\n");
    let s = screen(&m);
    for shown in [
        "Agents ",
        "[ Create org ]",
        "rule 40.",
        "rule 29.",
        "line 40 of 40",
    ] {
        assert!(s.contains(shown), "{shown}\n{s}");
    }
    assert!(!s.contains("rule 28."), "{s}");
    let at = cell_of(&m, "rule 35.");
    mouse(&mut m, MouseEventKind::ScrollUp, at);
    assert!(screen(&m).contains("rule 26."));
    // Elsewhere it shows its start and counts the rest, and the wheel leaves it alone.
    press(&mut m, KeyCode::Tab);
    let s = screen(&m);
    assert!(s.contains("rule 1. ") && s.contains("… +28 lines"), "{s}");
    mouse(&mut m, MouseEventKind::ScrollDown, at);
    assert_eq!(screen(&m), s);
}

#[test]
fn a_refused_org_keeps_the_buttons_in_the_frame() {
    let mut m = on_prompt();
    m.wizard.as_mut().unwrap().write_error = Some("disk full".to_owned());
    let rows = render_lines(&m, &ctx(), 80, 24);
    let at = |s: &str| {
        rows.iter()
            .position(|r| r.contains(s))
            .unwrap_or_else(|| panic!("{s}\n{}", rows.join("\n")))
    };
    assert!(at("└─") < at("✕ disk full"), "the box ends first");
    assert!(rows[at("[ Create org ]") + 1].contains("└──"));
}

#[test]
fn the_step_draws_at_every_size() {
    for focus in [0, ROLE_PROMPT, ROLE_PROMPT + 1] {
        let mut m = on_prompt();
        let w = m.wizard.as_mut().unwrap();
        w.focus = focus;
        w.squad.prompt = crate::text_editor::TextEditor::new(&long());
        for (cols, rows) in (1..=100)
            .step_by(3)
            .flat_map(|c| (1..=30).map(move |r| (c, r)))
        {
            m.screen = Rect::new(0, 0, cols, rows);
            let mut t = Terminal::new(TestBackend::new(cols, rows)).unwrap();
            t.draw(|f| render(f, &m, &ctx())).unwrap();
            press(&mut m, KeyCode::Char('x'));
            press(&mut m, KeyCode::Backspace);
        }
    }
}

/// `template`'s step 3 on a screen of this size, the folder typed in where it has one.
fn step_at(mut w: super::FirstRun, width: u16, height: u16) -> UiModel {
    w.squad.directory = LineEdit::new("~/code/app");
    let mut m = model(w);
    m.screen = Rect::new(0, 0, width, height);
    m
}

/// The first cell and the width of the step's box.
fn frame(m: &UiModel) -> (usize, usize) {
    let rows = render_lines(m, &ctx(), m.screen.width, m.screen.height);
    let row = rows.iter().find(|r| r.contains("· step ")).unwrap();
    let title = row[..row.find("· step ").unwrap()].rfind('┌').unwrap();
    let w = row[title..].chars().take_while(|c| *c != '┐').count() + 1;
    (row[..title].chars().count(), w)
}

#[test]
fn the_squad_step_follows_the_window() {
    for (w, h, want) in [(80, 24, 76), (100, 30, 96), (265, 51, 120)] {
        let m = step_at(at(TemplateChoice::AgentSquad), w, h);
        assert_eq!(frame(&m), ((usize::from(w) - want) / 2, want), "{w}x{h}");
    }
    let mut others = vec![
        at(TemplateChoice::ProductTeam),
        at(TemplateChoice::EngineeringOrg),
        at(TemplateChoice::Blank),
    ];
    // Agent Squad is chosen on these too, but only its own step is a form with a prompt.
    for step in [Step::You, Step::Template] {
        let mut w = at(TemplateChoice::AgentSquad);
        w.step = step;
        others.push(w);
    }
    for w in others {
        assert_eq!(frame(&step_at(w, 265, 51)).1, 72);
    }
}

#[test]
fn the_squad_directory_grows() {
    let cells = |label: &str| {
        let m = step_at(at(TemplateChoice::AgentSquad), 124, 40);
        let rows = render_lines(&m, &ctx(), 124, 40);
        let row = rows.iter().find(|r| r.contains(label)).unwrap().clone();
        let from = &row[row.find(label).unwrap()..];
        let inside = from.split_once('[').unwrap().1.split_once(']').unwrap();
        (inside.0.chars().count(), inside.1.to_owned())
    };
    assert_eq!(cells(" Agents ").0, 28);
    let (directory, note) = cells(" Directory ");
    assert_eq!(directory, 28 + 48);
    assert!(note.starts_with(" ✓ git repo"), "{note}");
}

#[test]
fn the_folder_popup_stays_under_its_field() {
    let mut m = focused_at(TemplateChoice::AgentSquad, 1);
    m.screen = Rect::new(0, 0, 265, 51);
    type_text(&mut m, "~/code/");
    assert!(wiz(&m).suggest.open);
    let field = cell_of(&m, "[~/code/");
    let rows = render_lines(&m, &ctx(), 265, 51);
    let under: Vec<char> = rows[usize::from(field.y) + 1].chars().collect();
    let left = usize::from(field.x);
    assert_eq!(under[left], '┌', "{}", rows.join("\n"));
    let right = left + under[left..].iter().position(|c| *c == '┐').unwrap();
    let (x, w) = frame(&m);
    assert!(right < x + w - 1, "past the step's border");
    assert!(rows[usize::from(field.y) + 2].contains("▌~/code/app"));
}

#[test]
fn a_click_in_the_wide_role_prompt_lands() {
    let line: String = ('a'..='z').cycle().take(110).collect();
    let mut w = at(TemplateChoice::AgentSquad);
    w.focus = ROLE_PROMPT;
    w.squad.prompt = crate::text_editor::TextEditor::new(&line);
    let mut m = step_at(w, 265, 51);
    let start = cell_of(&m, &line);
    mouse(&mut m, LEFT, Position::new(start.x + 89, start.y));
    type_text(&mut m, "X");
    let mut want = line;
    want.insert(89, 'X');
    assert_eq!(prompt(&m), want);
}
