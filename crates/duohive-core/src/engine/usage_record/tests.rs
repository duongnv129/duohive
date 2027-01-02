//! Tests for recording tasks from status changes (TD §5.8, LU.4).

use std::time::Duration;

use serde_json::json;

use super::super::Input;
use super::super::harness::{Harness, Setup, T0, test_org};
use crate::command::Command;
use crate::event::Event;
use crate::hook::HookMessage;
use crate::launch::{ResumeTarget, Token, WindowId};
use crate::names::AgentName;
use crate::ports::{LiveWindow, RuntimeEvent, SessionRow};
use crate::settings::Settings;
use crate::status::{AgentState, Status};
use crate::testkit::n;
use crate::usage::{FOLLOW_UP_WINDOW, Outcome, PROMPT_TEXT_MAX, TaskRow, prompt_hash};

const MIN: Duration = Duration::from_secs(60);

fn hook(h: &mut Harness, agent: &str, event: &str) -> Vec<Event> {
    let token = h.rt(agent).token.clone().unwrap();
    h.input(Input::Hook(HookMessage {
        sent_at_ms: 0,
        token: token.0,
        agent: agent.into(),
        event: event.into(),
        payload: json!({}),
    }))
}

/// Launches `agent` with a task in window `@<agent>` and reports ready: working.
fn working(h: &mut Harness, agent: &str) {
    h.give(agent, "first task");
    h.input(Input::Runtime(RuntimeEvent::Started {
        agent: n(agent),
        window: WindowId(format!("@{agent}")),
    }));
    hook(h, agent, "session-start");
    assert_eq!(h.state(agent), AgentState::Working);
}

fn tasks(h: &Harness) -> Vec<TaskRow> {
    h.store
        .state
        .lock()
        .unwrap()
        .tasks
        .values()
        .cloned()
        .collect()
}

fn only_task(h: &Harness) -> TaskRow {
    match tasks(h).as_slice() {
        [one] => one.clone(),
        other => panic!("expected one task row, got {other:?}"),
    }
}

fn died(h: &mut Harness, agent: &str, status: Option<i32>) {
    h.input(Input::Runtime(RuntimeEvent::PaneDied {
        agent: n(agent),
        window: WindowId(format!("@{agent}")),
        status,
    }));
}

#[test]
fn working_opens_a_task_and_finished_closes_it() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    let open = only_task(&h);
    assert_eq!(open.outcome, Outcome::Open);
    assert_eq!(
        (open.agent.as_str(), open.role.as_str()),
        ("pay-qa", "Payments › QA")
    );
    assert_eq!((open.started_at, open.ended_at, open.waits), (T0, None, 0));
    assert!(!open.prompt_version.is_empty());

    h.at(2 * MIN);
    hook(&mut h, "pay-qa", "turn-end");
    assert_eq!(h.state("pay-qa"), AgentState::Finished);
    let closed = only_task(&h);
    assert_eq!(closed.id, open.id);
    assert_eq!(closed.outcome, Outcome::Finished);
    assert_eq!(closed.ended_at, Some(T0 + 2 * MIN));
}

#[test]
fn waiting_counts_on_the_open_task() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "needs-input");
    assert_eq!(h.state("pay-qa"), AgentState::Waiting);
    let row = only_task(&h);
    assert_eq!((row.outcome, row.waits), (Outcome::Open, 1));
}

#[test]
fn quiet_keeps_the_task_open() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    h.tick_at(10 * MIN);
    assert!(h.rt("pay-qa").status.quiet);
    assert_eq!(only_task(&h).outcome, Outcome::Open);
}

#[test]
fn working_waiting_working_is_one_task() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "needs-input");
    hook(&mut h, "pay-qa", "busy");
    assert_eq!(h.state("pay-qa"), AgentState::Working);
    let row = only_task(&h);
    assert_eq!((row.outcome, row.waits), (Outcome::Open, 1));
}

