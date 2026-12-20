//! Tests for the review card's headline rows (UI §4.14).

use super::headline_rows;
use crate::names::AgentName;
use crate::org::{Org, Team};
use crate::testkit::example_org;
use crate::time::Millis;
use crate::usage::{DailySummary, Outcome, TaskRow};

fn task(agent: &str, role: &str, version: &str, outcome: Outcome, waits: u32) -> TaskRow {
    TaskRow {
        id: 0,
        agent: AgentName::parse(agent).unwrap(),
        role: role.to_owned(),
        prompt_version: version.to_owned(),
        started_at: Millis(1),
        ended_at: Some(Millis(2)),
        outcome,
        waits,
        followed_up: false,
    }
}

/// Payments/QA (pay-qa) and a second team, Growth, with its own QA role (growth-qa).
fn two_qa_teams() -> Org {
    let mut org = example_org();
    let mut growth: Team = org.teams[0].clone();
    growth.name = crate::names::NodeName::parse("Growth").unwrap();
    growth.roles.remove(0);
    growth.roles[0].agents[0].name = AgentName::parse("growth-qa").unwrap();
    org.teams.push(growth);
    org
}

#[test]
fn versions_of_one_role_are_one_row_with_exact_counts() {
    let org = example_org();
    let mut rows = Vec::new();
    for v in ["v1", "v2"] {
        for _ in 0..10 {
            rows.push(task("pay-qa", "Payments › QA", v, Outcome::Finished, 1));
        }
    }
    rows.push(task("pay-qa", "Payments › QA", "v2", Outcome::Stopped, 0));
    rows.push(task("pay-qa", "Payments › QA", "v2", Outcome::Errored, 3));
    rows.push(task("pay-qa", "Payments › QA", "v2", Outcome::Lost, 9));
    let got = headline_rows(&rows, &[], &org);
    assert_eq!(got.len(), 1, "one row per role");
    let r = &got[0];
    assert_eq!(
        (
            r.role.as_str(),
            r.tasks,
            r.stopped,
            r.errored,
            r.waits_centi
        ),
        ("QA", 22, 1, 1, 105),
        "lost tasks count in no figure"
    );
}

#[test]
fn a_role_name_two_teams_share_shows_its_team() {
    let org = two_qa_teams();
    let rows = [
        task("pay-qa", "Payments › QA", "v1", Outcome::Finished, 0),
        task("pay-qa", "Payments › QA", "v1", Outcome::Finished, 0),
        task("growth-qa", "Growth › QA", "v1", Outcome::Finished, 0),
        task("squad-1", "Generalist", "v1", Outcome::Finished, 0),
    ];
    let names: Vec<_> = headline_rows(&rows, &[], &org)
        .into_iter()
        .map(|r| (r.role, r.tasks))
        .collect();
    assert_eq!(
        names,
        [
            ("Payments/QA".to_owned(), 2),
            ("Generalist".to_owned(), 1),
            ("Growth/QA".to_owned(), 1)
        ]
    );
}

#[test]
fn only_the_three_busiest_roles_are_shown() {
    let org = example_org();
    let rows = [
        ("pay-qa", "Payments › QA", 4),
        ("auth-service", "Payments › Backend", 3),
        ("squad-1", "Generalist", 2),
    ];
    let mut all: Vec<TaskRow> = rows
        .iter()
        .flat_map(|(a, r, n)| (0..*n).map(move |_| task(a, r, "v1", Outcome::Finished, 0)))
        .collect();
    all.push(task(
        "billing-api",
        "Payments › Backend",
        "v1",
        Outcome::Finished,
        0,
    ));
    all.push(task(
        "growth-qa",
        "Growth › Ops",
        "v1",
        Outcome::Finished,
        0,
    ));
    let got = headline_rows(&all, &[], &org);
    assert_eq!(got.iter().map(|r| r.tasks).collect::<Vec<_>>(), [4, 4, 2]);
    assert!(
        got.iter().all(|r| r.role != "Growth"),
        "a fourth role was shown"
    );
}

#[test]
fn a_shared_role_name_is_qualified_even_when_only_one_team_has_tasks() {
    let org = two_qa_teams();
    let rows = [task("pay-qa", "Payments › QA", "v1", Outcome::Finished, 0)];
    assert_eq!(headline_rows(&rows, &[], &org)[0].role, "Payments/QA");
}

#[test]
fn tasks_stay_with_the_role_recorded_when_the_agent_has_since_moved() {
    let org = example_org();
    // pay-qa is a QA agent now; this task was recorded when it was in Backend.
    let rows = [task(
        "pay-qa",
        "Payments › Backend",
        "v1",
        Outcome::Finished,
        0,
    )];
    let got = headline_rows(&rows, &[], &org);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].role, "Backend");
}

#[test]
fn daily_summaries_count_with_the_raw_rows_under_the_same_role() {
    let org = example_org();
    let rows = [task("pay-qa", "Payments › QA", "v1", Outcome::Finished, 2)];
    let old = DailySummary {
        day: 1,
        agent: AgentName::parse("pay-qa").unwrap(),
        role: "Payments › QA".to_owned(),
        prompt_version: "v0".to_owned(),
        n: 5,
        finished: 3,
        errored: 1,
        stopped: 0,
        lost: 1,
        followed_up: 0,
        waits: 4,
        dur_sum_ms: 0,
        buckets: [0; 8],
    };
    let got = headline_rows(&rows, &[old], &org);
    assert_eq!(got.len(), 1);
    let r = &got[0];
    assert_eq!(
        (r.tasks, r.errored, r.waits_centi),
        (5, 1, 120),
        "lost tasks are not counted"
    );
}

#[test]
fn tasks_recorded_in_one_team_stay_there_when_the_agent_moves_to_a_same_named_role() {
    // growth-qa is in Growth now; its earlier tasks were recorded as Payments › QA.
    let org = two_qa_teams();
    let rows = [
        task("growth-qa", "Payments › QA", "v1", Outcome::Finished, 0),
        task("growth-qa", "Growth › QA", "v1", Outcome::Finished, 0),
        task("growth-qa", "Growth › QA", "v1", Outcome::Finished, 0),
    ];
    let got: Vec<_> = headline_rows(&rows, &[], &org)
        .into_iter()
        .map(|r| (r.role, r.tasks))
        .collect();
    assert_eq!(
        got,
        [("Growth/QA".to_owned(), 2), ("Payments/QA".to_owned(), 1)]
    );
}
