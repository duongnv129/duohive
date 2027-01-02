//! Tests for session goals (TD §5.9).

mod follow;

use std::time::Duration;

use serde_json::{Value, json};

use super::super::Input;
use super::super::harness::{Harness, Setup, test_org};
use crate::adapter::Interrupt;
use crate::card::{CardChange, CardSource};
use crate::cli_kind::CliKind;
use crate::command::{AgentDraft, Command, OrgEdit};
use crate::event::Event;
use crate::goal::{GoalRow, GoalState};
use crate::hook::HookMessage;
use crate::launch::Key;
use crate::org::{Fields, NodeKey, Org};
use crate::ports::RuntimeEvent;
use crate::status::AgentState;
use crate::testkit::{RuntimeCall, StubAdapter, n};

const A: &str = "billing-api";
const WAITS: &str = "goal waits for your answer";

const fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

/// The test org with `text` as billing-api's prompt, used as its goal when `on`.
fn org_with(text: &str, on: bool) -> Org {
    let mut org = test_org();
    let agent = &mut org.teams[0].roles[0].agents[1];
    agent.fields.prompt = Some(text.into());
    agent.goal = on;
    org
}

/// A harness past its start-up, with no window open.
fn up(setup: Setup) -> Harness {
    let mut h = setup.build();
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    h.call_log.lock().unwrap().clear();
    h
}

fn with_goal(text: &str) -> Harness {
    up(Setup {
        org: org_with(text, true),
        ..Setup::default()
    })
}

fn no_goal() -> Harness {
    up(Setup {
        org: org_with("Ship it.", false),
        ..Setup::default()
    })
}

fn hook(h: &mut Harness, event: &str, payload: Value) -> Vec<Event> {
    let token = h.rt(A).token.clone().unwrap();
    h.input(Input::Hook(HookMessage {
        sent_at_ms: 0,
        token: token.0,
        agent: A.into(),
        event: event.into(),
        payload,
    }))
}

fn say(h: &mut Harness, event: &str) -> Vec<Event> {
    hook(h, event, json!({}))
}

/// What the CLI says about its goal, as the prompt-submit hook that carries it.
fn goal_says(h: &mut Harness, what: &str) -> Vec<Event> {
    hook(h, "busy", json!({ "goal": what }))
}

/// Launched with no task and no goal, and ready.
fn idle(h: &mut Harness) {
    h.start(A);
    say(h, "session-start");
    assert_eq!(h.state(A), AgentState::Idle);
}

/// Working on its goal.
fn on_goal(text: &str) -> Harness {
    let mut h = with_goal(text);
    h.start(A);
    say(&mut h, "session-start");
    goal_says(&mut h, "active");
    assert_eq!(h.state(A), AgentState::Working);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
    h.call_log.lock().unwrap().clear();
    h
}

fn save_with(h: &mut Harness, f: impl FnOnce(&mut AgentDraft)) -> Vec<Event> {
    let agent = h.engine.org.find_agent(&n(A)).unwrap().agent.clone();
    let mut draft = AgentDraft {
        name: agent.name,
        fields: agent.fields,
        goal: agent.goal,
    };
    f(&mut draft);
    let ev = h.send(Command::EditOrg(OrgEdit::EditAgent { key: n(A), draft }));
    let refused = |e: &Event| matches!(e, Event::CommandRejected { .. });
    assert!(!ev.iter().any(refused), "{ev:?}");
    ev
}

/// Saves `text` as the goal.
fn save_goal(h: &mut Harness, text: &str) -> Vec<Event> {
    save_with(h, |d| {
        d.fields.prompt = Some(text.into());
        d.goal = true;
    })
}

fn row(h: &Harness) -> Option<GoalRow> {
    h.store.state.lock().unwrap().goals.get(&n(A)).cloned()
}

/// Every runtime call that isn't a screen read, since the last look.
fn typed(h: &Harness) -> Vec<RuntimeCall> {
    std::mem::take(&mut *h.call_log.lock().unwrap())
        .into_iter()
        .filter(|c| !matches!(c, RuntimeCall::Capture(_)))
        .collect()
}

fn paste(text: &str) -> RuntimeCall {
    RuntimeCall::Paste(n(A), Vec::new(), text.into(), vec![Key::Enter])
}

fn interrupt(text: &str) -> RuntimeCall {
    let escape = Interrupt {
        key: Key::Escape,
        presses: 1,
        gap: Duration::ZERO,
    };
    RuntimeCall::InterruptPaste(n(A), escape, text.into(), vec![Key::Enter])
}

fn note(h: &Harness) -> Option<&str> {
    h.rt(A).notice.as_deref()
}

