//! Tests for the restore queue (TD §5.7; RR.5).

use std::path::PathBuf;

use super::super::Input;
use super::super::harness::{Harness, Setup};
use super::super::lifecycle::not_found;
use crate::adapter::CliPresence;
use crate::cli_kind::CliKind;
use crate::command::{AgentDraft, Command, OrgEdit};
use crate::event::Event;
use crate::launch::ResumeTarget;
use crate::org::NodeKey;
use crate::ports::{LiveWindow, RuntimeEvent, SessionRow};
use crate::restore::InterruptedFrom;
use crate::session_catalog::{CatalogError, SessionInfo};
use crate::status::{AgentState, Status, Trigger};
use crate::testkit::{StubAdapter, n};

/// The saved session id of `agent`.
fn id(agent: &str) -> String {
    format!("ses_{agent}")
}

/// A stopped row marked as interrupted while working.
fn marked(agent: &str) -> SessionRow {
    SessionRow {
        agent: n(agent),
        token: None,
        window: None,
        status: Status {
            state: AgentState::Stopped,
            quiet: false,
            quiet_since: None,
            from_screen: false,
            since: crate::engine::harness::T0,
            error: None,
            waiting_on: None,
        },
        last_reply: None,
        task_at_launch: true,
        saw_end_hook: false,
        last_task: Some("fix it".into()),
        worktree: None,
        launched_as_duo: false,
        cli_session_id: Some(id(agent)),
        interrupted_from: Some(InterruptedFrom::Working),
        cli: None,
    }
}

/// Starts `h` with a marked row for each of `agents`; returns the events of the inventory.
fn restoring_on(mut h: Harness, agents: &[&str]) -> (Harness, Vec<Event>) {
    for a in agents {
        let row = marked(a);
        h.store
            .state
            .lock()
            .unwrap()
            .sessions
            .insert(row.agent.clone(), row);
    }
    h.engine.start_up();
    let ev = h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    (h, ev)
}

fn restoring(agents: &[&str]) -> (Harness, Vec<Event>) {
    restoring_on(Harness::new(), agents)
}

/// The agents the catalog was asked about, in order.
fn requested(h: &Harness) -> Vec<String> {
    h.session_requests
        .lock()
        .unwrap()
        .iter()
        .map(|r| r.agent.to_string())
        .collect()
}

fn session(agent: &str) -> SessionInfo {
    SessionInfo {
        id: id(agent),
        title: "t".into(),
        updated_ms: 1,
        branch: None,
        size_bytes: 0,
        dir: PathBuf::from("/home/me/code/x"),
        worktree: None,
        in_use_by: None,
    }
}

fn answer(
    h: &mut Harness,
    agent: &str,
    result: Result<Vec<SessionInfo>, CatalogError>,
) -> Vec<Event> {
    h.input(Input::SessionsListed {
        agent: n(agent),
        result,
    })
}

fn progress(ev: &[Event]) -> Vec<(u32, u32)> {
    ev.iter()
        .filter_map(|e| match e {
            Event::RestoreProgress { total, done } => Some((*total, *done)),
            _ => None,
        })
        .collect()
}

fn row_of(h: &Harness, agent: &str) -> Option<SessionRow> {
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .get(&n(agent))
        .cloned()
}

fn picker_events(ev: &[Event]) -> bool {
    ev.iter().any(|e| {
        matches!(
            e,
            Event::SessionsListed { .. } | Event::SessionsUnreadable { .. }
        )
    })
}

fn duo(h: &Harness) -> String {
    h.engine.org.duo.name.to_string()
}

#[test]
fn queue_is_duo_first_then_tree_order() {
    let mut h = Harness::new();
    let d = duo(&h);
    let names = ["squad-1", "pay-qa", d.as_str(), "auth-service"];
    for a in names {
        let row = marked(a);
        h.store
            .state
            .lock()
            .unwrap()
            .sessions
            .insert(row.agent.clone(), row);
    }
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    for agent in requested(&h) {
        answer(&mut h, &agent, Ok(Vec::new()));
    }
    // Every agent was asked about once; Duo first, the rest in tree order.
    assert_eq!(
        requested(&h),
        vec![d.as_str(), "auth-service", "pay-qa", "squad-1"]
    );
}

#[test]
fn at_most_three_are_in_flight() {
    let (mut h, _) = restoring(&[
        "auth-service",
        "billing-api",
        "pay-qa",
        "squad-1",
        "squad-2",
    ]);
    assert_eq!(requested(&h), vec!["auth-service", "billing-api", "pay-qa"]);
    answer(&mut h, "billing-api", Ok(Vec::new()));
    assert_eq!(requested(&h).len(), 4);
    assert_eq!(requested(&h)[3], "squad-1");
}

