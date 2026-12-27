//! The one select control of the forms (UI §4.4.1): the same keys and clicks on every setting
//! picked from a list.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use duohive_core::colour::TeamColour;
use ratatui::layout::Rect;

use super::*;
use crate::forms::DropRow;

const AGENT: [FieldId; 5] = [
    FieldId::Cli,
    FieldId::Model,
    FieldId::Effort,
    FieldId::Worktrees,
    FieldId::Goal,
];

fn agent_form() -> (Form, Org) {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    f.set_models(&claude_lists());
    (f, org)
}

fn team_form() -> (Form, Org) {
    let org = org();
    let mut f = Form::new_team(&org, &dirs(), Path::new(HOME));
    f.set_models(&claude_lists());
    (f, org)
}

fn on_screen(f: Form, w: u16, h: u16) -> UiModel {
    let mut m = model();
    m.screen = Rect::new(0, 0, w, h);
    m.dialog = Some(Dialog::Form(Box::new(f)));
    m
}

/// What the closed control shows.
fn value(f: &Form, id: FieldId) -> String {
    let field = f.field(id).unwrap();
    match &field.kind {
        FieldKind::Choice(_) => field.choice().to_owned(),
        _ if field.content().is_empty() => field.placeholder.clone().unwrap(),
        _ => field.content().to_owned(),
    }
}

fn labels(f: &Form, id: FieldId) -> Vec<String> {
    let rows = f.field(id).unwrap().drop_rows();
    rows.iter().map(DropRow::label).collect()
}

fn highlighted(f: &Form, id: FieldId) -> String {
    labels(f, id)[f.field(id).unwrap().drop.cursor].clone()
}

fn is_open(f: &Form, id: FieldId) -> bool {
    f.field(id).unwrap().drop.open
}

fn click(m: &mut UiModel, text: &str) {
    let screen = screen_text_at(m, m.screen.width, m.screen.height);
    let (y, x) = screen
        .lines()
        .enumerate()
        .find_map(|(y, l)| l.find(text).map(|at| (y, l[..at].chars().count())))
        .unwrap_or_else(|| panic!("no {text}\n{screen}"));
    let at = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: u16::try_from(x).unwrap(),
        row: u16::try_from(y).unwrap(),
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(crate::input::mouse::on_mouse(m, at), []);
}

#[test]
fn every_select_steps_with_left_and_right_and_wraps() {
    for id in AGENT {
        let (mut f, org) = agent_form();
        f.focus_field(id);
        let all = labels(&f, id);
        let start = value(&f, id);
        assert_eq!(all[0], start, "{id:?}");
        for want in all.iter().skip(1).chain(&all[..1]) {
            press(&mut f, &org, Action::Right);
            assert_eq!(&value(&f, id), want, "{id:?}");
        }
        press(&mut f, &org, Action::Left);
        assert_eq!(&value(&f, id), all.last().unwrap(), "{id:?}");
        assert!(f.focused_is(id) && !is_open(&f, id));
    }
}

#[test]
fn enter_opens_every_select_on_its_value_and_takes_the_highlight() {
    for id in AGENT {
        let (mut f, org) = agent_form();
        f.focus_field(id);
        press(&mut f, &org, Action::Right);
        let now = value(&f, id);
        press(&mut f, &org, Action::DialogEnter);
        assert!(is_open(&f, id), "{id:?}");
        assert_eq!(highlighted(&f, id), now, "{id:?}");
        press(&mut f, &org, Action::Up);
        assert_eq!(value(&f, id), now, "moving takes nothing");
        let want = highlighted(&f, id);
        press(&mut f, &org, Action::DialogEnter);
        assert!(!is_open(&f, id));
        assert!(f.focused_is(id));
        assert_eq!(value(&f, id), want, "{id:?}");
    }
}

#[test]
fn esc_closes_the_list_and_tab_leaves_it_without_choosing() {
    for id in AGENT {
        for key in [Action::Esc, Action::Tab] {
            let (mut f, org) = agent_form();
            f.focus_field(id);
            let was = value(&f, id);
            press(&mut f, &org, Action::DialogEnter);
            press(&mut f, &org, Action::Down);
            assert_eq!(press(&mut f, &org, key), FormOutcome::Continue);
            assert!(!is_open(&f, id));
            assert_eq!(value(&f, id), was, "{id:?}");
            assert_eq!(f.focused_is(id), key == Action::Esc, "{id:?} {key:?}");
        }
    }
}

