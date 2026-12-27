//! Following a goal to its end (TD §5.9).

use super::*;
use crate::adapter::HookCoverage;
use crate::cli_kind::CliKind;
use crate::launch::WindowId;
use crate::ports::{LiveWindow, SessionRow};
use crate::restore::InterruptedFrom;
use crate::session_catalog::SessionInfo;
use crate::testkit::StubAdapter;

fn screen(h: &mut Harness, text: &str) -> Vec<Event> {
    h.input(Input::Runtime(RuntimeEvent::Screen {
        agent: n(A),
        text: text.into(),
    }))
}

fn reads(h: &Harness) -> usize {
    std::mem::take(&mut *h.call_log.lock().unwrap())
        .iter()
        .filter(|c| matches!(c, RuntimeCall::Capture(_)))
        .count()
}

fn state_and_reason(h: &Harness) -> (GoalState, Option<String>) {
    let row = row(h).unwrap();
    (row.state, row.reason)
}

/// Stops the agent and closes its window.
fn stop(h: &mut Harness) {
    let window = WindowId("@7".into());
    h.input(Input::Runtime(RuntimeEvent::Started {
        agent: n(A),
        window: window.clone(),
    }));
    h.send(Command::StopAgent { agent: n(A) });
    h.input(Input::Runtime(RuntimeEvent::WindowGone {
        agent: n(A),
        window,
    }));
    assert_eq!(h.state(A), AgentState::Stopped);
}

/// The task of the last launch.
fn launched_with(h: &Harness) -> Option<String> {
    let launches = h.claude.launches.lock().unwrap();
    launches.last().unwrap().task.clone()
}

#[test]
fn an_agent_stays_working_between_goal_turns() {
    let mut h = on_goal("Ship it.");
    let task = h.rt(A).open_task.clone().unwrap().id;
    let mut ev = hook(&mut h, "turn-end", json!({ "last_reply": "half way" }));
    ev.extend(h.tick_at(secs(2)));
    ev.extend(screen(&mut h, "GOAL active\nREST"));
    ev.extend(h.tick_at(secs(3)));
    ev.extend(say(&mut h, "busy"));
    assert_eq!(h.state(A), AgentState::Working);
    assert_eq!(moves(&ev), []);
    assert_eq!(alerts(&ev), 0);
    assert_eq!(h.rt(A).last_reply.as_deref(), Some("half way"));
    assert_eq!(h.rt(A).open_task.clone().unwrap().id, task);
}

#[test]
fn a_met_goal_on_the_screen_finishes_the_agent() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    h.tick_at(Duration::from_millis(1_500));
    assert_eq!(reads(&h), 1);
    let ev = screen(&mut h, "GOAL met\nREST");
    assert_eq!(moves(&ev), [AgentState::Finished]);
    assert_eq!(alerts(&ev), 1);
    assert_eq!(state_and_reason(&h), (GoalState::Ended, None));
    assert_eq!(note(&h), None);
}

/// The first read can land while Claude Code still runs its stop hooks.
#[test]
fn a_busy_read_after_a_turn_end_keeps_looking_for_the_verdict() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    h.tick_at(secs(2));
    screen(&mut h, "BUSY");
    reads(&h);
    h.input(Input::Runtime(RuntimeEvent::Activity {
        agent: n(A),
        at_secs: 1_002,
    }));
    h.tick_at(secs(4));
    assert_eq!(reads(&h), 1);
    screen(&mut h, "GOAL met\nREST");
    assert_eq!(h.state(A), AgentState::Finished);
}

#[test]
fn opencode_reports_met_before_its_turn_end() {
    let mut h = on_goal("Ship it.");
    let mut ev = hook(&mut h, "goal", json!({ "goal": "met" }));
    assert_eq!(h.state(A), AgentState::Working);
    ev.extend(say(&mut h, "turn-end"));
    assert_eq!(moves(&ev), [AgentState::Finished]);
    assert_eq!(alerts(&ev), 1);
    assert_eq!(state_and_reason(&h), (GoalState::Ended, None));
}

#[test]
fn a_goal_given_up_on_leaves_a_note() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    screen(&mut h, "GOAL ended the file is missing\nREST");
    assert_eq!(h.state(A), AgentState::Finished);
    assert_eq!(note(&h), Some("goal ended · the file is missing"));
    let want = (GoalState::Ended, Some("the file is missing".to_owned()));
    assert_eq!(state_and_reason(&h), want);
    stop(&mut h);
    h.start(A);
    assert_eq!(launched_with(&h), None);
    assert_eq!(note(&h), None);
}

#[test]
fn a_silent_goal_is_released_after_30_seconds() {
    for (text, want) in [
        ("REST", AgentState::Finished),
        ("GOAL active\nREST", AgentState::Finished),
        ("BUSY", AgentState::Working),
    ] {
        let mut h = on_goal("Ship it.");
        say(&mut h, "turn-end");
        h.tick_at(secs(2));
        screen(&mut h, "REST");
        h.tick_at(secs(29));
        assert_eq!(h.state(A), AgentState::Working);
        reads(&h);
        assert_eq!(h.engine.next_deadline(), Some(h.t0 + secs(30)));
        h.tick_at(secs(30));
        assert_eq!(reads(&h), 1);
        screen(&mut h, text);
        assert_eq!(h.state(A), want, "{text}");
        assert_eq!(row(&h).unwrap().state, GoalState::Active);
    }
}

