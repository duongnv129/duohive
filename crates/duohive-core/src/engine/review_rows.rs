//! The review card's headline figures (UI §4.14): the roles with the most counted tasks since
//! the last review, one row per role.

use std::collections::{BTreeMap, BTreeSet};

use crate::card::ReviewRow;
use crate::org::Org;
use crate::usage::{DailySummary, Outcome, ROLE_SEP, TaskRow};

/// The most roles a review card shows figures for.
const HEADLINE_ROLES: usize = 3;

#[derive(Default)]
struct Tally {
    tasks: u32,
    stopped: u32,
    errored: u32,
    waits: u32,
}

/// Rows of the busiest roles, from the raw rows and the daily summaries. Versions of a prompt
/// are one role, and a task stays with the role (and team) it was recorded under. A role name
/// two roles in the org share is shown as `Team/Role`, otherwise as the bare name.
pub(super) fn headline_rows(
    rows: &[TaskRow],
    summaries: &[DailySummary],
    org: &Org,
) -> Vec<ReviewRow> {
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    for row in rows {
        let (stopped, errored) = (
            row.outcome == Outcome::Stopped,
            row.outcome == Outcome::Errored,
        );
        if !(stopped || errored || row.outcome == Outcome::Finished) {
            continue;
        }
        let t = tallies.entry(row.role.as_str()).or_default();
        t.tasks += 1;
        t.stopped += u32::from(stopped);
        t.errored += u32::from(errored);
        t.waits += row.waits;
    }
    for s in summaries {
        let t = tallies.entry(s.role.as_str()).or_default();
        t.tasks += s.finished + s.errored + s.stopped;
        t.stopped += s.stopped;
        t.errored += s.errored;
        t.waits += s.waits;
    }
    let shared = shared_role_names(org);
    let mut out: Vec<ReviewRow> = tallies
        .iter()
        .filter(|(_, t)| t.tasks > 0)
        .map(|(label, t)| ReviewRow {
            role: shown(label, &shared),
            tasks: t.tasks,
            stopped: t.stopped,
            errored: t.errored,
            waits_centi: (t.waits * 200 + t.tasks) / (2 * t.tasks),
        })
        .collect();
    out.sort_by(|a, b| b.tasks.cmp(&a.tasks).then_with(|| a.role.cmp(&b.role)));
    out.truncate(HEADLINE_ROLES);
    out
}

/// `Team/Role` when the role name is shared, else the role alone.
fn shown(label: &str, shared: &BTreeSet<&str>) -> String {
    match label.split_once(ROLE_SEP) {
        Some((team, role)) if shared.contains(role) => format!("{team}/{role}"),
        Some((_, role)) => role.to_owned(),
        None => label.to_owned(),
    }
}

/// Role names that more than one role in the org carries.
fn shared_role_names(org: &Org) -> BTreeSet<&str> {
    let mut seen = BTreeSet::new();
    let mut shared = BTreeSet::new();
    let roles = org
        .teams
        .iter()
        .flat_map(|t| t.roles.iter())
        .chain(org.roles.iter());
    for role in roles {
        if !seen.insert(role.name.as_str()) {
            shared.insert(role.name.as_str());
        }
    }
    shared
}

#[cfg(test)]
mod tests;
