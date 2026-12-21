use super::*;
use crate::card::CardId;
use crate::names::AgentName;
use crate::time::Millis;

const DAY_MS: u64 = 86_400_000;
const MIN_MS: u64 = 60_000;

fn agent(s: &str) -> AgentName {
    AgentName::parse(s).unwrap()
}

fn day_start(day: i64) -> u64 {
    u64::try_from(day).unwrap() * DAY_MS
}

/// A closed task that started on `day` and ran `mins` minutes.
fn task(who: &str, version: &str, day: i64, outcome: Outcome, mins: u64) -> TaskRow {
    let start = day_start(day) + 1_000;
    TaskRow {
        id: 0,
        agent: agent(who),
        role: "Backend".to_string(),
        prompt_version: version.to_string(),
        started_at: Millis(start),
        ended_at: Some(Millis(start + mins * MIN_MS)),
        outcome,
        waits: 0,
        followed_up: false,
    }
}

fn many(n: usize, who: &str, version: &str, day: i64, outcome: Outcome) -> Vec<TaskRow> {
    (0..n)
        .map(|_| task(who, version, day, outcome, 5))
        .collect()
}

fn role_group<'a>(d: &'a Digest, version: &str) -> &'a GroupStats {
    d.roles
        .iter()
        .find(|g| g.prompt_version == version)
        .unwrap()
}

#[test]
fn duration_bucket_edges() {
    assert_eq!(duration_bucket(59_999), 0);
    assert_eq!(duration_bucket(60_000), 1);
    assert_eq!(duration_bucket(5 * MIN_MS), 3);
    assert_eq!(duration_bucket(89 * MIN_MS), 6);
    assert_eq!(duration_bucket(90 * MIN_MS), 7);
}

#[test]
fn median_reads_the_middle_bucket() {
    assert_eq!(median_ms(&[3, 1, 0, 0, 0, 0, 0, 0]), Some(30_000));
    assert_eq!(median_ms(&[0; 8]), None);
    assert_eq!(median_ms(&[0, 0, 0, 0, 0, 0, 0, 5]), Some(90 * MIN_MS));
}

#[test]
fn fold_groups_by_day_agent_and_version() {
    let mut rows = vec![
        task("api", "v1", 10, Outcome::Finished, 3),
        task("api", "v1", 10, Outcome::Stopped, 7),
        task("api", "v2", 10, Outcome::Errored, 1),
        task("api", "v1", 10, Outcome::Lost, 400),
        task("api", "v1", 11, Outcome::Finished, 3),
    ];
    rows.push(TaskRow {
        outcome: Outcome::Open,
        ended_at: None,
        ..task("api", "v1", 10, Outcome::Open, 0)
    });
    let sums = fold_rows(&rows);
    assert_eq!(sums.len(), 3);
    let v1 = sums
        .iter()
        .find(|s| s.day == 10 && s.prompt_version == "v1")
        .unwrap();
    assert_eq!((v1.n, v1.finished, v1.stopped, v1.lost), (3, 1, 1, 1));
    assert_eq!(
        v1.buckets.iter().sum::<u32>(),
        2,
        "a lost task has no duration"
    );
    assert_eq!(v1.dur_sum_ms, 10 * MIN_MS);
    let v2 = sums.iter().find(|s| s.prompt_version == "v2").unwrap();
    assert_eq!((v2.n, v2.errored), (1, 1));
}

#[test]
fn rates_ignore_lost_and_open() {
    let mut rows = many(4, "api", "v1", 10, Outcome::Stopped);
    rows.extend(many(2, "api", "v1", 10, Outcome::Finished));
    rows.extend(many(2, "api", "v1", 10, Outcome::Lost));
    rows.push(TaskRow {
        ended_at: None,
        ..task("api", "v1", 10, Outcome::Open, 0)
    });
    let d = build_digest(&rows, &[], &[], &[]);
    let g = role_group(&d, "v1");
    assert_eq!(g.counted, 6);
    assert_eq!(g.stopped_permille, 666);
}

#[test]
fn flag_needs_min_sample() {
    let few = build_digest(&many(7, "api", "v1", 10, Outcome::Stopped), &[], &[], &[]);
    assert!(few.flags.is_empty());
    let enough = build_digest(&many(8, "api", "v1", 10, Outcome::Stopped), &[], &[], &[]);
    let role_flags: Vec<_> = enough.flags.iter().filter(|f| f.agent.is_none()).collect();
    assert_eq!(role_flags.len(), 1);
    assert_eq!(role_flags[0].kind, FlagKind::StoppedByYou);
}

fn stopped_of_100(version: &str, day: i64, stopped: usize) -> Vec<TaskRow> {
    let mut rows = many(stopped, "api", version, day, Outcome::Stopped);
    rows.extend(many(100 - stopped, "api", version, day, Outcome::Finished));
    rows
}

#[test]
fn version_comparison_flags_a_twenty_point_change() {
    let mut rows = stopped_of_100("a", 10, 50);
    rows.extend(stopped_of_100("b", 11, 30));
    let d = build_digest(&rows, &[], &[], &[]);
    assert_eq!(d.version_changes.len(), 1);
    assert_eq!(d.version_changes[0].delta_points, -20);
    assert_eq!(
        (
            d.version_changes[0].from.as_str(),
            d.version_changes[0].to.as_str()
        ),
        ("a", "b")
    );

    let mut near = stopped_of_100("a", 10, 50);
    near.extend(stopped_of_100("b", 11, 31));
    assert!(
        build_digest(&near, &[], &[], &[])
            .version_changes
            .is_empty()
    );
}

