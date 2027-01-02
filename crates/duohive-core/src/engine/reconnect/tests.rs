//! Tests for reconnect at start-up: Task 15 (Review Focus 3; D9, D22, D26).

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::Duration;

use super::super::Input;
use super::super::harness::{Harness, Setup, T0, test_org};
use crate::cli_kind::CliKind;
use crate::event::{Event, Snapshot};
use crate::hook::HookMessage;
use crate::launch::{Token, WindowId};
use crate::org::Org;
use crate::ports::{LiveWindow, OrgFileError, RuntimeEvent, SessionRow};
use crate::restore::{InterruptedFrom, ViewState};
use crate::settings::Settings;
use crate::status::{AgentState, Status};
use crate::testkit::{RuntimeCall, n};
use crate::time::Millis;
use crate::validate::DirStatus;

/// The token restored rows carry.
fn token(agent: &str) -> String {
    format!("tok-{agent}")
}

/// A session row for `agent` in `state` since `since`, on `window`.
fn row(agent: &str, state: AgentState, window: Option<&str>, since: Millis) -> SessionRow {
    SessionRow {
        agent: n(agent),
        token: Some(Token(token(agent))),
        window: window.map(|w| WindowId(w.into())),
        status: Status {
            state,
            quiet: false,
            quiet_since: None,
            from_screen: false,
            since,
            error: None,
            waiting_on: None,
        },
        last_reply: Some("earlier reply".into()),
        task_at_launch: true,
        saw_end_hook: false,
        last_task: Some("fix the login".into()),
        worktree: None,
        launched_as_duo: false,
        cli_session_id: None,
        interrupted_from: None,
        cli: None,
    }
}

fn put(h: &Harness, row: SessionRow) {
    let mut st = h.store.state.lock().unwrap();
    st.sessions.insert(row.agent.clone(), row);
}

fn queue(h: &Harness, agent: &str, event: &str, payload: serde_json::Value) {
    h.store
        .state
        .lock()
        .unwrap()
        .pending
        .push(message(agent, event, payload));
}

fn message(agent: &str, event: &str, payload: serde_json::Value) -> HookMessage {
    HookMessage {
        sent_at_ms: 0,
        token: token(agent),
        agent: agent.into(),
        event: event.into(),
        payload,
    }
}

fn live(agent: &str, window: &str, activity_secs: u64) -> LiveWindow {
    LiveWindow {
        agent: n(agent),
        window: WindowId(window.into()),
        dead: None,
        activity_secs,
    }
}

fn dead(agent: &str, window: &str, status: Option<i32>) -> LiveWindow {
    LiveWindow {
        agent: n(agent),
        window: WindowId(window.into()),
        dead: Some(status),
        activity_secs: 0,
    }
}

fn inventory(h: &mut Harness, windows: Vec<LiveWindow>) -> Vec<Event> {
    h.input(Input::Runtime(RuntimeEvent::Inventory(windows)))
}