#[test]
fn a_task_closes_from_waiting_on_finished_stopped_or_errored() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "needs-input");
    hook(&mut h, "pay-qa", "turn-end");
    assert_eq!(only_task(&h).outcome, Outcome::Finished);

    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "needs-input");
    h.send(Command::StopAgent { agent: n("pay-qa") });
    died(&mut h, "pay-qa", Some(0));
    assert_eq!(h.state("pay-qa"), AgentState::Stopped);
    assert_eq!(only_task(&h).outcome, Outcome::Stopped);

    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "needs-input");
    died(&mut h, "pay-qa", Some(1));
    assert_eq!(h.state("pay-qa"), AgentState::Errored);
    assert_eq!(only_task(&h).outcome, Outcome::Errored);
}

#[test]
fn a_stop_by_the_user_or_a_card_is_stopped_and_an_error_is_errored() {
    // A card's Stop runs the same `stop_agent` as the command, so one path covers both.
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    h.send(Command::StopAgent { agent: n("pay-qa") });
    died(&mut h, "pay-qa", Some(0));
    assert_eq!(only_task(&h).outcome, Outcome::Stopped);

    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    died(&mut h, "pay-qa", Some(1));
    assert_eq!(only_task(&h).outcome, Outcome::Errored);
}

#[test]
fn duos_working_period_is_never_recorded() {
    let mut h = Harness::new();
    let duo = AgentName::duo();
    h.give(duo.as_str(), "review the org");
    h.input(Input::Runtime(RuntimeEvent::Started {
        agent: duo.clone(),
        window: WindowId("@duo".into()),
    }));
    hook(&mut h, duo.as_str(), "session-start");
    assert_eq!(h.state(duo.as_str()), AgentState::Working);
    hook(&mut h, duo.as_str(), "turn-end");
    assert!(tasks(&h).is_empty());
    assert!(h.store.state.lock().unwrap().prompt_versions.is_empty());
}

fn put_session(h: &Harness, agent: &str, state: AgentState) {
    let row = SessionRow {
        agent: n(agent),
        token: Some(Token(format!("tok-{agent}"))),
        window: Some(WindowId("@1".into())),
        status: Status {
            state,
            quiet: false,
            quiet_since: None,
            from_screen: false,
            since: T0,
            error: None,
            waiting_on: None,
        },
        last_reply: None,
        task_at_launch: true,
        saw_end_hook: false,
        last_task: Some("t".into()),
        worktree: None,
        launched_as_duo: false,
        cli_session_id: None,
        interrupted_from: None,
        cli: None,
    };
    h.store
        .state
        .lock()
        .unwrap()
        .sessions
        .insert(row.agent.clone(), row);
}

fn put_open_task(h: &Harness, agent: &str) -> u64 {
    let row = TaskRow {
        id: 41,
        agent: n(agent),
        role: "QA".into(),
        prompt_version: "v-old".into(),
        started_at: T0,
        ended_at: None,
        outcome: Outcome::Open,
        waits: 0,
        followed_up: false,
    };
    h.store.state.lock().unwrap().tasks.insert(row.id, row);
    41
}

fn live(agent: &str) -> LiveWindow {
    LiveWindow {
        agent: n(agent),
        window: WindowId("@1".into()),
        dead: None,
        activity_secs: 0,
    }
}

#[test]
fn an_open_row_at_startup_with_no_window_becomes_lost() {
    let mut h = Harness::new();
    put_session(&h, "pay-qa", AgentState::Working);
    let id = put_open_task(&h, "pay-qa");
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    let row = h.store.state.lock().unwrap().tasks[&id].clone();
    assert_eq!(row.outcome, Outcome::Lost);
    assert!(row.ended_at.is_some());
}

#[test]
fn an_open_row_with_no_session_at_all_becomes_lost() {
    let mut h = Harness::new();
    let id = put_open_task(&h, "pay-qa");
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(Vec::new())));
    assert_eq!(
        h.store.state.lock().unwrap().tasks[&id].outcome,
        Outcome::Lost
    );
}

