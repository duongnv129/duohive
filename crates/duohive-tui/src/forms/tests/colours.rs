//! The Colour row of the team and top-level role forms (UI §4.4.1).

use duohive_core::colour::TeamColour;
use ratatui::style::Modifier;

use super::*;

fn colour(f: &Form) -> TeamColour {
    f.colour_value().expect("a Colour row")
}

#[test]
fn new_team_form_starts_on_the_next_free_colour() {
    // Payments is teal and the root role Generalist violet (both derived): slate is free.
    let f = Form::new_team(&org(), &dirs(), Path::new(HOME));
    assert_eq!(colour(&f), TeamColour::Slate);
    let names = match &f.field(FieldId::Colour).unwrap().kind {
        FieldKind::Choice(n) => n.clone(),
        other => panic!("not a choice: {other:?}"),
    };
    assert_eq!(
        names,
        [
            "teal", "violet", "slate", "orchid", "rose", "moss", "ice", "clay"
        ]
    );
}

#[test]
fn edit_team_form_shows_its_colour() {
    let mut o = org();
    o.teams[0].color = Some(TeamColour::Orchid);
    let f = Form::edit_team(&o, &nn("Payments"), &dirs(), Path::new(HOME));
    assert_eq!(colour(&f), TeamColour::Orchid);
}

#[test]
fn a_role_in_a_team_has_no_colour_row() {
    let o = org();
    let f = Form::new_role(&o, Some(&nn("Payments")), &dirs(), Path::new(HOME));
    assert!(f.field(FieldId::Colour).is_none());
    let f = Form::edit_role(&o, &backend(), &dirs(), Path::new(HOME));
    assert!(f.field(FieldId::Colour).is_none());
}

#[test]
fn a_root_role_form_has_a_colour_row() {
    let o = org();
    let f = Form::new_role(&o, None, &dirs(), Path::new(HOME));
    assert!(f.field(FieldId::Colour).is_some());
    let key = RoleKey {
        team: None,
        role: nn("Generalist"),
    };
    let f = Form::edit_role(&o, &key, &dirs(), Path::new(HOME));
    assert_eq!(colour(&f), TeamColour::Violet);
}

#[test]
fn left_right_choose_a_colour() {
    let o = org();
    let mut f = Form::new_team(&o, &dirs(), Path::new(HOME));
    f.focus_field(FieldId::Colour);
    press(&mut f, &o, Action::Right);
    assert_eq!(colour(&f), TeamColour::Orchid);
    press(&mut f, &o, Action::Left);
    press(&mut f, &o, Action::Left);
    assert_eq!(colour(&f), TeamColour::Violet);
}

#[test]
fn save_sends_the_colour_in_the_draft() {
    let o = org();
    let mut f = Form::new_team(&o, &dirs(), Path::new(HOME));
    typed(&mut f, &o, "Growth");
    f.focus_field(FieldId::Colour);
    press(&mut f, &o, Action::Right);
    let FormOutcome::Edit(OrgEdit::AddTeam(d)) = press(&mut f, &o, Action::Save) else {
        panic!("no AddTeam");
    };
    assert_eq!(d.color, Some(TeamColour::Orchid));
    // A role in a team sends none.
    let mut f = Form::new_role(&o, Some(&nn("Payments")), &dirs(), Path::new(HOME));
    typed(&mut f, &o, "Docs");
    let FormOutcome::Edit(OrgEdit::AddRole { role, .. }) = press(&mut f, &o, Action::Save) else {
        panic!("no AddRole");
    };
    assert_eq!(role.color, None);
}

/// The Colour row's two lines: four names on the row, four on the one below (UI §4.4.1).
fn colour_lines(m: &UiModel) -> (ratatui::buffer::Buffer, [(usize, String); 2]) {
    let buf = render_buffer(m, &ctx(), 100, 30);
    let lines = crate::fixtures::lines_of(&buf);
    let y = lines
        .iter()
        .position(|l| l.contains("Colour"))
        .expect("the Colour row");
    let pair = [(y, lines[y].clone()), (y + 1, lines[y + 1].clone())];
    (buf, pair)
}

fn new_team_model() -> UiModel {
    let mut m = model();
    m.screen = ratatui::layout::Rect::new(0, 0, 100, 30);
    m.dialog = Some(Dialog::Form(Box::new(Form::new_team(
        &org(),
        &dirs(),
        Path::new(HOME),
    ))));
    m
}

#[test]
fn the_colour_row_shows_all_eight_names_in_two_lines_each_in_its_hue() {
    let m = new_team_model();
    let (buf, lines) = colour_lines(&m);
    let p = crate::theme::Palette::dark();
    for (row, name, hue, chosen) in [
        (0, "teal", TeamColour::Teal, false),
        (0, "violet", TeamColour::Violet, false),
        (0, "slate", TeamColour::Slate, true),
        (0, "orchid", TeamColour::Orchid, false),
        (1, "rose", TeamColour::Rose, false),
        (1, "moss", TeamColour::Moss, false),
        (1, "ice", TeamColour::Ice, false),
        (1, "clay", TeamColour::Clay, false),
    ] {
        let (y, line) = &lines[row];
        let at = line
            .find(name)
            .unwrap_or_else(|| panic!("no {name} in {line}"));
        let col = line[..at].chars().count();
        let cell = &buf[(u16::try_from(col).unwrap(), u16::try_from(*y).unwrap())];
        assert_eq!(cell.fg, p.hue(hue), "{name}");
        assert_eq!(cell.modifier.contains(Modifier::BOLD), chosen, "{name}");
    }
    assert!(lines[0].1.contains("(•) slate"), "{}", lines[0].1);
    assert!(!lines[1].1.contains("violet"), "{}", lines[1].1);
}