#[test]
fn up_and_down_leave_a_closed_select() {
    let (mut f, org) = agent_form();
    f.focus_field(FieldId::Model);
    press(&mut f, &org, Action::Down);
    assert!(f.focused_is(FieldId::Effort));
    press(&mut f, &org, Action::Up);
    press(&mut f, &org, Action::Up);
    assert!(f.focused_is(FieldId::Directory));
}

#[test]
fn a_click_opens_a_select_and_a_click_on_a_row_takes_it() {
    let (f, _) = team_form();
    let mut m = on_screen(f, 80, 24);
    click(&mut m, "slate");
    assert!(is_open(form(&m), FieldId::Colour));
    click(&mut m, "clay");
    assert!(!is_open(form(&m), FieldId::Colour));
    assert_eq!(form(&m).colour_value(), Some(TeamColour::Clay));
}

#[test]
fn a_click_on_cancel_closes_the_form_with_a_list_open() {
    let (mut f, org) = team_form();
    f.focus_field(FieldId::Cli);
    press(&mut f, &org, Action::DialogEnter);
    let mut m = on_screen(f, 100, 30);
    click(&mut m, "[ Cancel ]");
    assert!(m.dialog.is_none());
}

/// All eight show at once, each in its own hue; the highlight keeps `fg` on its wash and has
/// the hue in its bar, as a selected row of the Org pane.
#[test]
fn the_colour_list_shows_every_hue() {
    let (mut f, org) = team_form();
    f.focus_field(FieldId::Colour);
    press(&mut f, &org, Action::DialogEnter);
    let m = on_screen(f, 80, 24);
    let buf = render_buffer(&m, &ctx(), 80, 24);
    let p = crate::theme::Palette::dark();
    let lines = crate::fixtures::lines_of(&buf);
    let field = lines.iter().position(|l| l.contains("Colour")).unwrap();
    for (i, c) in TeamColour::ALL.iter().enumerate() {
        let y = field + 2 + i;
        let at = lines[y]
            .find(c.name())
            .unwrap_or_else(|| panic!("no {} in {}", c.name(), lines[y]));
        let x = u16::try_from(lines[y][..at].chars().count()).unwrap();
        let y = u16::try_from(y).unwrap();
        let here = *c == TeamColour::Slate;
        assert_eq!(
            buf[(x, y)].fg,
            if here { p.fg } else { p.hue(*c) },
            "{}",
            c.name()
        );
        if here {
            assert_eq!(buf[(x - 1, y)].symbol(), "▌");
            assert_eq!(buf[(x - 1, y)].fg, p.hue(*c));
        }
    }
}

#[test]
fn a_value_that_cant_be_picked_shows_why_and_isnt_taken() {
    let org = org();
    let mut f = Form::new_agent(&org, &backend(), &dirs(), Path::new(HOME));
    f.focus_field(FieldId::Directory);
    typed(&mut f, &org, "~/notes");
    f.focus_field(FieldId::Worktrees);
    press(&mut f, &org, Action::DialogEnter);
    press(&mut f, &org, Action::Down);
    assert_eq!(highlighted(&f, FieldId::Worktrees), "on");
    press(&mut f, &org, Action::DialogEnter);
    assert!(is_open(&f, FieldId::Worktrees), "still open");
    assert_eq!(value(&f, FieldId::Worktrees), "inherit: off");
    let screen = screen_text(&on_screen(f, 100, 30));
    assert!(screen.contains("on   needs a git repo"), "{screen}");
}

#[test]
fn an_open_list_shows_every_model_until_you_type() {
    let (mut f, org) = agent_form();
    f.focus_field(FieldId::Model);
    typed(&mut f, &org, "op");
    assert!(is_open(&f, FieldId::Model), "typing opens the list");
    assert_eq!(highlighted(&f, FieldId::Model), "opus", "the first match");
    press(&mut f, &org, Action::DialogEnter);
    assert_eq!(value(&f, FieldId::Model), "opus");
    press(&mut f, &org, Action::DialogEnter);
    let all = ["inherit: sonnet", "sonnet", "opus", "haiku"];
    assert_eq!(labels(&f, FieldId::Model), all);
    // Typing starts over; backspace edits what is there.
    typed(&mut f, &org, "ha");
    assert_eq!(text(&f, FieldId::Model), "ha");
    press(&mut f, &org, Action::Esc);
    assert_eq!(text(&f, FieldId::Model), "opus");
    press(&mut f, &org, Action::Backspace);
    assert_eq!(text(&f, FieldId::Model), "opu");
}

