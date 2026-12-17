//! Tests for the review card's headline rows (UI §4.14).

use super::headline_rows;
use crate::names::AgentName;
use crate::org::{Org, Team};
use crate::testkit::example_org;
use crate::time::Millis;
use crate::usage::{Outcome, TaskRow};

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
            rows.push(task("pay-qa", "QA", v, Outcome::Finished, 1));
        }
    }
    rows.push(task("pay-qa", "QA", "v2", Outcome::Stopped, 0));
    rows.push(task("pay-qa", "QA", "v2", Outcome::Errored, 3));
    rows.push(task("pay-qa", "QA", "v2", Outcome::Lost, 9));
    let got = headline_rows(&rows, &org);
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
        task("pay-qa", "QA", "v1", Outcome::Finished, 0),
        task("pay-qa", "QA", "v1", Outcome::Finished, 0),
        task("growth-qa", "QA", "v1", Outcome::Finished, 0),
        task("squad-1", "Generalist", "v1", Outcome::Finished, 0),
    ];
    let names: Vec<_> = headline_rows(&rows, &org)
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
        ("pay-qa", "QA", 4),
        ("auth-service", "Backend", 3),
        ("squad-1", "Generalist", 2),
    ];
    let mut all: Vec<TaskRow> = rows
        .iter()
        .flat_map(|(a, r, n)| (0..*n).map(move |_| task(a, r, "v1", Outcome::Finished, 0)))
        .collect();
    all.push(task("billing-api", "Backend", "v1", Outcome::Finished, 0));
    let got = headline_rows(&all, &org);
    assert_eq!(got.iter().map(|r| r.tasks).collect::<Vec<_>>(), [4, 4, 2]);
}
