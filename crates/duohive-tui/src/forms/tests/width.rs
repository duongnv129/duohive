//! A form is as wide as the window allows, up to 120 columns (UI §4.4.1).

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use super::*;
use crate::input::mouse::on_mouse;
use crate::render::prompt_area;

/// Every form with a prompt.
fn all_forms() -> Vec<Form> {
    let (org, dirs, home) = (org(), dirs(), Path::new(HOME));
    vec![
        Form::edit_org(&org, &stopped()),
        Form::edit_team(&org, &nn("Payments"), &dirs, home),
        Form::new_role(&org, Some(&nn("Payments")), &dirs, home),
        Form::edit_role(&org, &backend(), &dirs, home),
        edit_billing(&org, &stopped()),
    ]
}

fn open(mut f: Form, w: u16, h: u16) -> UiModel {
    let mut m = model();
    m.screen = Rect::new(0, 0, w, h);
    f.screen = m.screen;
    m.dialog = Some(Dialog::Form(Box::new(f)));
    m
}

fn drawn(m: &UiModel) -> Vec<String> {
    let buf = render_buffer(m, &ctx(), m.screen.width, m.screen.height);
    rows(&buf, 0, m.screen.width)
}

/// The first cell and the width of the box titled `title`.
fn frame(m: &UiModel, title: &str) -> (usize, usize) {
    let head = format!("┌─ {title}");
    let rows = drawn(m);
    let line = rows
        .iter()
        .find(|l| l.contains(&head))
        .unwrap_or_else(|| panic!("no {head}\n{}", rows.join("\n")));
    let (before, from) = line.split_at(line.find(&head).unwrap());
    let w = from.chars().take_while(|c| *c != '┐').count() + 1;
    (before.chars().count(), w)
}

fn form_frame(m: &UiModel) -> (usize, usize) {
    frame(m, &form(m).title)
}

/// The rows of the open form, borders included.
fn height(m: &UiModel) -> usize {
    let (x, _) = form_frame(m);
    let edge: Vec<char> = drawn(m)
        .iter()
        .map(|r| r.chars().nth(x).unwrap_or(' '))
        .collect();
    let top = drawn(m)
        .iter()
        .position(|r| r.contains(&format!("┌─ {}", form(m).title)))
        .unwrap();
    edge[top..].iter().position(|c| *c == '└').unwrap() + 1
}

/// Cells of text the control on `label`'s row holds.
fn control(m: &UiModel, label: &str) -> usize {
    let rows = drawn(m);
    let at = format!(" {label} ");
    let line = rows.iter().find(|l| l.contains(&at)).unwrap();
    let from = &line[line.find(&at).unwrap()..];
    let inside = from.split_once("[ ").unwrap().1.split_once(" ]").unwrap().0;
    inside.chars().count()
}

#[test]
fn forms_follow_the_window() {
    for (w, h, want) in [(80, 24, 76), (100, 30, 96), (124, 40, 120), (265, 51, 120)] {
        let at = ((usize::from(w) - want) / 2, want);
        for f in all_forms() {
            let title = f.title.clone();
            assert_eq!(form_frame(&open(f, w, h)), at, "{title} at {w}x{h}");
        }
        let mut m = model();
        m.agents.insert(n("billing-api"), stopped());
        m.screen = Rect::new(0, 0, w, h);
        update(&mut m, Action::GiveWork);
        assert_eq!(frame(&m, "Give work"), at, "Give work at {w}x{h}");
    }
}

#[test]
fn typing_never_changes_the_width() {
    let mut f = edit_billing(&org(), &stopped());
    set_prompt(&mut f, "");
    let mut m = open(f, 265, 51);
    let before = form_frame(&m);
    paste(&mut m, &"word ".repeat(400));
    assert!(text(form(&m), FieldId::Prompt).len() >= 2_000);
    assert_eq!(form_frame(&m), before);
}

#[test]
fn a_long_prompt_makes_a_shorter_form() {
    let tall = |w| {
        let mut f = Form::edit_team(&org(), &nn("Payments"), &dirs(), Path::new(HOME));
        set_prompt(&mut f, &"twelve chars ".repeat(70));
        height(&open(f, w, 51))
    };
    assert!(tall(124) + 3 <= tall(84), "{} {}", tall(124), tall(84));
}

#[test]
fn directory_and_flags_take_the_extra_width() {
    let at = |w| open(edit_billing(&org(), &stopped()), w, 40);
    let (narrow, wide) = (at(84), at(124));
    let sizes = |m: &UiModel| ["Name", "Directory", "Flags"].map(|l| control(m, l));
    assert_eq!(sizes(&narrow), [20, 28, 30]);
    assert_eq!(sizes(&wide), [20, 28 + 40, 30 + 40]);
    let effort = |m: &UiModel| {
        let rows = drawn(m);
        let line = rows
            .iter()
            .find(|l| l.contains(" Effort "))
            .unwrap()
            .clone();
        line[..line.find("Effort").unwrap()].chars().count() - form_frame(m).0
    };
    assert_eq!(effort(&narrow), effort(&wide));
}

#[test]
fn a_long_directory_keeps_its_note_inside() {
    let path = format!("~/code/{}", "d".repeat(53));
    let full = PathBuf::from(path.replace('~', HOME));
    let dirs = FakeDirs::new(HashMap::from([(full, DirStatus::GitRepo)]));
    let mut org = org();
    org.teams[0].roles[0].agents[1].fields.directory = Some(path.clone());
    let f = Form::edit_agent(
        &org,
        &n("billing-api"),
        &stopped(),
        false,
        &dirs,
        Path::new(HOME),
    );
    let m = open(f, 124, 40);
    let rows = drawn(&m);
    let line = rows.iter().find(|l| l.contains(&path)).expect("in full");
    let after = line.split_once(&path).unwrap().1;
    assert!(after.contains("]  ✓ git repo"), "{line}");
    assert!(
        after.split_once("git repo").unwrap().1.contains('│'),
        "{line}"
    );
}

/// A prompt of 110 different-enough cells on one row: `a` to `z`, over and over.
fn alphabet() -> String {
    ('a'..='z').cycle().take(110).collect()
}

#[test]
fn a_resize_keeps_the_cursor_in_the_text() {
    let mut f = edit_billing(&org(), &stopped());
    set_prompt(&mut f, &alphabet());
    let mut m = open(f, 265, 51);
    update(&mut m, Action::Home);
    for _ in 0..95 {
        update(&mut m, Action::Right);
    }
    m.screen = Rect::new(0, 0, 100, 30);
    form_mut(&mut m).screen = m.screen;
    update(&mut m, Action::Char('X'));
    let mut want = alphabet();
    want.insert(95, 'X');
    assert_eq!(text(form(&m), FieldId::Prompt), want);
}

#[test]
fn a_click_past_column_80_lands_on_its_character() {
    let mut f = edit_billing(&org(), &stopped());
    set_prompt(&mut f, &alphabet());
    let mut m = open(f, 265, 51);
    let area = prompt_area(m.screen, form(&m)).unwrap();
    assert_eq!(area.width, 110);
    let down = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.x + 89,
        row: area.y,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(on_mouse(&mut m, down), []);
    update(&mut m, Action::Char('X'));
    let mut want = alphabet();
    want.insert(89, 'X');
    assert_eq!(text(form(&m), FieldId::Prompt), want);
}