/// Without a turn-end hook the screen says the turn ended, and each read at rest says it again.
#[test]
fn reads_at_rest_do_not_put_off_the_last_look() {
    let full = StubAdapter::new(CliKind::Claude);
    let mut h = up(Setup {
        org: org_with("Ship it.", true),
        claude: StubAdapter {
            coverage: HookCoverage {
                turn_end: false,
                ..full.coverage
            },
            ..full
        },
        ..Setup::default()
    });
    h.start(A);
    say(&mut h, "session-start");
    goal_says(&mut h, "active");
    for at in [2, 10, 20, 29] {
        h.tick_at(secs(at));
        screen(&mut h, "REST");
        assert_eq!(h.state(A), AgentState::Working);
    }
    h.tick_at(secs(32));
    screen(&mut h, "REST");
    assert_eq!(h.state(A), AgentState::Finished);
}

/// The goal that held the turn end is gone from `org.toml` when DuoHive opens again.
#[test]
fn a_goal_changed_while_closed_is_set_after_the_last_look() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    h.input(Input::Runtime(RuntimeEvent::Started {
        agent: n(A),
        window: WindowId("@7".into()),
    }));
    h.engine.org = org_with("Test it.", true);
    let mut again = reopened(&h);
    typed(&again);
    assert_eq!(again.state(A), AgentState::Working);
    again.tick_at(secs(30));
    screen(&mut again, "REST");
    assert_eq!(typed(&again), [paste("/goal Test it.")]);
}

#[test]
fn a_paused_goal_ends_the_work_at_its_turn_end() {
    let mut h = on_goal("Ship it.");
    hook(&mut h, "goal", json!({ "goal": "paused" }));
    assert_eq!(h.state(A), AgentState::Working);
    say(&mut h, "turn-end");
    assert_eq!(h.state(A), AgentState::Finished);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn a_goal_you_clear_yourself_is_over() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    hook(&mut h, "goal", json!({ "goal": "cleared" }));
    assert_eq!(h.state(A), AgentState::Finished);
    assert_eq!(state_and_reason(&h), (GoalState::Ended, None));
    assert_eq!(note(&h), None);
}

#[test]
fn a_declined_turn_end_goes_on_with_the_goal() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "needs-input");
    say(&mut h, "turn-end");
    assert_eq!(h.state(A), AgentState::Working);
    screen(&mut h, "GOAL met\nREST");
    assert_eq!(h.state(A), AgentState::Finished);
}

#[test]
fn turning_the_goal_off_between_turns_finishes_the_agent() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    save_with(&mut h, |d| d.goal = false);
    assert_eq!(typed(&h), [paste("/goal clear")]);
    assert_eq!(h.state(A), AgentState::Finished);
}

#[test]
fn a_replacement_that_fails_after_the_turn_ended_finishes_the_agent() {
    let mut h = on_goal("Ship it.");
    save_goal(&mut h, "Test it.");
    say(&mut h, "turn-end");
    h.tick_at(secs(5));
    assert_eq!(h.state(A), AgentState::Working);
    screen(&mut h, "GOAL active\nREST");
    assert_eq!(h.state(A), AgentState::Finished);
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
}

#[test]
fn messages_wait_until_the_goal_ends() {
    let mut h = on_goal("Ship it.");
    message(&mut h, "how is it going?");
    say(&mut h, "turn-end");
    h.tick_at(secs(3));
    assert_eq!(typed(&h), []);
    screen(&mut h, "GOAL met\nREST");
    assert_eq!(typed(&h), [paste("how is it going?")]);
}

#[test]
fn stopping_mid_goal_sets_it_again_at_the_next_start() {
    let mut h = on_goal("Ship it.");
    stop(&mut h);
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
    h.start(A);
    assert_eq!(launched_with(&h).as_deref(), Some("/goal Ship it."));
}

#[test]
fn a_met_goal_is_not_set_again_until_it_changes() {
    let mut h = on_goal("Ship it.");
    say(&mut h, "turn-end");
    screen(&mut h, "GOAL met\nREST");
    stop(&mut h);
    h.start(A);
    assert_eq!(launched_with(&h), None);
    stop(&mut h);
    save_goal(&mut h, "Test it.");
    h.start(A);
    assert_eq!(launched_with(&h).as_deref(), Some("/goal Test it."));
}

/// DuoHive again, on `h`'s store, with the agent's window still open.
fn reopened(h: &Harness) -> Harness {
    let mut again = Setup {
        org: h.engine.org.clone(),
        store: h.store.clone(),
        ..Setup::default()
    }
    .build();
    again.engine.start_up();
    again.input(Input::Runtime(RuntimeEvent::Inventory(vec![LiveWindow {
        agent: n(A),
        window: WindowId("@7".into()),
        activity_secs: 900,
        dead: None,
    }])));
    again
}