#[test]
fn an_open_row_whose_agent_still_runs_stays_open_and_closes_normally() {
    let mut h = Harness::new();
    put_session(&h, "pay-qa", AgentState::Working);
    let id = put_open_task(&h, "pay-qa");
    h.engine.start_up();
    h.input(Input::Runtime(RuntimeEvent::Inventory(vec![live(
        "pay-qa",
    )])));
    assert_eq!(
        h.store.state.lock().unwrap().tasks[&id].outcome,
        Outcome::Open
    );

    h.input(Input::Hook(HookMessage {
        sent_at_ms: 0,
        token: "tok-pay-qa".into(),
        agent: "pay-qa".into(),
        event: "turn-end".into(),
        payload: json!({}),
    }));
    let st = h.store.state.lock().unwrap();
    assert_eq!(st.tasks[&id].outcome, Outcome::Finished);
    assert_eq!(st.tasks.len(), 1, "no second row");
}

#[test]
fn a_lost_tmux_server_closes_the_task_as_lost_not_errored() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    h.input(Input::Runtime(RuntimeEvent::ConnectionLost {
        reason: "gone".into(),
    }));
    assert_eq!(h.state("pay-qa"), AgentState::Errored);
    assert_eq!(only_task(&h).outcome, Outcome::Lost);
}

fn finished_pay_qa(h: &mut Harness) {
    working(h, "pay-qa");
    h.at(MIN);
    hook(h, "pay-qa", "turn-end");
}

#[test]
fn typing_or_an_at_message_within_ten_minutes_sets_followed_up() {
    let mut h = Harness::new();
    finished_pay_qa(&mut h);
    h.at(5 * MIN);
    h.send(Command::Typing {
        agent: Some(n("pay-qa")),
    });
    assert!(only_task(&h).followed_up);

    let mut h = Harness::new();
    finished_pay_qa(&mut h);
    h.at(5 * MIN);
    h.send(Command::SendMessage {
        to: n("pay-qa"),
        text: "one more thing".into(),
    });
    assert!(tasks(&h)[0].followed_up, "{:?}", tasks(&h));
}

#[test]
fn eleven_minutes_after_the_close_is_not_a_follow_up() {
    let mut h = Harness::new();
    finished_pay_qa(&mut h);
    h.at(MIN + FOLLOW_UP_WINDOW + MIN);
    h.send(Command::Typing {
        agent: Some(n("pay-qa")),
    });
    assert!(!only_task(&h).followed_up);
}

#[test]
fn give_work_does_not_set_followed_up() {
    let mut h = Harness::new();
    finished_pay_qa(&mut h);
    h.at(2 * MIN);
    h.give("pay-qa", "a new task");
    assert!(tasks(&h).iter().all(|t| !t.followed_up));
}

#[test]
fn typing_while_a_task_is_open_is_not_a_follow_up() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    h.send(Command::Typing {
        agent: Some(n("pay-qa")),
    });
    assert!(!only_task(&h).followed_up);
}

fn stacked_prompt_of(h: &Harness, agent: &str) -> String {
    crate::inherit::resolve(&h.engine.org, &n(agent))
        .unwrap()
        .prompt
}

#[test]
fn the_launch_records_the_stacked_prompt_hash_and_a_resume_records_the_current_one() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    let first = prompt_hash(&stacked_prompt_of(&h, "pay-qa"));
    assert_eq!(only_task(&h).prompt_version, first);
    assert!(
        h.store
            .state
            .lock()
            .unwrap()
            .prompt_versions
            .contains_key(&first)
    );

    // The org prompt changes; the next launch, a resume included, records the new stack.
    h.engine.org.defaults.prompt = Some("Be terse.".into());
    let second = prompt_hash(&stacked_prompt_of(&h, "pay-qa"));
    assert_ne!(first, second);
    died(&mut h, "pay-qa", Some(0));
    h.engine.launch(
        &n("pay-qa"),
        None,
        None,
        Some(ResumeTarget {
            session_id: "ses_abc".into(),
            cwd: "/home/me/code/pay-qa".into(),
        }),
    );
    assert!(
        h.store
            .state
            .lock()
            .unwrap()
            .prompt_versions
            .contains_key(&second)
    );
}

#[test]
fn prompt_text_is_cut_at_eight_kib_and_the_hash_is_of_the_whole_text() {
    let mut org = test_org();
    org.defaults.prompt = Some("p".repeat(3 * PROMPT_TEXT_MAX));
    let mut h = Setup {
        org,
        ..Setup::default()
    }
    .build();
    working(&mut h, "pay-qa");
    let full = stacked_prompt_of(&h, "pay-qa");
    assert!(full.len() > PROMPT_TEXT_MAX);
    let st = h.store.state.lock().unwrap();
    let (hash, text) = st.prompt_versions.iter().next().unwrap();
    assert_eq!(hash, &prompt_hash(&full));
    assert!(text.len() <= PROMPT_TEXT_MAX);
}