/// The `Snapshot` `start_up` emits; panics when there is none.
fn snapshot_of(ev: &[Event]) -> Snapshot {
    ev.iter()
        .find_map(|e| match e {
            Event::Snapshot(s) => Some((**s).clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no Snapshot in {ev:?}"))
}

fn deleted(h: &Harness) -> Vec<String> {
    let st = h.store.state.lock().unwrap();
    st.deleted_sessions
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn has_row(h: &Harness, agent: &str) -> bool {
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .contains_key(&n(agent))
}

fn marked(h: &Harness) -> Vec<Org> {
    h.store.state.lock().unwrap().marked_last_good.clone()
}

fn kills(h: &Harness) -> Vec<RuntimeCall> {
    h.calls()
        .into_iter()
        .filter(|c| matches!(c, RuntimeCall::Kill(..)))
        .collect()
}

/// The states `agent` moved through in `ev`.
fn moves(ev: &[Event], agent: &str) -> Vec<AgentState> {
    ev.iter()
        .filter_map(|e| match e {
            Event::AgentStatusChanged { agent: a, status } if *a == n(agent) => Some(status.state),
            _ => None,
        })
        .collect()
}

const TWO_MIN: Duration = Duration::from_secs(120);

#[test]
fn reconnect_restores_live_sessions() {
    let mut h = Harness::new();
    let since = Millis(T0.0 - 120_000);
    put(
        &h,
        row("auth-service", AgentState::Working, Some("@1"), since),
    );
    let snap = snapshot_of(&h.engine.start_up());
    assert_eq!(
        snap.agents[&n("auth-service")].status.state,
        AgentState::Working
    );
    assert_eq!(
        snap.agents[&n("auth-service")].last_reply.as_deref(),
        Some("earlier reply")
    );
    assert!(h.calls().contains(&RuntimeCall::Inventory));
    h.at(TWO_MIN);
    let ev = inventory(&mut h, vec![live("auth-service", "@1", 900)]);
    assert_eq!(moves(&ev, "auth-service"), vec![]);
    let rt = h.rt("auth-service");
    assert_eq!(rt.status.state, AgentState::Working);
    assert_eq!(rt.status.since, since);
    assert_eq!(rt.last_activity_secs, Some(900));
    assert_eq!(rt.window, Some(WindowId("@1".into())));
    assert_eq!(rt.token, Some(Token(token("auth-service"))));
    assert_eq!(rt.last_task.as_deref(), Some("fix the login"));
    assert!(kills(&h).is_empty());
}

#[test]
fn reconnect_dead_pane_applies_exit_rules() {
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    h.engine.start_up();
    inventory(&mut h, vec![dead("auth-service", "@1", Some(1))]);
    let status = &h.rt("auth-service").status;
    assert_eq!(status.state, AgentState::Errored);
    assert_eq!(
        status.error.as_deref(),
        Some("exited unexpectedly (code 1)")
    );
    assert_eq!(
        kills(&h),
        vec![RuntimeCall::Kill(n("auth-service"), WindowId("@1".into()))]
    );
}

#[test]
fn reconnect_missing_window_marks_stopped() {
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    h.engine.start_up();
    let ev = inventory(&mut h, vec![]);
    assert_eq!(moves(&ev, "auth-service"), vec![AgentState::Stopped]);
    assert_eq!(h.rt("auth-service").status.error, None);
    assert!(!has_row(&h, "auth-service"));
    assert!(deleted(&h).contains(&"auth-service".to_owned()));
    assert!(h.engine.needs_you().is_empty());
}

#[test]
fn reconnect_replays_pending_hooks_in_order() {
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Idle, Some("@1"), T0));
    queue(&h, "auth-service", "busy", serde_json::json!({}));
    queue(
        &h,
        "auth-service",
        "turn-end",
        serde_json::json!({"last_reply": "all green"}),
    );
    h.engine.start_up();
    let ev = inventory(&mut h, vec![live("auth-service", "@1", 900)]);
    assert_eq!(
        moves(&ev, "auth-service"),
        vec![AgentState::Working, AgentState::Finished]
    );
    assert_eq!(
        h.rt("auth-service").last_reply.as_deref(),
        Some("all green")
    );
    assert!(h.store.state.lock().unwrap().pending.is_empty());
}

#[test]
fn live_hooks_wait_for_the_replay() {
    let mut h = Harness::new();
    put(&h, row("squad-1", AgentState::Idle, Some("@3"), T0));
    queue(&h, "squad-1", "busy", serde_json::json!({}));
    h.engine.start_up();
    let early = h.input(Input::Hook(message(
        "squad-1",
        "turn-end",
        serde_json::json!({}),
    )));
    assert_eq!(early, vec![]);
    assert_eq!(h.state("squad-1"), AgentState::Idle);
    let ev = inventory(&mut h, vec![live("squad-1", "@3", 900)]);
    assert_eq!(
        moves(&ev, "squad-1"),
        vec![AgentState::Working, AgentState::Finished]
    );
    assert_eq!(h.state("squad-1"), AgentState::Finished);
    // After Reconnected, hooks apply as they arrive.
    let later = h.input(Input::Hook(message(
        "squad-1",
        "busy",
        serde_json::json!({}),
    )));
    assert_eq!(moves(&later, "squad-1"), vec![AgentState::Working]);
}

#[test]
fn reconnect_clean_exit_while_closed_is_stopped() {
    let mut h = Harness::new();
    assert!(h.claude.coverage.session_end);
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    queue(&h, "auth-service", "turn-end", serde_json::json!({}));
    queue(&h, "auth-service", "session-end", serde_json::json!({}));
    h.engine.start_up();
    let ev = inventory(&mut h, vec![dead("auth-service", "@1", Some(0))]);
    assert_eq!(
        moves(&ev, "auth-service"),
        vec![AgentState::Finished, AgentState::Stopped]
    );
    assert_eq!(h.rt("auth-service").status.error, None);
    assert!(!has_row(&h, "auth-service"));
}

#[test]
fn reconnect_does_not_mark_quiet_immediately() {
    let mut h = Harness::new();
    let ten_min_ago = Millis(T0.0 - 600_000);
    put(
        &h,
        row("auth-service", AgentState::Working, Some("@1"), ten_min_ago),
    );
    h.engine.start_up();
    inventory(
        &mut h,
        vec![live("auth-service", "@1", ten_min_ago.0 / 1000)],
    );
    h.tick_at(Duration::from_secs(1));
    assert!(!h.rt("auth-service").status.quiet);
    h.tick_at(Duration::from_secs(300));
    let status = &h.rt("auth-service").status;
    assert!(status.quiet);
    assert_eq!(status.quiet_since, Some(T0));
}

#[test]
fn start_up_does_not_probe_directories() {
    let mut h = Setup {
        dirs: HashMap::from([("/home/me/code/auth".into(), DirStatus::Missing)]),
        ..Setup::default()
    }
    .build();
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    let snap = snapshot_of(&h.engine.start_up());
    inventory(&mut h, vec![live("auth-service", "@1", 900)]);
    assert_eq!(h.dir_probes.load(Ordering::SeqCst), 0);
    assert_eq!(snap.agents[&n("auth-service")].problem, None);
    assert_eq!(h.engine.snapshot().agents[&n("auth-service")].problem, None);
}

#[test]
fn reconnect_keeps_errored_agents_errored() {
    let mut h = Harness::new();
    let mut errored = row("auth-service", AgentState::Errored, Some("@1"), T0);
    errored.status.error = Some("exited unexpectedly (code 1)".into());
    put(&h, errored);
    h.engine.start_up();
    let ev = inventory(&mut h, vec![]);
    let status = &h.rt("auth-service").status;
    assert_eq!(status.state, AgentState::Errored);
    assert_eq!(
        status.error.as_deref(),
        Some("exited unexpectedly (code 1)")
    );
    assert!(has_row(&h, "auth-service"));
    let needs: Vec<_> = h.engine.needs_you().into_iter().map(|i| i.agent).collect();
    assert_eq!(needs, vec![n("auth-service")]);
    assert!(ev.contains(&Event::NeedsYouChanged(h.engine.needs_you())));
}

#[test]
fn reconnect_takes_the_window_the_inventory_reports() {
    // The row was saved before `Started` arrived: no window recorded.
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Starting, None, T0));
    h.engine.start_up();
    inventory(&mut h, vec![live("auth-service", "@4", 900)]);
    assert_eq!(h.rt("auth-service").window, Some(WindowId("@4".into())));
    let saved = h.store.state.lock().unwrap().sessions[&n("auth-service")].clone();
    assert_eq!(saved.window, Some(WindowId("@4".into())));
}

