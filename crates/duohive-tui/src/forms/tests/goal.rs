//! `Use as session goal` in the agent form (UI §4.4.1).

use duohive_core::card::{Card, CardChange, CardId, CardSource};
use duohive_core::time::Millis;
use ratatui::layout::Rect;

use super::*;
use crate::forms::form_for_card;
use crate::forms::goal::save_line;

const HINT: &str = "say when it is done, and a limit: \"or stop after 20 turns\"";
const SPACE: Action = Action::Char(' ');

/// The example org with billing-api's prompt already its goal.
fn org_on_goal() -> Org {
    let mut o = org();
    o.teams[0].roles[0].agents[1].goal = true;
    o
}

fn checked(f: &Form) -> bool {
    f.field(FieldId::Goal).unwrap().kind == FieldKind::Check(true)
}

/// `space` on the checkbox.
fn toggle(f: &mut Form, org: &Org) {
    f.focus_field(FieldId::Goal);
    assert_eq!(press(f, org, SPACE), FormOutcome::Continue);
}

/// The lines above the buttons.
fn said(f: &Form) -> Vec<&str> {
    [&f.goal_line, &f.footer]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect()
}

fn goal_in(edit: Option<OrgEdit>) -> bool {
    match edit {
        Some(OrgEdit::EditAgent { draft: d, .. } | OrgEdit::AddAgent { agent: d, .. }) => d.goal,
        other => panic!("no agent edit: {other:?}"),
    }
}

/// `f` open on a `w`×`h` screen.
fn on_screen(mut f: Form, w: u16, h: u16) -> UiModel {
    let mut m = model();
    m.screen = Rect::new(0, 0, w, h);
    f.screen = m.screen;
    m.dialog = Some(Dialog::Form(Box::new(f)));
    m
}

#[test]
fn space_and_a_click_toggle_the_goal() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    assert_eq!(f.field(FieldId::Prompt).unwrap().label, "Own prompt");
    toggle(&mut f, &org);
    assert!(checked(&f));
    assert_eq!(f.field(FieldId::Prompt).unwrap().label, "Session goal");
    assert_eq!(text(&f, FieldId::Prompt), OWN_PROMPT);
    assert!(goal_in(f.edit(&org)));

    let mut m = on_screen(f, 100, 30);
    let screen = screen_text(&m);
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains("[x] Use as session goal"))
        .unwrap();
    let x = line[..line.find("[x]").unwrap()].chars().count();
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: u16::try_from(x + 8).unwrap(),
        row: u16::try_from(y).unwrap(),
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(crate::input::mouse::on_mouse(&mut m, click), []);
    assert!(!checked(form(&m)));
    let screen = screen_text(&m);
    assert!(screen.contains("[ ] Use as session goal"), "{screen}");
    assert!(screen.contains("┌─ Own prompt"), "{screen}");
    assert!(!goal_in(form(&m).edit(&org)));
}

#[test]
fn the_hint_shows_only_while_checked() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    assert!(!screen_text(&on_screen(f.clone(), 100, 30)).contains(HINT));
    toggle(&mut f, &org);
    assert!(screen_text(&on_screen(f, 100, 30)).contains(HINT));
}

#[test]
fn save_line_covers_every_state() {
    use AgentState::{Errored, Finished, Idle, Starting, Stopped, Waiting, Working};
    let a = n("api");
    let cleared = "saving clears api's goal";
    for (state, set, off) in [
        (Stopped, "api starts on this goal at its next start", None),
        (Errored, "api starts on this goal at its next start", None),
        (
            Finished,
            "api is finished: saving starts it on this goal",
            Some(cleared),
        ),
        (
            Idle,
            "api is idle: saving starts it on this goal",
            Some(cleared),
        ),
        (
            Starting,
            "api is starting: this goal is set when it is ready",
            Some(cleared),
        ),
        (
            Working,
            "api is working: saving stops its turn and sets this goal",
            Some(cleared),
        ),
        (
            Waiting,
            "api is waiting on you: this goal is set after you answer",
            Some(cleared),
        ),
    ] {
        let line = |was, now| save_line(&a, state, was, now);
        assert_eq!(line(None, Some("x")).as_deref(), Some(set), "{state:?}");
        assert_eq!(line(Some("y"), Some("x")).as_deref(), Some(set));
        assert_eq!(line(Some("x"), None).as_deref(), off, "{state:?}");
        assert_eq!(line(Some("x"), Some("x")), None);
        assert_eq!(line(None, None), None);
    }
}

#[test]
fn other_changes_are_said_on_their_own_line() {
    let org = org();
    let mut f = edit_billing(&org, &running());
    let next_start = "billing-api is running: changes apply on next start";
    assert_eq!(said(&f), [next_start]);
    toggle(&mut f, &org);
    let sets = "billing-api is working: saving stops its turn and sets this goal";
    assert_eq!(said(&f), [sets]);
    // The goal's text is the goal, not another change.
    f.focus_field(FieldId::Prompt);
    typed(&mut f, &org, " Now.");
    assert_eq!(said(&f), [sets]);
    f.focus_field(FieldId::Flags);
    typed(&mut f, &org, "--verbose");
    assert_eq!(said(&f), [sets, "other changes apply on next start"]);
    // Without a goal the edited prompt is one of the changes.
    toggle(&mut f, &org);
    assert_eq!(said(&f), [next_start]);
}