#[test]
fn recording_off_writes_nothing() {
    let mut h = Setup {
        settings: Settings {
            record_usage: false,
            ..Settings::default()
        },
        ..Setup::default()
    }
    .build();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "needs-input");
    hook(&mut h, "pay-qa", "turn-end");
    h.send(Command::Typing {
        agent: Some(n("pay-qa")),
    });
    let st = h.store.state.lock().unwrap();
    assert!(st.tasks.is_empty() && st.prompt_versions.is_empty());
}

#[test]
fn a_failed_write_never_stops_the_task() {
    let mut h = Harness::new();
    h.give("pay-qa", "first task");
    h.input(Input::Runtime(RuntimeEvent::Started {
        agent: n("pay-qa"),
        window: WindowId("@pay-qa".into()),
    }));
    h.store.state.lock().unwrap().fail_next_usage_write = true;
    let events = hook(&mut h, "pay-qa", "session-start");
    assert_eq!(h.state("pay-qa"), AgentState::Working);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::CommandRejected { reason } if reason.contains("couldn't record usage")
        )),
        "{events:?}"
    );
    // The agent carries on and its next change is recorded.
    hook(&mut h, "pay-qa", "turn-end");
    assert_eq!(h.state("pay-qa"), AgentState::Finished);
}

// ---- LU.5: counters, flush and rotation on the tick ----

use crate::usage::{Feature, MS_PER_DAY, RAW_MAX_ROWS, day_of};

fn counters(h: &Harness) -> Vec<((i64, Feature), u32)> {
    h.store
        .state
        .lock()
        .unwrap()
        .counters
        .iter()
        .map(|(k, v)| (*k, *v))
        .collect()
}

fn rotations(h: &Harness) -> usize {
    h.store.state.lock().unwrap().rotations.len()
}

#[test]
fn counts_are_held_and_written_on_the_flush_tick() {
    let mut h = Harness::new();
    h.send(Command::Count(Feature::ScreenHelp));
    h.send(Command::Count(Feature::ScreenHelp));
    h.send(Command::Count(Feature::ActionFilter));
    h.tick_at(Duration::from_secs(59));
    assert!(counters(&h).is_empty());
    h.tick_at(MIN);
    let day = day_of(h.t0 + MIN);
    assert_eq!(
        counters(&h),
        vec![
            ((day, Feature::ScreenHelp), 2),
            ((day, Feature::ActionFilter), 1)
        ]
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_iter()
        .collect::<Vec<_>>()
    );
    // Written once: a later tick adds nothing.
    h.tick_at(MIN * 5);
    assert_eq!(counters(&h).iter().map(|(_, n)| n).sum::<u32>(), 3);
}

#[test]
fn counts_are_flushed_at_shutdown() {
    let mut h = Harness::new();
    h.send(Command::Count(Feature::ScreenKeys));
    assert!(counters(&h).is_empty());
    h.engine.flush_usage();
    assert_eq!(counters(&h).iter().map(|(_, n)| n).sum::<u32>(), 1);
    h.engine.flush_usage();
    assert_eq!(counters(&h).iter().map(|(_, n)| n).sum::<u32>(), 1);
}

#[test]
fn an_idle_engine_adds_no_wakeups() {
    let h = Harness::new();
    let base = h.engine.next_deadline();
    let mut h = h;
    h.send(Command::Count(Feature::ScreenHelp));
    let counting = h.engine.next_deadline();
    assert!(counting.is_some_and(|due| base.is_none_or(|b| due <= b)));
    h.tick_at(MIN);
    assert_eq!(h.engine.next_deadline(), base);
}