#[test]
fn restored_starting_agent_still_times_out() {
    let mut h = Harness::new();
    put(
        &h,
        row("auth-service", AgentState::Starting, Some("@1"), T0),
    );
    h.engine.start_up();
    inventory(&mut h, vec![live("auth-service", "@1", 900)]);
    h.tick_at(Duration::from_secs(120));
    let status = &h.rt("auth-service").status;
    assert_eq!(status.state, AgentState::Errored);
    assert_eq!(status.error.as_deref(), Some("not ready within 120s"));
}

#[test]
fn reconnecting_count_then_reconnected() {
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    put(&h, row("squad-2", AgentState::Finished, Some("@2"), T0));
    put(&h, row("pay-qa", AgentState::Stopped, None, T0));
    let snap = snapshot_of(&h.engine.start_up());
    assert_eq!(snap.reconnecting, 2);
    assert_eq!(h.engine.snapshot().reconnecting, 2);
    let ev = inventory(
        &mut h,
        vec![live("auth-service", "@1", 900), live("squad-2", "@2", 900)],
    );
    assert_eq!(ev.last(), Some(&Event::Reconnected));
    assert!(matches!(ev[ev.len() - 2], Event::NeedsYouChanged(_)));
    assert_eq!(h.engine.snapshot().reconnecting, 0);
    // A later inventory is not a reconnect.
    assert_eq!(inventory(&mut h, vec![]), vec![]);
    assert_eq!(h.state("auth-service"), AgentState::Working);
}