#[test]
fn an_exact_name_is_highlighted_before_a_longer_match() {
    let (mut f, org) = agent_form();
    f.focus_field(FieldId::Effort);
    // `xhigh` holds `high` too.
    typed(&mut f, &org, "high");
    assert_eq!(highlighted(&f, FieldId::Effort), "high");
    let list = ModelList {
        models: vec!["a/one-fast".to_owned(), "a/one".to_owned()],
        ..ModelList::default()
    };
    f.set_models(&Models::from([(CliKind::Claude, Ok(list))]));
    f.focus_field(FieldId::Model);
    typed(&mut f, &org, "a/one");
    assert_eq!(highlighted(&f, FieldId::Model), "a/one");
}

#[test]
fn tab_keeps_a_typed_model_and_a_paste_replaces_the_old_one() {
    let (mut f, org) = agent_form();
    f.focus_field(FieldId::Model);
    typed(&mut f, &org, "claude-x");
    press(&mut f, &org, Action::Tab);
    assert_eq!(text(&f, FieldId::Model), "claude-x");
    assert!(f.focused_is(FieldId::Effort));
    press(&mut f, &org, Action::BackTab);
    f.paste("claude-y\n", &org);
    assert_eq!(text(&f, FieldId::Model).trim(), "claude-y");
    f.paste("\u{7}", &org);
    assert_eq!(text(&f, FieldId::Model).trim(), "claude-y");
}

/// Stepping past a typed name can come back to it.
#[test]
fn a_typed_model_is_not_lost_by_stepping() {
    let (mut f, org) = agent_form();
    f.focus_field(FieldId::Model);
    typed(&mut f, &org, "claude-x");
    press(&mut f, &org, Action::DialogEnter);
    press(&mut f, &org, Action::Right);
    assert_eq!(value(&f, FieldId::Model), "inherit: sonnet");
    press(&mut f, &org, Action::Left);
    assert_eq!(value(&f, FieldId::Model), "claude-x");
}

#[test]
fn a_list_that_arrives_while_open_keeps_the_value_highlighted() {
    let (mut f, org) = agent_form();
    f.focus_field(FieldId::Model);
    press(&mut f, &org, Action::Right);
    press(&mut f, &org, Action::Right);
    f.set_models(&Models::new());
    press(&mut f, &org, Action::DialogEnter);
    f.set_models(&claude_lists());
    assert_eq!(highlighted(&f, FieldId::Model), "opus");
}

/// In the smallest window every list has room under its field.
#[test]
fn every_list_shows_its_highlight_at_80x24() {
    let (org, d, h) = (org(), dirs(), Path::new(HOME));
    for f in [
        edit_billing(&org, &running()),
        Form::new_role(&org, None, &d, h),
        Form::new_team(&org, &d, h),
        Form::edit_org(&org, &running()),
    ] {
        for i in 0..f.fields.len() {
            let mut f = f.clone();
            f.set_models(&claude_lists());
            let (id, title) = (f.fields[i].id, f.title.clone());
            if !f.fields[i].is_select() {
                continue;
            }
            f.focus = i;
            press(&mut f, &org, Action::DialogEnter);
            let row = format!("▌{}", highlighted(&f, id));
            let screen = screen_text_at(&on_screen(f, 80, 24), 80, 24);
            assert!(screen.contains(&row), "{title} {id:?}\n{screen}");
            assert!(
                screen.contains("enter choose · esc close"),
                "{title} {id:?}\n{screen}"
            );
        }
    }
}

#[test]
fn the_hint_names_the_keys_of_a_select() {
    let (mut f, org) = agent_form();
    let hint = "←→ change · enter list · ctrl+s save";
    f.focus_field(FieldId::Name);
    assert!(!screen_text(&on_screen(f.clone(), 100, 30)).contains(hint));
    for id in AGENT {
        f.focus_field(id);
        let screen = screen_text(&on_screen(f.clone(), 100, 30));
        assert_eq!(screen.matches(hint).count(), 2, "{id:?}\n{screen}");
        // An open list has its own hint, and the form's would be wrong.
        let mut f = f.clone();
        press(&mut f, &org, Action::DialogEnter);
        let screen = screen_text(&on_screen(f, 100, 30));
        assert!(!screen.contains(hint), "{id:?}\n{screen}");
    }
}

#[test]
fn select_snapshots() {
    let (mut colour, org) = team_form();
    colour.focus_field(FieldId::Colour);
    press(&mut colour, &org, Action::DialogEnter);
    let (mut goal, org) = agent_form();
    goal.focus_field(FieldId::Goal);
    press(&mut goal, &org, Action::DialogEnter);
    for (name, f) in [("colour", colour), ("use_as", goal)] {
        for (w, h) in [(80, 24), (100, 30)] {
            let m = on_screen(f.clone(), w, h);
            insta::assert_snapshot!(format!("select_{name}_{w}x{h}"), screen_text_at(&m, w, h));
        }
    }
}
