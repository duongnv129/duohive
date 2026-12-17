//! The review card's headline figures (UI §4.14): the roles with the most counted tasks since
//! the last review, one row per role.

use std::collections::BTreeMap;

use crate::card::ReviewRow;
use crate::org::Org;
use crate::usage::{Outcome, TaskRow};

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

/// Rows of the busiest roles. Versions of a prompt are one role. A role name two teams share is
/// shown as `Team/Role` so their figures are not read as one.
pub(super) fn headline_rows(rows: &[TaskRow], org: &Org) -> Vec<ReviewRow> {
    let mut tallies: BTreeMap<RoleKey, Tally> = BTreeMap::new();
    for row in rows {
        if !matches!(
            row.outcome,
            Outcome::Finished | Outcome::Errored | Outcome::Stopped
        ) {
            continue;
        }
        let key = org.find_agent(&row.agent).map_or_else(
            || (None, row.role.clone()),
            |loc| {
                (
                    loc.team.map(|t| t.name.as_str().to_owned()),
                    loc.role.name.as_str().to_owned(),
                )
            },
        );
        let t = tallies.entry(key).or_default();
        t.tasks += 1;
        t.stopped += u32::from(row.outcome == Outcome::Stopped);
        t.errored += u32::from(row.outcome == Outcome::Errored);
        t.waits += row.waits;
    }
    let mut shared: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, role) in tallies.keys() {
        *shared.entry(role).or_default() += 1;
    }
    let mut out: Vec<ReviewRow> = tallies
        .iter()
        .map(|((team, role), t)| ReviewRow {
            role: match team {
                Some(team) if shared[role.as_str()] > 1 => format!("{team}/{role}"),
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

#[cfg(test)]
mod tests;