#[test]
fn approved_proposal_effect_compares_before_and_after() {
    let mut rows = many(8, "api", "a", 10, Outcome::Stopped);
    rows.extend(many(2, "api", "a", 10, Outcome::Finished));
    rows.extend(many(2, "api", "b", 12, Outcome::Stopped));
    rows.extend(many(8, "api", "b", 12, Outcome::Finished));
    let approved = ProposalRecord {
        card: CardId(1),
        kind: "edit role".to_string(),
        outcome: "approved".to_string(),
        role: Some("Backend".to_string()),
        answered_at: Millis(day_start(11)),
    };
    let rejected = ProposalRecord {
        card: CardId(2),
        outcome: "rejected".to_string(),
        ..approved.clone()
    };
    let d = build_digest(&rows, &[], &[approved, rejected], &[]);
    let effect = d.proposals[0].effect.as_ref().unwrap();
    assert_eq!((effect.n_before, effect.stopped_before_permille), (10, 800));
    assert_eq!((effect.n_after, effect.stopped_after_permille), (10, 200));
    assert!(d.proposals[1].effect.is_none());
}

#[test]
fn old_days_are_read_from_summaries_with_an_approximate_median() {
    let summaries = fold_rows(&many(9, "api", "v1", 5, Outcome::Finished));
    let d = build_digest(&[], &summaries, &[], &[]);
    let g = role_group(&d, "v1");
    assert_eq!(g.counted, 9);
    assert!(!g.median_exact);
    assert_eq!(g.median_ms, Some(7 * MIN_MS + 30_000)); // the 5-10 minute bucket's midpoint
}

#[test]
fn digest_is_cut_at_the_limit() {
    let small = build_digest(&many(8, "api", "v1", 10, Outcome::Finished), &[], &[], &[]);
    assert!(!small.truncated);
    let mut rows = Vec::new();
    for n in 0..800 {
        rows.push(task(
            &format!("agent-{n:04}-svc"),
            &format!("version-{n:04}"),
            10,
            Outcome::Stopped,
            4,
        ));
    }
    let big = build_digest(&rows, &[], &[], &[]);
    assert!(big.truncated);
    assert!(serde_json::to_string(&big).unwrap().len() <= DIGEST_MAX_BYTES);
}

#[test]
fn feature_ids_are_unique_and_match_their_serde_names() {
    let mut ids: Vec<&str> = Feature::ALL.iter().map(|f| f.id()).collect();
    for f in Feature::ALL {
        assert_eq!(serde_json::to_string(f).unwrap(), format!("\"{}\"", f.id()));
    }
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total);
}

#[test]
fn constants_and_default_limits_match_the_design() {
    assert_eq!(REVIEW_AFTER_TASKS, 20);
    assert_eq!(MIN_SAMPLE, 8);
    assert_eq!(MAX_REVIEW_PROPOSALS, 3);
    assert_eq!(REASON_MAX, 200);
    assert_eq!(RAW_MAX_ROWS, 100_000);
    assert_eq!(DIGEST_MAX_BYTES, 16 * 1024);
    assert_eq!(PROMPT_TEXT_MAX, 8 * 1024);
    assert_eq!(DURATION_BOUNDS_MIN, [1, 2, 5, 10, 20, 45, 90]);
    let limits = RetentionLimits::default();
    assert_eq!(
        (limits.raw_days, limits.summary_days, limits.raw_max_rows),
        (14, 183, 100_000)
    );
}

#[test]
fn task_outcome_maps_the_status_table() {
    use crate::status::AgentState::{Errored, Finished, Idle, Starting, Stopped, Waiting, Working};
    for from in [Working, Waiting] {
        assert_eq!(task_outcome(from, Finished, true), Some(Outcome::Finished));
        assert_eq!(task_outcome(from, Idle, true), Some(Outcome::Finished));
        assert_eq!(task_outcome(from, Errored, true), Some(Outcome::Errored));
        assert_eq!(task_outcome(from, Stopped, true), Some(Outcome::Stopped));
        assert_eq!(task_outcome(from, Stopped, false), Some(Outcome::Lost));
        assert_eq!(task_outcome(from, Working, true), None);
        assert_eq!(task_outcome(from, Waiting, true), None);
    }
    for from in [Starting, Finished, Idle, Stopped, Errored] {
        assert_eq!(
            task_outcome(from, Stopped, true),
            None,
            "{from:?} has no task to close"
        );
    }
}

#[test]
fn prompt_hash_is_stable_and_follows_the_whole_text() {
    assert_eq!(prompt_hash("a"), prompt_hash("a"));
    assert_ne!(prompt_hash("a"), prompt_hash("b"));
    assert_eq!(prompt_hash("").len(), 16);
    let long = "x".repeat(PROMPT_TEXT_MAX + 10);
    assert_ne!(prompt_hash(&long), prompt_hash(&long[..PROMPT_TEXT_MAX]));
}

#[test]
fn prompt_text_is_cut_on_a_character_boundary() {
    let text = "é".repeat(PROMPT_TEXT_MAX);
    let cut = prompt_text(&text);
    assert!(cut.len() <= PROMPT_TEXT_MAX);
    assert!(text.starts_with(cut));
    assert_eq!(prompt_text("short"), "short");
}