#[test]
fn found_session_resumes_it() {
    let (mut h, _) = restoring(&["pay-qa", "squad-1"]);
    let ev = answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    assert!(!picker_events(&ev), "{ev:?}");
    let launches = h.claude.launches.lock().unwrap().clone();
    assert_eq!(launches.len(), 1);
    assert_eq!(
        launches[0].resume,
        Some(ResumeTarget {
            session_id: id("pay-qa"),
            cwd: PathBuf::from("/home/me/code/x"),
        })
    );
    assert_eq!(h.state("pay-qa"), AgentState::Starting);
    assert_eq!(h.rt("pay-qa").interrupted_from, None);
}

#[test]
fn missing_session_stops_with_a_note() {
    let (mut h, _) = restoring(&["pay-qa"]);
    let ev = answer(&mut h, "pay-qa", Ok(vec![session("someone-else")]));
    assert!(!picker_events(&ev), "{ev:?}");
    assert_eq!(h.state("pay-qa"), AgentState::Stopped);
    assert_eq!(h.rt("pay-qa").interrupted_from, None);
    assert_eq!(
        h.rt("pay-qa").notice.as_deref(),
        Some("couldn't resume \u{b7} session not found")
    );
    assert!(ev.iter().any(|e| matches!(e, Event::AgentNoticeChanged { agent, notice }
        if *agent == n("pay-qa") && notice.as_deref() == Some("couldn't resume \u{b7} session not found"))));
    assert!(row_of(&h, "pay-qa").is_none());
    assert!(h.claude.launches.lock().unwrap().is_empty());
}

#[test]
fn held_session_is_refused() {
    let (mut h, _) = restoring(&["pay-qa"]);
    h.start("squad-1");
    h.rt_mut("squad-1").cli_session_id = Some(id("pay-qa"));
    answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    assert_eq!(
        h.rt("pay-qa").notice.as_deref(),
        Some("couldn't resume \u{b7} squad-1 is using this session")
    );
    assert_eq!(h.rt("pay-qa").interrupted_from, None);
    assert!(row_of(&h, "pay-qa").is_none());
}

#[test]
fn unreadable_listing_and_missing_cli_stop_with_the_reason() {
    let (mut h, _) = restoring(&["pay-qa"]);
    let ev = answer(
        &mut h,
        "pay-qa",
        Err(CatalogError::Unreadable("permission denied".into())),
    );
    assert!(!picker_events(&ev), "{ev:?}");
    assert_eq!(
        h.rt("pay-qa").notice.as_deref(),
        Some("couldn't resume \u{b7} permission denied")
    );

    let missing = Setup {
        inventory: Some(vec![
            (CliKind::Claude, CliPresence::Missing),
            (
                CliKind::Opencode,
                CliPresence::Found {
                    version: "1.0.0".into(),
                },
            ),
        ]),
        ..Setup::default()
    }
    .build();
    let (h, ev) = restoring_on(missing, &["pay-qa"]);
    assert!(!picker_events(&ev), "{ev:?}");
    assert_eq!(
        h.rt("pay-qa").notice,
        Some(format!(
            "couldn't resume \u{b7} {}",
            not_found(CliKind::Claude)
        ))
    );
    assert!(requested(&h).is_empty());
    assert_eq!(h.rt("pay-qa").interrupted_from, None);
}

#[test]
fn failed_launch_is_errored_not_retried() {
    let h = Setup {
        claude: StubAdapter {
            launch_error: Some("boom".into()),
            ..StubAdapter::new(CliKind::Claude)
        },
        ..Setup::default()
    }
    .build();
    let (mut h, _) = restoring_on(h, &["pay-qa"]);
    answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    assert_eq!(h.state("pay-qa"), AgentState::Errored);
    assert_eq!(h.rt("pay-qa").interrupted_from, None);
    assert_eq!(requested(&h), vec!["pay-qa"], "no second listing");
}

#[test]
fn a_started_agent_is_skipped_by_the_queue() {
    let (mut h, _) = restoring(&["auth-service", "billing-api", "pay-qa", "squad-1"]);
    assert_eq!(requested(&h).len(), 3);
    h.start("squad-1");
    assert_eq!(h.rt("squad-1").interrupted_from, None);
    answer(&mut h, "auth-service", Ok(Vec::new()));
    assert_eq!(requested(&h).len(), 3, "squad-1 is never asked about");
    let launches = h.claude.launches.lock().unwrap().clone();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].resume, None);
}