#[test]
fn the_second_line_aligns_with_the_first() {
    let m = new_team_model();
    let (_, lines) = colour_lines(&m);
    let first = lines[0].1.find("( )").expect("a mark on line one");
    let second = lines[1].1.find("( )").expect("a mark on line two");
    assert_eq!(
        lines[0].1[..first].chars().count(),
        lines[1].1[..second].chars().count()
    );
}

#[test]
fn a_click_on_clay_steps_the_choice_there() {
    let m = new_team_model();
    let (_, lines) = colour_lines(&m);
    let (y, line) = &lines[1];
    let col = line[..line.find("clay").expect("clay")].chars().count();
    let at = ratatui::layout::Position {
        x: u16::try_from(col).unwrap(),
        y: u16::try_from(*y).unwrap(),
    };
    let keys = crate::render::keys_at(&m, at).expect("clay is clickable");
    // Slate is the third name, clay the eighth: five steps right.
    let rights = keys.iter().filter(|k| **k == crate::input::Action::Right);
    assert_eq!(rights.count(), 5);
}

#[test]
fn a_card_edit_form_has_the_colour_row() {
    let m = model();
    let card = duohive_core::card::Card {
        id: duohive_core::card::CardId(1),
        change: duohive_core::card::CardChange::Org(OrgEdit::AddTeam(TeamDraft {
            name: nn("Growth"),
            defaults: Fields::default(),
            color: None,
        })),
        source: duohive_core::card::CardSource::Duo,
        raised_at: duohive_core::time::Millis(0),
        answer: None,
        reason: None,
        review: None,
    };
    let f = super::super::form_for_card(&card, &m).expect("a form");
    assert!(f.field(FieldId::Colour).is_some());
    // Duo's tool carries no colour: the form starts on the next free one.
    assert_eq!(colour(&f), TeamColour::Slate);
}

#[test]
fn edit_org_name_rules_refuse_bad_names() {
    let o = org();
    for (name, bad) in [
        ("-bee", true),
        ("queen-bee", false),
        (&"x".repeat(41), true),
        ("billing-api", true),
    ] {
        let mut f = Form::edit_org(&o, &stopped());
        f.focus_field(FieldId::Name);
        clear(&mut f, &o);
        typed(&mut f, &o, name);
        assert_eq!(f.error_count() > 0, bad, "{name}");
    }
}

#[test]
fn duo_name_is_read_only_unless_duo_is_stopped() {
    let o = org();
    let f = Form::edit_org(&o, &running());
    let name = f.field(FieldId::Name).unwrap();
    assert!(name.locked || name.kind == FieldKind::ReadOnly);
    assert!(name.note.is_some(), "the field shows the reason");
    let f = Form::edit_org(&o, &stopped());
    assert!(f.field(FieldId::Name).unwrap().focusable());
}

fn card_form(edit: OrgEdit) -> Form {
    let m = model();
    let card = duohive_core::card::Card {
        id: duohive_core::card::CardId(1),
        change: duohive_core::card::CardChange::Org(edit),
        source: duohive_core::card::CardSource::Duo,
        raised_at: duohive_core::time::Millis(0),
        answer: None,
        reason: None,
        review: None,
    };
    super::super::form_for_card(&card, &m).expect("a form")
}

#[test]
fn card_forms_show_and_return_an_explicit_proposal_colour() {
    let o = org();
    // The constructor default for a new team is slate, and Payments is teal: pick others.
    let f = card_form(OrgEdit::AddTeam(TeamDraft {
        name: nn("Growth"),
        defaults: Fields::default(),
        color: Some(TeamColour::Orchid),
    }));
    assert_eq!(colour(&f), TeamColour::Orchid);
    let Some(OrgEdit::AddTeam(d)) = f.edit(&o) else {
        panic!("no AddTeam");
    };
    assert_eq!(d.color, Some(TeamColour::Orchid));

    let f = card_form(OrgEdit::EditTeam {
        key: nn("Payments"),
        draft: TeamDraft {
            name: nn("Payments"),
            defaults: Fields::default(),
            color: Some(TeamColour::Violet),
        },
    });
    assert_eq!(colour(&f), TeamColour::Violet);
    let Some(OrgEdit::EditTeam { draft, .. }) = f.edit(&o) else {
        panic!("no EditTeam");
    };
    assert_eq!(draft.color, Some(TeamColour::Violet));

    // A top-level role: the default is slate (free), the saved colour violet.
    let role_draft = |color| RoleDraft {
        name: nn("Ops"),
        defaults: Fields::default(),
        color,
    };
    let f = card_form(OrgEdit::AddRole {
        team: None,
        role: role_draft(Some(TeamColour::Orchid)),
        agents: 1,
    });
    assert_eq!(colour(&f), TeamColour::Orchid);
    let Some(OrgEdit::AddRole { role, .. }) = f.edit(&o) else {
        panic!("no AddRole");
    };
    assert_eq!(role.color, Some(TeamColour::Orchid));

    let key = RoleKey {
        team: None,
        role: nn("Generalist"),
    };
    let f = card_form(OrgEdit::EditRole {
        key,
        draft: RoleDraft {
            name: nn("Generalist"),
            defaults: Fields::default(),
            color: Some(TeamColour::Teal),
        },
    });
    assert_eq!(colour(&f), TeamColour::Teal);
    let Some(OrgEdit::EditRole { draft, .. }) = f.edit(&o) else {
        panic!("no EditRole");
    };
    assert_eq!(draft.color, Some(TeamColour::Teal));
}