#[test]
fn unknown_windows_are_left_alone() {
    let mut h = Harness::new();
    h.engine.start_up();
    let ev = inventory(
        &mut h,
        vec![
            live("squad-3", "@7", 900),
            live("stranger", "@8", 900),
            dead("squad-2", "@9", Some(1)),
        ],
    );
    assert!(kills(&h).is_empty(), "{:?}", h.calls());
    assert!(!h.calls().iter().any(|c| matches!(c, RuntimeCall::Stop(..))));
    assert_eq!(h.state("squad-3"), AgentState::Stopped);
    assert_eq!(h.state("squad-2"), AgentState::Stopped);
    assert_eq!(ev.last(), Some(&Event::Reconnected));
}

#[test]
fn session_for_deleted_agent_is_dropped() {
    let mut h = Harness::new();
    put(&h, row("gone-agent", AgentState::Working, Some("@5"), T0));
    let snap = snapshot_of(&h.engine.start_up());
    assert!(!snap.agents.contains_key(&n("gone-agent")));
    inventory(&mut h, vec![]);
    assert_eq!(deleted(&h), vec!["gone-agent".to_owned()]);
    assert!(!h.engine.snapshot().agents.contains_key(&n("gone-agent")));
    assert_eq!(h.engine.org, test_org());
    assert_eq!(marked(&h), vec![test_org()]);
}

#[test]
fn hooks_for_a_dropped_agent_are_dropped() {
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    queue(&h, "auth-service", "turn-end", serde_json::json!({}));
    h.engine.start_up();
    let ev = inventory(&mut h, vec![]);
    assert_eq!(moves(&ev, "auth-service"), vec![AgentState::Stopped]);
}

#[test]
fn restored_stopped_rows_are_deleted() {
    // Stopped means no row: a stale one goes at start-up, token and all.
    let mut h = Harness::new();
    put(&h, row("pay-qa", AgentState::Stopped, None, T0));
    put(&h, row("gone-agent", AgentState::Stopped, None, T0));
    h.engine.start_up();
    assert!(!has_row(&h, "pay-qa"));
    assert!(!has_row(&h, "gone-agent"));
    assert_eq!(h.rt("pay-qa").token, None);
    inventory(&mut h, vec![live("pay-qa", "@6", 900)]);
    assert!(
        !has_row(&h, "pay-qa"),
        "a stopped agent's row is never saved"
    );
    assert_eq!(h.state("pay-qa"), AgentState::Stopped);
}

#[test]
fn connection_lost_before_the_inventory_ends_the_reconnect() {
    let mut h = Harness::new();
    put(&h, row("auth-service", AgentState::Working, Some("@1"), T0));
    put(&h, row("gone-agent", AgentState::Working, Some("@5"), T0));
    queue(&h, "auth-service", "turn-end", serde_json::json!({}));
    h.engine.start_up();
    let early = h.input(Input::Hook(message(
        "auth-service",
        "busy",
        serde_json::json!({}),
    )));
    assert_eq!(early, vec![]);
    let ev = h.input(Input::Runtime(RuntimeEvent::ConnectionLost {
        reason: "server exited".into(),
    }));
    // Queued hooks, then the buffered live one, then the loss.
    assert_eq!(
        moves(&ev, "auth-service"),
        vec![
            AgentState::Finished,
            AgentState::Working,
            AgentState::Errored
        ]
    );
    assert_eq!(
        h.rt("auth-service").status.error.as_deref(),
        Some("tmux server exited")
    );
    assert_eq!(ev.last(), Some(&Event::Reconnected));
    assert_eq!(h.engine.snapshot().reconnecting, 0);
    // The server took every window with it: the orphan's row goes.
    assert_eq!(deleted(&h), vec!["gone-agent".to_owned()]);
    assert_eq!(marked(&h), vec![test_org()]);
    // Reconnect is over: a late inventory is ignored.
    assert_eq!(
        inventory(&mut h, vec![live("auth-service", "@1", 900)]),
        vec![]
    );
    assert_eq!(h.state("auth-service"), AgentState::Errored);
}

mod org_switch;

#[test]
fn reconnect_restores_cli_session_id() {
    let mut h = Harness::new();
    let mut r = row("pay-qa", AgentState::Idle, Some("@1"), Millis(0));
    r.cli_session_id = Some("ses-1".into());
    h.engine.restore(r);
    assert_eq!(h.rt("pay-qa").cli_session_id.as_deref(), Some("ses-1"));
}

/// A row of an agent whose session can be resumed: it has a CLI session id.
fn resumable(agent: &str, state: AgentState) -> SessionRow {
    SessionRow {
        cli_session_id: Some("ses_abc123".into()),
        ..row(agent, state, Some("@1"), T0)
    }
}