#[test]
fn rotation_runs_at_startup_and_when_the_utc_day_changes_once_per_day() {
    let mut h = Harness::new();
    h.engine.start_up();
    assert_eq!(rotations(&h), 1);
    h.tick_at(Duration::from_secs(30));
    assert_eq!(rotations(&h), 1, "the same day rotates again");
    let to_midnight = Duration::from_millis(MS_PER_DAY - (h.t0.0 % MS_PER_DAY));
    h.tick_at(to_midnight + Duration::from_secs(1));
    assert_eq!(rotations(&h), 2);
    h.tick_at(to_midnight + Duration::from_secs(600));
    assert_eq!(rotations(&h), 2, "twice in one day");
    h.tick_at(to_midnight + Duration::from_millis(MS_PER_DAY));
    assert_eq!(rotations(&h), 3);
}

#[test]
fn a_clock_that_goes_back_does_not_rotate_again() {
    let mut h = Harness::new();
    h.engine.start_up();
    let to_midnight = Duration::from_millis(MS_PER_DAY - (h.t0.0 % MS_PER_DAY));
    h.tick_at(to_midnight + Duration::from_secs(1));
    assert_eq!(rotations(&h), 2);
    h.engine.rotated_day = Some(day_of(h.t0) + 5);
    h.tick_at(to_midnight + Duration::from_secs(2));
    assert_eq!(rotations(&h), 2);
}

#[test]
fn the_raw_cap_is_checked_at_the_flush() {
    let mut h = Harness::new();
    h.engine.start_up();
    let before = rotations(&h);
    h.send(Command::Count(Feature::ScreenHelp));
    h.engine.raw_rows = RAW_MAX_ROWS + 1;
    h.tick_at(MIN);
    assert_eq!(rotations(&h), before + 1);
}

#[test]
fn recording_off_drops_counts() {
    let mut h = Setup {
        settings: Settings {
            record_usage: false,
            ..Settings::default()
        },
        ..Setup::default()
    }
    .build();
    h.send(Command::Count(Feature::ScreenHelp));
    h.tick_at(MIN * 2);
    h.engine.flush_usage();
    assert!(counters(&h).is_empty());
    assert_eq!(rotations(&h), 0);
    assert_eq!(h.engine.next_deadline(), None);
}

#[test]
fn erase_clears_unflushed_counters_and_open_tasks_and_nothing_is_written_back() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    h.send(Command::Count(Feature::ScreenHelp));
    assert_eq!(tasks(&h).len(), 1);
    h.send(Command::EraseUsage);
    // The store was emptied once, and the held count went with it.
    assert_eq!(h.store.state.lock().unwrap().erased, 1);
    h.tick_at(MIN * 3);
    h.engine.flush_usage();
    assert!(counters(&h).is_empty(), "a count survived the erase");
    // The task that was open is not written when its agent finishes.
    hook(&mut h, "pay-qa", "turn-end");
    assert!(tasks(&h).is_empty(), "an open task was written back");
}

#[test]
fn erase_empties_the_figures_of_a_pending_review_card_and_not_other_cards() {
    use crate::card::{Card, CardChange, CardId, CardSource, ReviewRow};
    let mut h = Harness::new();
    let figures = CardChange::Review {
        tasks: 20,
        rows: vec![ReviewRow {
            role: "QA".into(),
            tasks: 20,
            stopped: 2,
            errored: 0,
            waits_centi: 150,
        }],
    };
    let other = CardChange::Stop { agent: n("pay-qa") };
    for (id, source, change) in [
        (1, CardSource::Review, figures),
        (2, CardSource::Duo, other.clone()),
    ] {
        h.engine.cards.push(Card {
            id: CardId(id),
            source,
            change,
            raised_at: h.t0,
            answer: None,
            reason: None,
            review: None,
        });
    }
    h.send(Command::EraseUsage);
    assert_eq!(
        h.engine.cards[0].change,
        CardChange::Review {
            tasks: 0,
            rows: Vec::new()
        }
    );
    assert_eq!(h.engine.cards[1].change, other);
}

// ---- Final review fixes ----

#[test]
fn a_failed_rotation_is_retried_at_the_next_tick() {
    let mut h = Harness::new();
    h.store.state.lock().unwrap().fail_next_usage_write = true;
    h.engine.start_up();
    assert_eq!(rotations(&h), 0, "the failing write recorded a rotation");
    h.tick_at(Duration::from_secs(30));
    assert_eq!(rotations(&h), 1, "not retried on the same day");
    h.tick_at(Duration::from_secs(60));
    assert_eq!(rotations(&h), 1, "retried after it worked");
}