#[test]
fn turning_a_goal_off_says_it_is_cleared() {
    let org = org_on_goal();
    let mut f = edit_billing(&org, &running());
    assert!(checked(&f));
    toggle(&mut f, &org);
    let clears = "saving clears billing-api's goal";
    assert_eq!(said(&f), [clears]);
    // Its text goes back to the instructions, so an edit to it waits for the next start.
    f.focus_field(FieldId::Prompt);
    typed(&mut f, &org, "x");
    assert_eq!(said(&f), [clears, "other changes apply on next start"]);
    // Emptied, it is off as well.
    let mut f = edit_billing(&org, &running());
    f.focus_field(FieldId::Prompt);
    clear(&mut f, &org);
    assert_eq!(said(&f), [clears]);
}

#[test]
fn the_line_follows_the_agent_and_a_new_agents_name() {
    let mut m = model();
    update(&mut m, Action::Edit);
    form_mut(&mut m).focus_field(FieldId::Goal);
    update(&mut m, SPACE);
    m.apply(Event::AgentStatusChanged {
        agent: n("billing-api"),
        status: status(AgentState::Finished, mins(0)),
    });
    assert_eq!(
        said(form(&m)),
        ["billing-api is finished: saving starts it on this goal"]
    );

    let org = org();
    let mut f = Form::new_agent(&org, &backend(), &dirs(), Path::new(HOME));
    set_prompt(&mut f, "Ship it.");
    toggle(&mut f, &org);
    assert_eq!(
        said(&f),
        ["payments-backend-1 starts on this goal at its next start"]
    );
}

#[test]
fn a_bad_goal_disables_save() {
    let org = org();
    for (goal, error) in [
        (
            "x".repeat(4001),
            "a goal has at most 4000 characters (4001)",
        ),
        (
            "clear".to_owned(),
            "\"clear\" is a /goal command, not a goal",
        ),
    ] {
        let mut f = edit_billing(&org, &stopped());
        set_prompt(&mut f, &goal);
        toggle(&mut f, &org);
        let prompt = f.field(FieldId::Prompt).unwrap();
        assert_eq!(prompt.error.as_deref(), Some(error));
        assert_eq!(press(&mut f, &org, Action::Save), FormOutcome::Continue);
        let screen = screen_text(&on_screen(f.clone(), 100, 30));
        assert!(screen.contains(&format!("✕ {error}")), "{screen}");
        toggle(&mut f, &org);
        assert_eq!(f.error_count(), 0);
    }
}

#[test]
fn toggling_alone_asks_before_discarding() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    toggle(&mut f, &org);
    assert_eq!(press(&mut f, &org, Action::Esc), FormOutcome::Continue);
    assert!(f.asking);
    press(&mut f, &org, Action::Char('n'));
    toggle(&mut f, &org);
    assert_eq!(press(&mut f, &org, Action::Esc), FormOutcome::Cancel);
}

#[test]
fn only_the_agent_form_has_the_checkbox() {
    let org = org();
    let (d, home) = (dirs(), Path::new(HOME));
    let has = |f: &Form| f.field(FieldId::Goal).is_some();
    assert!(has(&edit_billing(&org, &stopped())));
    assert!(has(&Form::new_agent(&org, &backend(), &d, home)));
    for f in [
        Form::edit_role(&org, &backend(), &d, home),
        Form::new_role(&org, None, &d, home),
        Form::edit_team(&org, &nn("Payments"), &d, home),
        Form::new_team(&org, &d, home),
        Form::edit_org(&org, &running()),
    ] {
        assert!(!has(&f), "{}", f.title);
    }
}

#[test]
fn space_in_the_prompt_types_a_space() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    set_prompt(&mut f, "a");
    press(&mut f, &org, Action::End);
    press(&mut f, &org, SPACE);
    assert_eq!(text(&f, FieldId::Prompt), "a ");
    assert!(!checked(&f));
}

#[test]
fn a_cards_form_keeps_the_proposed_goal() {
    let m = model();
    let draft = AgentDraft {
        name: n("billing-api"),
        fields: Fields {
            prompt: Some("Ship it.".into()),
            ..Fields::default()
        },
        goal: true,
    };
    let card = |change| Card {
        id: CardId(1),
        source: CardSource::Duo,
        change: CardChange::Org(change),
        raised_at: Millis(0),
        answer: None,
        reason: None,
        review: None,
    };
    let edit = card(OrgEdit::EditAgent {
        key: n("billing-api"),
        draft: draft.clone(),
    });
    let mut f = form_for_card(&edit, &m).unwrap();
    assert!(checked(&f));
    assert!(goal_in(f.edit(&m.org)));
    assert_eq!(
        f.goal_line.as_deref(),
        Some("billing-api is working: saving stops its turn and sets this goal")
    );
    // Nothing was changed in the form yet.
    assert_eq!(press(&mut f, &m.org, Action::Esc), FormOutcome::Cancel);
    let add = card(OrgEdit::AddAgent {
        role: backend(),
        agent: AgentDraft {
            name: n("pay-web"),
            ..draft
        },
    });
    assert!(checked(&form_for_card(&add, &m).unwrap()));
}

/// The checkbox and the buttons stay in sight while the goal is written.
#[test]
fn goal_form_snapshots() {
    let org = org();
    for (w, h) in [(80, 24), (100, 30)] {
        for on in [false, true] {
            let mut f = edit_billing(&org, &running());
            if on {
                toggle(&mut f, &org);
            }
            f.focus_field(FieldId::Prompt);
            let m = on_screen(f, w, h);
            let screen = screen_text_at(&m, w, h);
            let mark = if on { "[x]" } else { "[ ]" };
            for want in [&format!("{mark} Use as session goal"), "[ Save ]"] {
                assert!(screen.contains(want), "{want}\n{screen}");
            }
            let name = if on { "checked" } else { "unchecked" };
            insta::assert_snapshot!(format!("goal_{name}_{w}x{h}"), screen);
        }
    }
}