#[test]
fn a_goal_met_while_closed_settles_after_restart() {
    let mut h = on_goal("Ship it.");
    h.input(Input::Runtime(RuntimeEvent::Started {
        agent: n(A),
        window: WindowId("@7".into()),
    }));
    let mut again = reopened(&h);
    assert_eq!(again.state(A), AgentState::Working);
    again.tick_at(secs(2));
    assert_eq!(reads(&again), 1);
    screen(&mut again, "GOAL met\nREST");
    assert_eq!(again.state(A), AgentState::Finished);
    assert_eq!(row(&again).unwrap().state, GoalState::Ended);
    assert_eq!(typed(&again), []);
}

/// An agent interrupted by a restart while its goal was active, its window gone.
fn interrupted() -> Harness {
    let h = on_goal("Ship it.");
    let mut marked: SessionRow = h.store.state.lock().unwrap().sessions[&n(A)].clone();
    marked.status.state = AgentState::Stopped;
    marked.token = None;
    marked.cli_session_id = Some("ses_1".into());
    marked.interrupted_from = Some(InterruptedFrom::Working);
    let store = h.store.clone();
    store.state.lock().unwrap().sessions.insert(n(A), marked);
    up(Setup {
        org: h.engine.org.clone(),
        store,
        ..Setup::default()
    })
}

fn listed(h: &mut Harness, sessions: Vec<SessionInfo>) {
    h.input(Input::SessionsListed {
        agent: n(A),
        result: Ok(sessions),
    });
}

/// The session billing-api ran before.
fn session() -> SessionInfo {
    SessionInfo {
        id: "ses_1".into(),
        title: "Ship it.".into(),
        updated_ms: 0,
        branch: None,
        size_bytes: 0,
        dir: "/home/me/code/billing".into(),
        worktree: None,
        in_use_by: None,
    }
}

#[test]
fn a_restored_agent_keeps_its_active_goal() {
    let mut h = interrupted();
    listed(&mut h, vec![session()]);
    let spec = h.claude.launches.lock().unwrap().last().unwrap().clone();
    assert_eq!(spec.resume.unwrap().session_id, "ses_1");
    assert_eq!(spec.task, None);
    typed(&h);
    say(&mut h, "session-start");
    assert_eq!(h.state(A), AgentState::Idle);
    assert_eq!(typed(&h), []);
    assert_eq!(row(&h).unwrap().state, GoalState::Active);
}

#[test]
fn an_agent_that_cannot_be_resumed_starts_on_its_goal_again() {
    let mut h = interrupted();
    listed(&mut h, Vec::new());
    assert_eq!(row(&h).unwrap().state, GoalState::Pending);
    h.start(A);
    assert_eq!(launched_with(&h).as_deref(), Some("/goal Ship it."));
}

#[test]
fn a_fresh_start_of_an_interrupted_agent_sets_the_goal_again() {
    let mut h = interrupted();
    h.start(A);
    assert_eq!(launched_with(&h).as_deref(), Some("/goal Ship it."));
}

/// A CLI with `/goal` off shows nothing after its start hook.
#[test]
fn a_goal_the_cli_ignores_at_launch_is_noted() {
    let mut h = with_goal("Ship it.");
    h.start(A);
    say(&mut h, "session-start");
    h.tick_at(secs(14));
    assert_eq!(note(&h), None);
    h.tick_at(secs(15));
    let want = "couldn't set the goal · no sign it started";
    assert_eq!(note(&h), Some(want));
    screen(&mut h, "REST");
    assert_eq!(h.state(A), AgentState::Finished);
}

/// Claude Code brings its goal back with the session.
#[test]
fn a_goal_turned_off_while_stopped_is_cleared_when_its_session_is_resumed() {
    let mut h = on_goal("Ship it.");
    stop(&mut h);
    save_with(&mut h, |d| d.goal = false);
    assert_eq!(state_and_reason(&h), (GoalState::Removed, None));
    // Kept while DuoHive is closed.
    let mut h = up(Setup {
        org: h.engine.org.clone(),
        store: h.store.clone(),
        ..Setup::default()
    });
    h.send(Command::ListSessions { agent: n(A) });
    listed(&mut h, vec![session()]);
    h.send(Command::ResumeSession {
        agent: n(A),
        session_id: "ses_1".into(),
    });
    typed(&h);
    say(&mut h, "session-start");
    assert_eq!(typed(&h), [paste("/goal clear")]);
    assert_eq!(row(&h), None);
}

#[test]
fn a_goal_turned_off_while_stopped_is_forgotten_at_a_fresh_start() {
    let mut h = on_goal("Ship it.");
    stop(&mut h);
    save_with(&mut h, |d| d.goal = false);
    h.start(A);
    assert_eq!(row(&h), None);
    typed(&h);
    say(&mut h, "session-start");
    assert_eq!(typed(&h), []);
}
