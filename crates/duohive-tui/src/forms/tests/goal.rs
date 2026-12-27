//! `Use as` in the agent form: an agent's prompt as its session goal (UI §4.4.1).

use duohive_core::card::{Card, CardChange, CardId, CardSource};
use duohive_core::time::Millis;
use ratatui::layout::Rect;

use super::*;
use crate::forms::form_for_card;
use crate::forms::goal::save_line;

const HINT: &str = "say when it is done, and a limit: \"or stop after 20 turns\"";

/// The example org with billing-api's prompt already its goal.
fn org_on_goal() -> Org {
    let mut o = org();
    o.teams[0].roles[0].agents[1].goal = true;
    o
}

fn is_goal(f: &Form) -> bool {
    f.field(FieldId::Goal).unwrap().choice() == "session goal"
}

/// `→` on `Use as`: the other of its two uses.
fn switch(f: &mut Form, org: &Org) {
    f.focus_field(FieldId::Goal);
    assert_eq!(press(f, org, Action::Right), FormOutcome::Continue);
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

/// The screen line `text` is on, and its first cell.
fn find(screen: &str, text: &str) -> (usize, usize) {
    screen
        .lines()
        .enumerate()
        .find_map(|(y, l)| l.find(text).map(|at| (y, l[..at].chars().count())))
        .unwrap_or_else(|| panic!("no {text}\n{screen}"))
}

#[test]
fn use_as_is_a_choice_that_starts_on_prompt() {
    let f = edit_billing(&org(), &stopped());
    let field = f.field(FieldId::Goal).unwrap();
    let uses = ["prompt", "session goal"].map(str::to_owned).to_vec();
    assert_eq!(field.kind, FieldKind::Choice(uses));
    assert_eq!(field.label, "Use as");
    assert_eq!(field.choice(), "prompt");
    assert!(!goal_in(f.edit(&org())));
}

#[test]
fn arrows_and_a_click_change_the_use() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    assert_eq!(f.field(FieldId::Prompt).unwrap().label, "Own prompt");
    switch(&mut f, &org);
    assert!(is_goal(&f));
    assert_eq!(f.field(FieldId::Prompt).unwrap().label, "Session goal");
    assert_eq!(text(&f, FieldId::Prompt), OWN_PROMPT);
    assert!(goal_in(f.edit(&org)));
    press(&mut f, &org, Action::Left);
    assert!(!is_goal(&f));
    press(&mut f, &org, Action::Left);
    assert!(is_goal(&f));

    let mut m = on_screen(f, 100, 30);
    let (y, x) = find(&screen_text(&m), "[ session goal ▾ ]");
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: u16::try_from(x + 4).unwrap(),
        row: u16::try_from(y).unwrap(),
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(crate::input::mouse::on_mouse(&mut m, click), []);
    update(&mut m, Action::Up);
    update(&mut m, Action::DialogEnter);
    assert!(!is_goal(form(&m)));
    let screen = screen_text(&m);
    assert!(screen.contains("[ prompt ▾ ]"), "{screen}");
    assert!(screen.contains("┌─ Own prompt"), "{screen}");
    assert!(!goal_in(form(&m).edit(&org)));
}

/// It says what the box below it is for, so it is read first: after the stacked prompts,
/// lined up with the other controls.
#[test]
fn use_as_is_between_the_stacked_prompts_and_the_box() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    switch(&mut f, &org);
    let screen = screen_text(&on_screen(f, 100, 30));
    let (y, x) = find(&screen, "[ session goal ▾ ]");
    assert_eq!(find(&screen, "Use as").0, y);
    assert_eq!(find(&screen, "┊ Backend").0, y - 1);
    assert_eq!(find(&screen, HINT), (y + 1, x));
    assert_eq!(find(&screen, "┌─ Session goal").0, y + 2);
    let worktrees = screen.lines().find(|l| l.contains("Worktrees")).unwrap();
    assert_eq!(find(worktrees, "[ ").1, x);
}

#[test]
fn the_hint_shows_only_for_a_session_goal() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    assert!(!screen_text(&on_screen(f.clone(), 100, 30)).contains(HINT));
    switch(&mut f, &org);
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
    switch(&mut f, &org);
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
    switch(&mut f, &org);
    assert_eq!(said(&f), [next_start]);
}

#[test]
fn turning_a_goal_off_says_it_is_cleared() {
    let org = org_on_goal();
    let mut f = edit_billing(&org, &running());
    assert!(is_goal(&f));
    switch(&mut f, &org);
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
    update(&mut m, Action::Right);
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
    switch(&mut f, &org);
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
        switch(&mut f, &org);
        let prompt = f.field(FieldId::Prompt).unwrap();
        assert_eq!(prompt.error.as_deref(), Some(error));
        assert_eq!(press(&mut f, &org, Action::Save), FormOutcome::Continue);
        let screen = screen_text(&on_screen(f.clone(), 100, 30));
        assert!(screen.contains(&format!("✕ {error}")), "{screen}");
        switch(&mut f, &org);
        assert_eq!(f.error_count(), 0);
    }
}

#[test]
fn switching_alone_asks_before_discarding() {
    let org = org();
    let mut f = edit_billing(&org, &stopped());
    switch(&mut f, &org);
    assert_eq!(press(&mut f, &org, Action::Esc), FormOutcome::Continue);
    assert!(f.asking);
    press(&mut f, &org, Action::Char('n'));
    switch(&mut f, &org);
    assert_eq!(press(&mut f, &org, Action::Esc), FormOutcome::Cancel);
}

#[test]
fn only_the_agent_form_has_use_as() {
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
    assert!(is_goal(&f));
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
    assert!(is_goal(&form_for_card(&add, &m).unwrap()));
}

/// While the text is written in a small window the fields above it scroll away; the box's
/// title still says which use it is.
#[test]
fn goal_form_snapshots() {
    let org = org();
    for (w, h) in [(80, 24), (100, 30)] {
        for (goal, name) in [(false, "prompt"), (true, "session_goal")] {
            for on in [FieldId::Goal, FieldId::Prompt] {
                let mut f = edit_billing(&org, &running());
                if goal {
                    switch(&mut f, &org);
                }
                f.focus_field(on);
                let m = on_screen(f, w, h);
                let screen = screen_text_at(&m, w, h);
                let title = if goal {
                    "┌─ Session goal"
                } else {
                    "┌─ Own prompt"
                };
                for want in [title, "[ Save ]"] {
                    assert!(screen.contains(want), "{want}\n{screen}");
                }
                let at = if on == FieldId::Goal {
                    "choosing"
                } else {
                    "writing"
                };
                insta::assert_snapshot!(format!("use_as_{name}_{at}_{w}x{h}"), screen);
            }
        }
    }
}

/// `ctrl+s` works from here too, so what saving does is on screen while the use is chosen.
#[test]
fn what_saving_does_shows_while_the_use_is_chosen() {
    let org = org();
    let mut f = edit_billing(&org, &running());
    switch(&mut f, &org);
    let screen = screen_text_at(&on_screen(f, 80, 24), 80, 24);
    assert!(screen.contains("[ session goal ▾ ]"), "{screen}");
    assert!(screen.contains("saving stops its turn"), "{screen}");
}