/// The row saved for `agent`, if any.
fn saved(h: &Harness, agent: &str) -> Option<SessionRow> {
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .get(&n(agent))
        .cloned()
}

#[test]
fn working_agent_with_no_window_is_kept_marked() {
    for (state, mark) in [
        (AgentState::Working, InterruptedFrom::Working),
        (AgentState::Waiting, InterruptedFrom::Waiting),
        (AgentState::Starting, InterruptedFrom::Starting),
    ] {
        let mut h = Harness::new();
        put(&h, resumable("auth-service", state));
        h.engine.start_up();
        let ev = inventory(&mut h, Vec::new());
        assert_eq!(h.state("auth-service"), AgentState::Stopped, "{state:?}");
        assert_eq!(h.rt("auth-service").status.error, None);
        assert!(
            !ev.iter()
                .any(|e| matches!(e, Event::CommandRejected { .. })),
            "{ev:?}"
        );
        let kept = saved(&h, "auth-service").unwrap_or_else(|| panic!("no row for {state:?}"));
        assert_eq!(kept.interrupted_from, Some(mark));
        assert_eq!(kept.status.state, AgentState::Stopped);
        assert_eq!(kept.cli_session_id.as_deref(), Some("ses_abc123"));
        assert!(h.engine.needs_you().is_empty());
    }
}

#[test]
fn idle_finished_and_missing_session_id_are_deleted() {
    let mut h = Harness::new();
    put(&h, resumable("auth-service", AgentState::Idle));
    put(&h, resumable("billing-api", AgentState::Finished));
    put(
        &h,
        SessionRow {
            cli_session_id: None,
            ..resumable("pay-qa", AgentState::Working)
        },
    );
    h.engine.start_up();
    inventory(&mut h, Vec::new());
    for agent in ["auth-service", "billing-api", "pay-qa"] {
        assert!(!has_row(&h, agent), "{agent}");
        assert_eq!(h.rt(agent).interrupted_from, None, "{agent}");
    }
}

#[test]
fn setting_off_deletes_the_row() {
    let mut h = Setup {
        settings: Settings {
            resume_after_restart: false,
            ..Settings::default()
        },
        ..Setup::default()
    }
    .build();
    put(&h, resumable("auth-service", AgentState::Working));
    h.engine.start_up();
    inventory(&mut h, Vec::new());
    assert_eq!(h.state("auth-service"), AgentState::Stopped);
    assert!(!has_row(&h, "auth-service"));
}

#[test]
fn setting_off_clears_retained_marks() {
    let mut h = Setup {
        settings: Settings {
            resume_after_restart: false,
            ..Settings::default()
        },
        ..Setup::default()
    }
    .build();
    put(
        &h,
        SessionRow {
            interrupted_from: Some(InterruptedFrom::Working),
            window: None,
            ..resumable("auth-service", AgentState::Stopped)
        },
    );
    h.engine.start_up();
    inventory(&mut h, Vec::new());
    assert!(!has_row(&h, "auth-service"));
    assert_eq!(h.rt("auth-service").interrupted_from, None);
}

#[test]
fn marked_stopped_row_survives_a_second_start() {
    let mut h = Harness::new();
    put(
        &h,
        SessionRow {
            interrupted_from: Some(InterruptedFrom::Waiting),
            window: None,
            ..resumable("auth-service", AgentState::Stopped)
        },
    );
    h.engine.start_up();
    inventory(&mut h, Vec::new());
    assert_eq!(h.state("auth-service"), AgentState::Stopped);
    assert_eq!(
        h.rt("auth-service").interrupted_from,
        Some(InterruptedFrom::Waiting)
    );
    let kept = saved(&h, "auth-service").expect("row kept");
    assert_eq!(kept.interrupted_from, Some(InterruptedFrom::Waiting));
}

#[test]
fn marked_row_of_an_unknown_agent_is_deleted() {
    let mut h = Harness::new();
    put(
        &h,
        SessionRow {
            interrupted_from: Some(InterruptedFrom::Working),
            window: None,
            ..resumable("ghost", AgentState::Stopped)
        },
    );
    h.engine.start_up();
    let ev = inventory(&mut h, Vec::new());
    assert!(!has_row(&h, "ghost"));
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::CommandRejected { .. })),
        "{ev:?}"
    );
}