#[test]
fn a_deleted_or_renamed_agent_is_skipped_by_the_queue() {
    let (mut h, _) = restoring(&[
        "auth-service",
        "billing-api",
        "pay-qa",
        "squad-1",
        "squad-2",
    ]);
    h.send(Command::EditOrg(OrgEdit::Delete(NodeKey::Agent(n(
        "squad-1",
    )))));
    let fields = h.engine.org.roles[0].agents[1].fields.clone();
    let ev = h.send(Command::EditOrg(OrgEdit::EditAgent {
        key: n("squad-2"),
        draft: AgentDraft {
            name: n("squad-two"),
            fields,
            goal: false,
        },
    }));
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::CommandRejected { .. })),
        "{ev:?}"
    );
    let ev = answer(&mut h, "auth-service", Ok(Vec::new()));
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::CommandRejected { .. })),
        "{ev:?}"
    );
    assert_eq!(requested(&h).len(), 3, "neither is asked about");
    // The renamed agent keeps its mark under the new name.
    assert_eq!(
        h.rt("squad-two").interrupted_from,
        Some(InterruptedFrom::Working)
    );
    assert!(row_of(&h, "squad-two").is_some());
}

#[test]
fn a_start_during_the_listing_is_not_touched() {
    let (mut h, _) = restoring(&["pay-qa"]);
    h.start("pay-qa");
    let before = row_of(&h, "pay-qa");
    let ev = answer(&mut h, "pay-qa", Ok(Vec::new()));
    assert!(!picker_events(&ev), "{ev:?}");
    assert_eq!(row_of(&h, "pay-qa"), before, "the new session's row stays");
    assert_eq!(h.rt("pay-qa").notice, None);
    assert_eq!(h.state("pay-qa"), AgentState::Starting);
}

#[test]
fn restore_requests_its_own_listing_but_r_is_refused() {
    let (mut h, _) = restoring(&["auth-service", "billing-api", "pay-qa", "squad-1"]);
    // In flight and queued agents both refuse the user's listing.
    for agent in ["auth-service", "squad-1"] {
        let ev = h.send(Command::ListSessions { agent: n(agent) });
        assert_eq!(
            ev,
            vec![Event::CommandRejected {
                reason: format!("{agent} is being resumed after a restart"),
            }]
        );
    }
    assert_eq!(requested(&h).len(), 3, "the user's presses made no request");
}

#[test]
fn progress_counts_up_to_total() {
    let (mut h, first) = restoring(&[
        "auth-service",
        "billing-api",
        "pay-qa",
        "squad-1",
        "squad-2",
    ]);
    assert_eq!(progress(&first), vec![(5, 0)]);
    let mut all = Vec::new();
    for agent in [
        "auth-service",
        "billing-api",
        "pay-qa",
        "squad-1",
        "squad-2",
    ] {
        all.extend(answer(&mut h, agent, Ok(Vec::new())));
    }
    let seen = progress(&all);
    assert_eq!(seen.last(), Some(&(5, 5)));
    assert!(seen.windows(2).all(|w| w[0].1 < w[1].1), "{seen:?}");
}

/// Keeps `LiveWindow` imported for harness-shaped tests that start with live windows.
#[test]
fn a_live_window_agent_is_not_queued() {
    let mut h = Harness::new();
    let row = SessionRow {
        status: Status {
            state: AgentState::Working,
            ..marked("pay-qa").status
        },
        window: Some(crate::launch::WindowId("@1".into())),
        interrupted_from: None,
        cli: None,
        ..marked("pay-qa")
    };
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .insert(row.agent.clone(), row);
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(vec![LiveWindow {
        agent: n("pay-qa"),
        window: crate::launch::WindowId("@1".into()),
        dead: None,
        activity_secs: 0,
    }])));
    assert!(requested(&h).is_empty());
}

/// `agent` resumed from a row marked `from`.
fn resumed(from: InterruptedFrom) -> Harness {
    let mut h = Harness::new();
    let row = SessionRow {
        interrupted_from: Some(from),
        ..marked("pay-qa")
    };
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .insert(row.agent.clone(), row);
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    h
}

#[test]
fn resumed_agent_shows_the_note_with_its_old_state() {
    for (from, word) in [
        (InterruptedFrom::Working, "working"),
        (InterruptedFrom::Waiting, "waiting"),
        (InterruptedFrom::Starting, "starting"),
    ] {
        let h = resumed(from);
        assert_eq!(h.state("pay-qa"), AgentState::Starting);
        assert_eq!(
            h.rt("pay-qa").notice,
            Some(format!("resumed after restart \u{b7} was {word}"))
        );
    }
}

