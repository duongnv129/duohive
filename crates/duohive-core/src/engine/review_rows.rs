//! The review card's headline figures (UI §4.14): the roles with the most counted tasks since
//! the last review, one row per role.

use std::collections::{BTreeMap, BTreeSet};

use crate::card::ReviewRow;
use crate::names::AgentName;
use crate::org::Org;
use crate::usage::{DailySummary, Outcome, TaskRow};

/// The most roles a review card shows figures for.
const HEADLINE_ROLES: usize = 3;

/// A role in the current org: its team, if any, and its name.
type RoleKey = (Option<String>, String);

#[derive(Default)]
struct Tally {
    tasks: u32,
    stopped: u32,
    errored: u32,
    waits: u32,
}

/// Rows of the busiest roles, from the raw rows and the daily summaries. Versions of a prompt
/// are one role, and a task stays with the role it was recorded under. A role name two teams
/// share is shown as `Team/Role`.
pub(super) fn headline_rows(
    rows: &[TaskRow],
    summaries: &[DailySummary],
    org: &Org,
) -> Vec<ReviewRow> {
    let mut tallies: BTreeMap<RoleKey, Tally> = BTreeMap::new();
    for row in rows {
        let (stopped, errored) = (
            row.outcome == Outcome::Stopped,
            row.outcome == Outcome::Errored,
        );
        if !(stopped || errored || row.outcome == Outcome::Finished) {
            continue;
        }
        let t = tallies
            .entry(key_of(org, &row.agent, &row.role))
            .or_default();
        t.tasks += 1;
        t.stopped += u32::from(stopped);
        t.errored += u32::from(errored);
        t.waits += row.waits;
    }
    for s in summaries {
        let t = tallies.entry(key_of(org, &s.agent, &s.role)).or_default();
        t.tasks += s.finished + s.errored + s.stopped;
        t.stopped += s.stopped;
        t.errored += s.errored;
        t.waits += s.waits;
    }
    let shared = shared_role_names(org);
    let mut out: Vec<ReviewRow> = tallies
        .iter()
        .filter(|(_, t)| t.tasks > 0)
        .map(|((team, role), t)| ReviewRow {
            role: match team {
                Some(team) if shared.contains(role.as_str()) => format!("{team}/{role}"),
                _ => role.clone(),
            },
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

/// The role a task counts under: the one recorded, in the agent's team while the agent is still
/// in a role of that name (an agent moved since keeps its old figures under the old name).
fn key_of(org: &Org, agent: &AgentName, recorded: &str) -> RoleKey {
    let team = org
        .find_agent(agent)
        .filter(|loc| loc.role.name.as_str() == recorded)
        .and_then(|loc| loc.team.map(|t| t.name.as_str().to_owned()));
    (team, recorded.to_owned())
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