#[test]
fn turning_recording_off_and_on_again_does_not_stretch_an_open_task() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    assert_eq!(tasks(&h).len(), 1);
    let off = Settings {
        record_usage: false,
        ..Settings::default()
    };
    h.send(Command::UpdateSettings(off));
    hook(&mut h, "pay-qa", "turn-end");
    h.send(Command::UpdateSettings(Settings::default()));
    hook(&mut h, "pay-qa", "busy");
    hook(&mut h, "pay-qa", "turn-end");
    let rows = tasks(&h);
    // The old row ended when recording stopped; the later turn is its own task.
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|r| r.ended_at.is_some()), "{rows:?}");
    assert_ne!(rows[0].outcome, Outcome::Open);
}

#[test]
fn review_now_is_refused_while_recording_is_off() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    hook(&mut h, "pay-qa", "turn-end");
    h.send(Command::UpdateSettings(Settings {
        record_usage: false,
        ..Settings::default()
    }));
    let out = h.send(Command::ReviewNow);
    assert!(
        matches!(out.as_slice(), [Event::CommandRejected { reason }] if reason.contains("recording is off")),
        "{out:?}"
    );
    assert!(h.engine.cards.is_empty());
}

#[test]
fn a_failed_counter_flush_is_retried_at_the_next_tick() {
    let mut h = Harness::new();
    h.send(Command::Count(Feature::ScreenHelp));
    h.store.state.lock().unwrap().fail_next_usage_write = true;
    h.tick_at(MIN);
    assert!(counters(&h).is_empty(), "the failing write stored counts");
    h.tick_at(MIN * 3);
    assert_eq!(counters(&h).iter().map(|(_, n)| n).sum::<u32>(), 1);
}

#[test]
fn a_failed_erase_keeps_the_held_counts_and_open_tasks() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    h.send(Command::Count(Feature::ScreenHelp));
    h.store.state.lock().unwrap().fail_next_usage_write = true;
    let events = h.send(Command::EraseUsage);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CommandRejected { .. }))
    );
    hook(&mut h, "pay-qa", "turn-end");
    let task = only_task(&h);
    assert_eq!(task.outcome, Outcome::Finished, "the task stayed open");
    assert!(task.ended_at.is_some());
    h.tick_at(MIN);
    assert_eq!(counters(&h).iter().map(|(_, n)| n).sum::<u32>(), 1);
}

fn erase_answer(events: &[Event]) -> crate::tool::ToolResult {
    events
        .iter()
        .find_map(|e| match e {
            Event::ToolResult { call_id, result } if *call_id == crate::tool::CallId(9) => {
                Some(result.clone())
            }
            _ => None,
        })
        .expect("no answer for the erase call")
}

#[test]
fn an_erase_asked_over_the_socket_is_answered_with_its_result() {
    let mut h = Harness::new();
    h.send(Command::Count(Feature::ScreenHelp));
    let events = h.send(Command::EraseUsageFor {
        call_id: crate::tool::CallId(9),
    });
    assert_eq!(erase_answer(&events), Ok(crate::tool::ToolOk::Erased));
    assert_eq!(h.store.state.lock().unwrap().erased, 1);

    h.store.state.lock().unwrap().fail_next_usage_write = true;
    let events = h.send(Command::EraseUsageFor {
        call_id: crate::tool::CallId(9),
    });
    let err = erase_answer(&events).unwrap_err();
    assert_eq!(err.code, crate::tool::ErrorCode::Refused);
    assert!(err.message.contains("disk full"), "{}", err.message);
}

#[test]
fn a_task_is_recorded_under_its_team_and_role_and_a_root_role_has_no_team() {
    let mut h = Harness::new();
    working(&mut h, "pay-qa");
    working(&mut h, "squad-1");
    let mut roles: Vec<_> = tasks(&h).into_iter().map(|t| t.role).collect();
    roles.sort();
    assert_eq!(roles, ["Generalist", "Payments › QA"]);
}