#[test]
fn resumed_agent_note_is_sent_as_an_event() {
    let mut h = Harness::new();
    let row = marked("pay-qa");
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .insert(row.agent.clone(), row);
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    let ev = answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    assert!(ev.contains(&Event::AgentNoticeChanged {
        agent: n("pay-qa"),
        notice: Some("resumed after restart \u{b7} was working".into()),
    }));
}

#[test]
fn note_clears_when_the_next_turn_starts() {
    let mut h = resumed(InterruptedFrom::Working);
    let mut out = Vec::new();
    h.engine.change(
        &n("pay-qa"),
        &Trigger::Ready { has_task: true },
        None,
        &mut out,
    );
    assert_eq!(h.state("pay-qa"), AgentState::Working);
    assert_eq!(h.rt("pay-qa").notice, None);
    assert!(out.contains(&Event::AgentNoticeChanged {
        agent: n("pay-qa"),
        notice: None,
    }));
}

#[test]
fn note_clears_on_a_new_launch() {
    let mut h = resumed(InterruptedFrom::Working);
    h.force_errored("pay-qa", "exited unexpectedly (code 1)", Some("@3"));
    h.start("pay-qa");
    assert_eq!(h.rt("pay-qa").notice, None);
}

#[test]
fn note_joins_the_untested_version_notice() {
    let h = Setup {
        inventory: Some(vec![(
            CliKind::Claude,
            CliPresence::Found {
                version: "2.3.0".into(),
            },
        )]),
        ..Setup::default()
    }
    .build();
    let (mut h, _) = restoring_on(h, &["pay-qa"]);
    answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    assert_eq!(
        h.rt("pay-qa").notice.as_deref(),
        Some(
            "notice: claude 2.3 untested (tested up to 2.1) \u{b7} resumed after restart \u{b7} was working"
        )
    );
}

#[test]
fn failure_note_stays_until_the_agent_starts() {
    let (mut h, _) = restoring(&["pay-qa"]);
    answer(&mut h, "pay-qa", Ok(Vec::new()));
    let note = Some("couldn't resume \u{b7} session not found".to_owned());
    h.tick_at(std::time::Duration::from_secs(600));
    assert_eq!(h.rt("pay-qa").notice, note);
    h.start("pay-qa");
    assert_eq!(h.rt("pay-qa").notice, None);
}

#[test]
fn a_store_refusal_during_a_successful_resume_is_not_a_failure() {
    let (mut h, _) = restoring(&["pay-qa"]);
    h.store.state.lock().unwrap().fail_next_save = true;
    let ev = answer(&mut h, "pay-qa", Ok(vec![session("pay-qa")]));
    assert_eq!(h.state("pay-qa"), AgentState::Starting);
    assert!(
        !h.rt("pay-qa")
            .notice
            .as_deref()
            .is_some_and(|n| n.starts_with("couldn't resume")),
        "{:?}",
        h.rt("pay-qa").notice
    );
    // The user still hears about the store error.
    assert!(ev.iter().any(|e| matches!(e, Event::CommandRejected { reason } if reason.starts_with("couldn't save state"))), "{ev:?}");
}

#[test]
fn giving_up_releases_the_agents_worktree() {
    let mut h = Harness::new();
    let row = SessionRow {
        worktree: Some(crate::worktree::TaskId("t".into())),
        ..marked("pay-qa")
    };
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .insert(row.agent.clone(), row);
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    assert!(h.rt("pay-qa").worktree.is_some(), "kept while it waits");
    answer(&mut h, "pay-qa", Ok(Vec::new()));
    assert_eq!(h.state("pay-qa"), AgentState::Stopped);
    assert_eq!(h.rt("pay-qa").worktree, None);
}

#[test]
fn a_refused_resume_releases_the_agents_worktree() {
    let mut h = Harness::new();
    let task = crate::worktree::TaskId("t".into());
    let row = SessionRow {
        worktree: Some(task.clone()),
        ..marked("pay-qa")
    };
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .insert(row.agent.clone(), row);
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    // The session is listed, but the worktree it ran in has no row any more: the resume is refused.
    let listed = SessionInfo {
        worktree: Some(task),
        ..session("pay-qa")
    };
    answer(&mut h, "pay-qa", Ok(vec![listed]));
    assert_eq!(h.state("pay-qa"), AgentState::Stopped);
    assert_eq!(h.rt("pay-qa").worktree, None);
    assert!(
        h.rt("pay-qa")
            .notice
            .as_deref()
            .is_some_and(|n| n.starts_with("couldn't resume")),
        "{:?}",
        h.rt("pay-qa").notice
    );
    assert!(h.claude.launches.lock().unwrap().is_empty());
}
