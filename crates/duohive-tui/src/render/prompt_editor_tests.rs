//! The prompt editor on screen (UI §4.4.3).

use std::collections::HashMap;
use std::path::Path;

use duohive_core::testkit::{FakeDirs, example_org, n};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::hits::keys_at;
use super::prompt_editor::draw;
use crate::fixtures::{ctx, model_for, render_lines};
use crate::forms::{Form, PromptEditor, editor_layout};
use crate::input::Action;
use crate::model::{Dialog, UiModel};
use crate::theme::Palette;

const TEXT: &str = "You own the billing service: invoices and retries.\n\n\
                    Before you say you are done:\n- run make test";

fn editor() -> PromptEditor {
    PromptEditor::new("Own prompt · billing-api".into(), TEXT)
}

fn asking() -> PromptEditor {
    let mut e = editor();
    let text = Rect::new(0, 0, 40, 10);
    e.handle(Action::Char('.'), text);
    e.handle(Action::Esc, text);
    e
}

fn stacked() -> Vec<(String, Option<String>)> {
    vec![
        ("Org".into(), Some("Ask before you delete anything.".into())),
        ("Payments".into(), None),
        (
            "Backend".into(),
            Some("API URLs use hyphens. Run make test before done.".into()),
        ),
    ]
}

/// The example org with `e` open over billing-api's form, on a `w`×`h` screen.
fn model(e: PromptEditor, w: u16, h: u16) -> UiModel {
    let mut m = model_for(example_org());
    m.screen = Rect::new(0, 0, w, h);
    let who = n("billing-api");
    let dirs = FakeDirs::new(HashMap::new());
    let mut f = Form::edit_agent(
        &m.org,
        &who,
        m.view(&who),
        false,
        &dirs,
        Path::new("/home/me"),
    );
    f.stacked = stacked();
    f.editor = Some(e);
    m.dialog = Some(Dialog::Form(Box::new(f)));
    m
}

fn screen(e: PromptEditor, w: u16, h: u16) -> String {
    render_lines(&model(e, w, h), &ctx(), w, h).join("\n")
}

#[test]
fn editor_80x24() {
    insta::assert_snapshot!("editor_80x24", screen(editor(), 80, 24));
}

#[test]
fn editor_160x48() {
    insta::assert_snapshot!("editor_160x48", screen(editor(), 160, 48));
}

#[test]
fn editor_asking_80x24() {
    let text = screen(asking(), 80, 24);
    assert!(
        text.contains("Discard your changes?  y discard · n keep editing"),
        "{text}"
    );
    insta::assert_snapshot!("editor_asking_80x24", text);
}

#[test]
fn editor_has_no_rule_without_stacked_prompts() {
    let area = Rect::new(0, 0, 80, 24);
    let mut buf = Buffer::empty(area);
    draw(&mut buf, area, &[], &editor(), &Palette::mono());
    let row: String = (0..80).map(|x| buf[(x, 2)].symbol()).collect();
    assert!(row.contains("│ You own the billing service"), "{row}");
}

#[test]
fn editor_cursor_sits_on_the_text() {
    let area = Rect::new(0, 0, 80, 24);
    let text = editor_layout(area, 3).text;
    let mut e = PromptEditor::new("Org prompt".into(), "one\ntwo");
    e.handle(Action::Left, text);
    let mut buf = Buffer::empty(area);
    let at = draw(&mut buf, area, &stacked(), &e, &Palette::mono());
    assert_eq!(at, Some(Position::new(text.x + 2, text.y + 1)));
    assert_eq!(buf[(text.x + 2, text.y + 1)].symbol(), "o");
    e.handle(Action::Char('x'), text);
    e.handle(Action::Esc, text);
    assert_eq!(draw(&mut buf, area, &stacked(), &e, &Palette::mono()), None);
}

#[test]
fn editor_redraws_at_every_size() {
    for w in 1..=100 {
        for h in 1..=30 {
            let area = Rect::new(0, 0, w, h);
            let mut buf = Buffer::empty(area);
            for e in [editor(), asking()] {
                if let Some(at) = draw(&mut buf, area, &stacked(), &e, &Palette::mono()) {
                    assert!(area.contains(at), "{w}x{h}: cursor at {at}");
                }
            }
        }
    }
}

/// The keys of a click on the first cell of `label`.
fn click(m: &UiModel, label: &str) -> Option<Vec<Action>> {
    let lines = render_lines(m, &ctx(), m.screen.width, m.screen.height);
    // The last match: the footer names the same keys, but only the editor's take clicks.
    let (y, line) = lines
        .iter()
        .enumerate()
        .take(lines.len() - 1)
        .rfind(|(_, l)| l.contains(label))
        .expect("the label is on screen");
    let x = line[..line.find(label).unwrap()].chars().count();
    let cell = |n: usize| u16::try_from(n).unwrap();
    keys_at(m, Position::new(cell(x), cell(y)))
}

#[test]
fn editor_hint_is_clickable() {
    let m = model(editor(), 80, 24);
    assert_eq!(click(&m, "ctrl+s done"), Some(vec![Action::Save]));
    assert_eq!(click(&m, "esc cancel"), Some(vec![Action::Esc]));
    let m = model(asking(), 80, 24);
    assert_eq!(click(&m, "y discard"), Some(vec![Action::Char('y')]));
    assert_eq!(click(&m, "n keep editing"), Some(vec![Action::Char('n')]));
}

#[test]
fn footer_shows_the_editors_keys() {
    let footer = |e| {
        let text = screen(e, 80, 24);
        text.lines().last().unwrap().trim_end().to_owned()
    };
    assert_eq!(
        footer(editor()),
        " enter new line · ctrl+s done · esc cancel"
    );
    assert_eq!(
        footer(asking()),
        " Discard your changes?  y discard · n keep editing"
    );
}