/// The states billing-api moved to in `ev`.
fn moves(ev: &[Event]) -> Vec<AgentState> {
    ev.iter()
        .filter_map(|e| match e {
            Event::AgentStatusChanged { agent, status } if *agent == n(A) => Some(status.state),
            _ => None,
        })
        .collect()
}

fn alerts(ev: &[Event]) -> usize {
    ev.iter().filter(|e| matches!(e, Event::Alert(_))).count()
}

fn message(h: &mut Harness, text: &str) {
    h.send(Command::SendMessage {
        to: n(A),
        text: text.into(),
    });
}

/// A start can come before DuoHive has looked at the windows left from last time.
#[test]
fn an_early_start_still_works_on_the_goal() {
    let mut h = Setup {
        org: org_with("Ship it.", true),
        ..Setup::default()
    }
    .build();
    h.engine.start_up();
    h.start(A);
    assert!(h.rt(A).task_at_launch, "launched with the goal");
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    say(&mut h, "session-start");
    assert_eq!(h.state(A), AgentState::Working);
    goal_says(&mut h, "active");
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn starting_an_agent_with_a_goal_passes_it_as_the_first_prompt() {
    let mut h = with_goal("Ship it.");
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
    h.start(A);
    let spec = h.claude.launches.lock().unwrap()[0].clone();
    assert_eq!(spec.task.as_deref(), Some("/goal Ship it."));
    assert!(!spec.agent.prompt.contains("Ship it."));
    assert_eq!(h.rt(A).last_task, None);
    assert_eq!(h.state(A), AgentState::Starting);
    say(&mut h, "session-start");
    assert_eq!(h.state(A), AgentState::Working);
    goal_says(&mut h, "active");
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
    assert_eq!(note(&h), None);
}

#[test]
fn a_task_runs_first_and_the_goal_follows_at_rest() {
    let mut h = with_goal("Ship it.");
    h.give(A, "Fix the login");
    let spec = h.claude.launches.lock().unwrap()[0].clone();
    assert_eq!(spec.task.as_deref(), Some("Fix the login"));
    say(&mut h, "session-start");
    typed(&h);
    say(&mut h, "busy");
    assert_eq!(typed(&h), []);
    say(&mut h, "turn-end");
    assert_eq!(typed(&h), [paste("/goal Ship it.")]);
    assert_eq!(h.rt(A).last_task.as_deref(), Some("Fix the login"));
}

#[test]
fn saving_a_goal_on_an_idle_agent_types_it_at_once() {
    let mut h = no_goal();
    idle(&mut h);
    typed(&h);
    save_goal(&mut h, "Ship it.");
    assert_eq!(typed(&h), [paste("/goal Ship it.")]);
    goal_says(&mut h, "active");
    assert_eq!(h.state(A), AgentState::Working);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn saving_a_new_goal_on_a_working_agent_interrupts_and_replaces() {
    let mut h = on_goal("Ship it.");
    save_goal(&mut h, "Test it.");
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
    goal_says(&mut h, "active");
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn a_goal_saved_twice_ends_on_the_last_one() {
    let mut h = on_goal("Ship it.");
    save_goal(&mut h, "Test it.");
    save_goal(&mut h, "Document it.");
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
    // The sign is for the text that was typed: the newer one goes in now.
    goal_says(&mut h, "active");
    assert_eq!(typed(&h), [interrupt("/goal Document it.")]);
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
    goal_says(&mut h, "active");
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
    assert_eq!(typed(&h), []);
}

#[test]
fn an_unchanged_goal_interrupts_nothing() {
    let mut h = on_goal("Ship it.");
    save_with(&mut h, |d| d.fields.effort = Some("high".into()));
    save_goal(&mut h, "Ship it.  \n");
    assert_eq!(typed(&h), []);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn replacing_a_goal_raises_no_finished_alert_and_delivers_no_message() {
    let mut h = on_goal("Ship it.");
    message(&mut h, "how is it going?");
    save_goal(&mut h, "Test it.");
    // OpenCode reports the interrupted turn, and the old goal's pause.
    let mut ev = hook(&mut h, "goal", json!({ "goal": "paused" }));
    ev.extend(hook(&mut h, "turn-end", json!({ "last_reply": "stopped" })));
    assert_eq!(moves(&ev), []);
    assert_eq!(alerts(&ev), 0);
    assert_eq!(h.rt(A).last_reply.as_deref(), Some("stopped"));
    let ev = goal_says(&mut h, "active");
    assert_eq!(moves(&ev), []);
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn a_goal_waits_for_an_answer() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "needs-input");
    save_goal(&mut h, "Test it.");
    assert_eq!(typed(&h), []);
    assert_eq!(note(&h), Some(WAITS));
    say(&mut h, "busy");
    assert_eq!(h.state(A), AgentState::Working);
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
    assert_eq!(note(&h), None);
}

#[test]
fn a_goal_waits_while_you_type() {
    let mut h = on_goal("Ship it.");
    h.send(Command::Typing { agent: Some(n(A)) });
    save_goal(&mut h, "Test it.");
    assert_eq!(typed(&h), []);
    h.send(Command::Typing { agent: None });
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
}

#[test]
fn a_goal_goes_before_queued_messages() {
    let mut h = with_goal("Ship it.");
    h.give(A, "Fix the login");
    say(&mut h, "session-start");
    message(&mut h, "how is it going?");
    typed(&h);
    say(&mut h, "turn-end");
    assert_eq!(typed(&h), [paste("/goal Ship it.")]);
}

#[test]
fn give_work_waits_for_a_goal_being_typed_in() {
    let mut h = no_goal();
    idle(&mut h);
    save_goal(&mut h, "Ship it.");
    let ev = h.give(A, "Fix the login");
    assert!(
        matches!(ev[..], [Event::GiveWorkRefused { pending: true, .. }]),
        "{ev:?}"
    );
}

#[test]
fn turning_the_goal_off_clears_it_without_an_interrupt() {
    let off: [fn(&mut AgentDraft); 2] = [|d| d.goal = false, |d| d.fields.prompt = None];
    for change in off {
        let mut h = on_goal("Ship it.");
        save_with(&mut h, change);
        assert_eq!(typed(&h), [paste("/goal clear")]);
        assert_eq!(row(&h), None);
        assert_eq!(h.state(A), AgentState::Working);
    }
    // Never set in the session: nothing to clear.
    let mut h = with_goal("Ship it.");
    h.give(A, "Fix the login");
    say(&mut h, "session-start");
    typed(&h);
    save_with(&mut h, |d| d.goal = false);
    assert_eq!(typed(&h), []);
    assert_eq!(row(&h), None);
}

#[test]
fn clearing_a_goal_waits_for_an_answer_too() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "needs-input");
    save_with(&mut h, |d| d.goal = false);
    assert_eq!(typed(&h), []);
    say(&mut h, "busy");
    assert_eq!(typed(&h), [paste("/goal clear")]);
}

#[test]
fn a_goal_with_no_sign_is_noted_and_not_retried() {
    let mut h = no_goal();
    idle(&mut h);
    save_goal(&mut h, "Ship it.");
    h.call_log.lock().unwrap().clear();
    h.tick_at(secs(4));
    assert_eq!(note(&h), None);
    h.tick_at(secs(5));
    assert_eq!(note(&h), Some("couldn't set the goal · no sign it started"));
    assert_eq!(h.calls(), [RuntimeCall::Capture(n(A))]);
    for s in 6..=60 {
        h.tick_at(secs(s));
    }
    assert_eq!(typed(&h), []);
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
    // The next save tries again, with or without a new text.
    save_with(&mut h, |_| {});
    assert_eq!(typed(&h), [paste("/goal Ship it.")]);
    h.tick_at(secs(65));
    save_goal(&mut h, "Test it.");
    assert_eq!(typed(&h), [paste("/goal Test it.")]);
    assert_eq!(note(&h), None);
}

#[test]
fn a_failed_goal_paste_says_why() {
    let mut h = no_goal();
    idle(&mut h);
    save_goal(&mut h, "Ship it.");
    h.input(Input::Runtime(RuntimeEvent::PasteFailed {
        agent: n(A),
        reason: "a dialog stayed open".into(),
        dialog: false,
        unsent: false,
    }));
    let want = "couldn't set the goal · a dialog stayed open";
    assert_eq!(note(&h), Some(want));
}

#[test]
fn a_late_sign_still_sets_the_goal() {
    let mut h = on_goal("Ship it.");
    save_goal(&mut h, "Test it.");
    h.tick_at(secs(5));
    assert!(note(&h).is_some());
    goal_says(&mut h, "active");
    assert_eq!(note(&h), None);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn a_hand_edited_goal_waits_for_rest() {
    let mut h = with_goal("Ship it.");
    h.give(A, "Fix the login");
    say(&mut h, "session-start");
    typed(&h);
    h.store.state.lock().unwrap().org_result = Ok(Some(org_with("Test it.", true)));
    h.send(Command::ReloadOrg);
    assert_eq!(typed(&h), []);
    say(&mut h, "turn-end");
    assert_eq!(typed(&h), [paste("/goal Test it.")]);
}

#[test]
fn renaming_moves_and_deleting_drops_the_goal_row() {
    let mut h = with_goal("Ship it.");
    let hash = row(&h).unwrap().hash;
    save_with(&mut h, |d| d.name = n("billing-2"));
    assert_eq!(row(&h), None);
    let moved = GoalRow {
        agent: n("billing-2"),
        hash,
        state: GoalState::Pending,
        reason: None,
    };
    let goals = |h: &Harness| h.store.state.lock().unwrap().goals.clone();
    assert_eq!(goals(&h).into_values().collect::<Vec<_>>(), [moved]);
    h.send(Command::EditOrg(OrgEdit::Delete(NodeKey::Agent(n(
        "billing-2",
    )))));
    assert!(goals(&h).is_empty());
}

#[test]
fn a_goal_removed_by_hand_with_its_agent_drops_its_row() {
    let mut h = with_goal("Ship it.");
    let mut org = test_org();
    org.teams[0].roles[0].agents.remove(1);
    h.store.state.lock().unwrap().org_result = Ok(Some(org));
    h.send(Command::ReloadOrg);
    assert_eq!(row(&h), None);
}

#[test]
fn approving_a_goal_edit_interrupts_as_a_save_does() {
    let mut h = on_goal("Ship it.");
    let agent = h.engine.org.find_agent(&n(A)).unwrap().agent.clone();
    let edit = OrgEdit::EditAgent {
        key: n(A),
        draft: AgentDraft {
            name: agent.name,
            fields: Fields {
                prompt: Some("Test it.".into()),
                ..agent.fields
            },
            goal: true,
        },
    };
    let change = CardChange::Org(edit);
    let card = h
        .engine
        .raise_card(CardSource::Duo, change, None, &mut Vec::new());
    assert_eq!(typed(&h), []);
    h.send(Command::ApproveCard { card, edited: None });
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
}

/// The last paste was held back by a question the engine hadn't heard of.
fn question_held(h: &mut Harness) {
    h.input(Input::Runtime(RuntimeEvent::PasteFailed {
        agent: n(A),
        reason: "a dialog stayed open".into(),
        dialog: true,
        unsent: false,
    }));
}

#[test]
fn a_goal_that_failed_interrupts_nothing_on_another_save() {
    let mut h = no_goal();
    idle(&mut h);
    save_goal(&mut h, "Ship it.");
    h.tick_at(secs(5));
    assert!(note(&h).is_some());
    h.give(A, "Fix the login");
    say(&mut h, "busy");
    assert_eq!(h.state(A), AgentState::Working);
    typed(&h);
    save_with(&mut h, |d| d.fields.effort = Some("high".into()));
    assert_eq!(typed(&h), []);
    say(&mut h, "turn-end");
    assert_eq!(typed(&h), [paste("/goal Ship it.")]);
}

#[test]
fn text_for_a_working_agent_is_checked_for_a_question() {
    let mut claude = StubAdapter::new(CliKind::Claude);
    claude.question = Some(|screen| screen == "approve?");
    let mut h = up(Setup {
        org: org_with("Ship it.", true),
        claude,
        ..Setup::default()
    });
    h.start(A);
    say(&mut h, "session-start");
    goal_says(&mut h, "active");
    save_goal(&mut h, "Test it.");
    goal_says(&mut h, "active");
    save_with(&mut h, |d| d.goal = false);
    let checks = h.paste_checks.lock().unwrap();
    assert_eq!(checks.len(), 2);
    assert!(
        checks
            .iter()
            .all(|c| c.question.is_some_and(|c| c("approve?")))
    );
}

#[test]
fn a_goal_held_back_by_a_question_goes_in_after_the_answer() {
    let mut h = on_goal("Ship it.");
    save_goal(&mut h, "Test it.");
    typed(&h);
    question_held(&mut h);
    assert_eq!(typed(&h), []);
    assert_eq!(note(&h), None);
    say(&mut h, "needs-input");
    assert_eq!(note(&h), Some(WAITS));
    say(&mut h, "busy");
    assert_eq!(typed(&h), [interrupt("/goal Test it.")]);
}

#[test]
fn a_clear_held_back_by_a_question_goes_in_after_the_answer() {
    let mut h = on_goal("Ship it.");
    save_with(&mut h, |d| d.goal = false);
    typed(&h);
    question_held(&mut h);
    assert_eq!(typed(&h), []);
    assert_eq!(row(&h).unwrap().state, GoalState::Removed);
    say(&mut h, "needs-input");
    say(&mut h, "busy");
    assert_eq!(typed(&h), [paste("/goal clear")]);
    assert_eq!(row(&h), None);
}

#[test]
fn a_goal_turned_off_while_starting_is_cleared() {
    let mut h = with_goal("Ship it.");
    h.start(A);
    save_with(&mut h, |d| d.goal = false);
    say(&mut h, "session-start");
    typed(&h);
    goal_says(&mut h, "active");
    assert_eq!(typed(&h), [paste("/goal clear")]);
    assert_eq!(row(&h), None);
}
