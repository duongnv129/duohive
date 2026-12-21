//! Tests for `read_stats` (TD §5.8, §6.2; LU.6).

use std::time::Duration;

use serde_json::Value;

use super::super::Input;
use super::super::harness::{Harness, Setup};
use super::super::review::OpenReview;
use crate::card::CardId;
use crate::command::Command;
use crate::event::Event;
use crate::settings::Settings;
use crate::testkit::n;
use crate::time::Millis;
use crate::tool::{CallId, ErrorCode, ToolCall, ToolOk, ToolResult};
use crate::usage::{DIGEST_MAX_BYTES, Outcome, TaskRow};

const HOUR: Duration = Duration::from_secs(3600);

fn stats(h: &mut Harness, since_review: bool) -> ToolResult {
    let token = h.rt("Duo").token.clone().unwrap();
    let out = h.input(Input::Command(Command::Tool {
        call_id: CallId(7),
        token,
        call: ToolCall::ReadStats { since_review },
    }));
    out.into_iter()
        .find_map(|e| match e {
            Event::ToolResult { result, .. } => Some(result),
            _ => None,
        })
        .expect("no ToolResult")
}

fn digest(result: &ToolResult) -> Value {
    match result {
        Ok(ToolOk::Stats { digest }) => serde_json::from_str(digest).unwrap(),
        other => panic!("not stats: {other:?}"),
    }
}

fn counted(d: &Value) -> u64 {
    d["roles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["counted"].as_u64().unwrap())
        .sum()
}

fn row(id: u64, agent: &str, started: Millis) -> TaskRow {
    TaskRow {
        id,
        agent: n(agent),
        role: "QA".into(),
        prompt_version: "v1".into(),
        started_at: started,
        ended_at: Some(started + Duration::from_secs(60)),
        outcome: Outcome::Finished,
        waits: 0,
        followed_up: false,
    }
}

fn put(h: &Harness, rows: Vec<TaskRow>) {
    let mut st = h.store.state.lock().unwrap();
    for r in rows {
        st.tasks.insert(r.id, r);
    }
}

/// A harness with Duo running and three tasks, 1, 3 and 6 hours in.
fn with_three_tasks() -> Harness {
    let mut h = Harness::new();
    h.start("Duo");
    let t0 = h.t0;
    put(
        &h,
        vec![
            row(1, "pay-qa", t0 + HOUR),
            row(2, "pay-qa", t0 + HOUR * 3),
            row(3, "pay-qa", t0 + HOUR * 6),
        ],
    );
    h
}

/// A review is open whose cutoff is the answer before its own, as `review_delivered` sets it.
fn open_review_since(h: &mut Harness, since: Option<Millis>) {
    h.engine.open_review = Some(OpenReview {
        card: CardId(1),
        opened_at: h.t0 + HOUR * 5,
        proposals: 0,
        since,
    });
}

#[test]
fn read_stats_outside_an_open_review_is_refused_no_review() {
    let mut h = with_three_tasks();
    assert_eq!(
        stats(&mut h, true).unwrap_err().code,
        ErrorCode::NoReview,
        "read since the last review"
    );
    assert_eq!(
        stats(&mut h, false).unwrap_err().code,
        ErrorCode::NoReview,
        "read of every row"
    );
}

#[test]
fn read_stats_during_a_review_answers_the_digest_since_its_cutoff_or_all_rows() {
    let mut h = with_three_tasks();
    open_review_since(&mut h, None);
    assert_eq!(counted(&digest(&stats(&mut h, true))), 3);
    let two_hours = h.t0 + HOUR * 2;
    open_review_since(&mut h, Some(two_hours));
    assert_eq!(counted(&digest(&stats(&mut h, true))), 2);
    // `false` is every retained row.
    assert_eq!(counted(&digest(&stats(&mut h, false))), 3);
}

#[test]
fn a_reviews_cutoff_does_not_move_when_later_reviews_are_answered() {
    let mut h = with_three_tasks();
    let two_hours = h.t0 + HOUR * 2;
    open_review_since(&mut h, Some(two_hours));
    h.engine.review_answers = vec![h.t0 + HOUR * 2, h.t0 + HOUR * 5, h.t0 + HOUR * 7];
    assert_eq!(counted(&digest(&stats(&mut h, true))), 2);
}

#[test]
fn read_stats_with_recording_off_is_refused_recording_off() {
    let mut h = Setup {
        settings: Settings {
            record_usage: false,
            ..Settings::default()
        },
        ..Setup::default()
    }
    .build();
    h.start("Duo");
    let result = stats(&mut h, true);
    assert_eq!(result.unwrap_err().code, ErrorCode::RecordingOff);
}

#[test]
fn a_digest_over_sixteen_kib_is_cut_with_truncated_true() {
    let mut h = Harness::new();
    h.start("Duo");
    let t0 = h.t0;
    put(
        &h,
        (0..1500)
            .map(|i| row(i + 1, &format!("agent-{i}"), t0 + Duration::from_secs(i)))
            .collect(),
    );
    open_review_since(&mut h, None);
    let result = stats(&mut h, true);
    let Ok(ToolOk::Stats { digest: text }) = &result else {
        panic!("{result:?}");
    };
    assert!(text.len() <= DIGEST_MAX_BYTES, "{}", text.len());
    assert_eq!(digest(&result)["truncated"], true);
}