#[test]
fn starting_clears_the_mark() {
    let mut h = Harness::new();
    put(
        &h,
        SessionRow {
            interrupted_from: Some(InterruptedFrom::Working),
            window: None,
            ..resumable("pay-qa", AgentState::Stopped)
        },
    );
    h.engine.start_up();
    inventory(&mut h, Vec::new());
    h.start("pay-qa");
    assert_eq!(h.rt("pay-qa").interrupted_from, None);
    assert_eq!(saved(&h, "pay-qa").expect("row").interrupted_from, None);
}

#[test]
fn stopping_a_resumed_agent_deletes_the_row() {
    let mut h = Harness::new();
    put(
        &h,
        SessionRow {
            interrupted_from: Some(InterruptedFrom::Working),
            window: None,
            ..resumable("pay-qa", AgentState::Stopped)
        },
    );
    h.engine.start_up();
    inventory(&mut h, Vec::new());
    h.start("pay-qa");
    h.force_errored("pay-qa", "exited unexpectedly (code 1)", Some("@3"));
    h.send(crate::command::Command::StopAgent { agent: n("pay-qa") });
    assert_eq!(h.state("pay-qa"), AgentState::Stopped);
    assert!(!has_row(&h, "pay-qa"));
}

fn some_view_state() -> ViewState {
    ViewState {
        folded: [crate::org::NodeKey::Team(
            crate::names::NodeName::parse("Payments").unwrap(),
        )]
        .into(),
        selected: crate::org::NodeKey::Agent(n("pay-qa")),
    }
}

#[test]
fn save_view_state_command_writes_the_store() {
    let mut h = Harness::new();
    let v = some_view_state();
    let ev = h.send(crate::command::Command::SaveViewState(v.clone()));
    assert!(ev.is_empty(), "{ev:?}");
    assert_eq!(h.store.state.lock().unwrap().view_state, Some(v));
}

#[test]
fn a_failed_write_is_reported_not_fatal() {
    let mut h = Harness::new();
    h.store.state.lock().unwrap().fail_next_save = true;
    let ev = h.send(crate::command::Command::SaveViewState(some_view_state()));
    assert!(
        matches!(ev.as_slice(), [Event::CommandRejected { reason }] if reason.starts_with("couldn't save state: ")),
        "{ev:?}"
    );
    let v = some_view_state();
    let ev = h.send(crate::command::Command::SaveViewState(v.clone()));
    assert!(ev.is_empty(), "{ev:?}");
    assert_eq!(h.store.state.lock().unwrap().view_state, Some(v));
}

#[test]
fn snapshot_carries_the_stored_view_state() {
    let mut h = Harness::new();
    assert_eq!(snapshot_of(&h.engine.start_up()).view_state, None);
    let mut h = Harness::new();
    let v = some_view_state();
    h.store.state.lock().unwrap().view_state = Some(v.clone());
    assert_eq!(snapshot_of(&h.engine.start_up()).view_state, Some(v));
}

#[test]
fn a_marked_row_waits_for_the_next_start_when_the_runtime_is_lost() {
    let mut h = Harness::new();
    put(
        &h,
        SessionRow {
            interrupted_from: Some(InterruptedFrom::Working),
            window: None,
            ..resumable("auth-service", AgentState::Stopped)
        },
    );
    h.engine.start_up();
    let ev = h.input(Input::Runtime(RuntimeEvent::ConnectionLost {
        reason: "tmux server gone".into(),
    }));
    // Nothing is queued against a lost runtime, and the mark and row stay for the next start.
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::RestoreProgress { .. })),
        "{ev:?}"
    );
    assert!(h.session_requests.lock().unwrap().is_empty());
    let kept = saved(&h, "auth-service").expect("row kept");
    assert_eq!(kept.interrupted_from, Some(InterruptedFrom::Working));
}

#[test]
fn a_restored_session_keeps_the_cli_it_was_launched_on() {
    let mut h = Harness::new();
    for (agent, cli) in [
        ("auth-service", Some(CliKind::Opencode)),
        ("billing-api", None),
    ] {
        let row = SessionRow {
            cli,
            ..row(agent, AgentState::Idle, Some("@1"), T0)
        };
        put(&h, row);
    }
    let snap = snapshot_of(&h.engine.start_up());
    assert_eq!(
        snap.agents[&n("auth-service")].cli,
        Some(CliKind::Opencode),
        "the org says Claude Code"
    );
    assert_eq!(
        snap.agents[&n("billing-api")].cli,
        None,
        "unknown stays unknown"
    );
}
