//! The digest: rates and flags computed from recorded tasks, for Duo and `duohive stats`.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    DIGEST_MAX_BYTES, DailySummary, Feature, MIN_SAMPLE, Outcome, ProposalRecord, TaskRow, day_of,
    duration_bucket, median_ms,
};
use crate::names::AgentName;

const STOPPED_FLAG_PERMILLE: u32 = 300;
const ERRORED_FLAG_PERMILLE: u32 = 200;
const FOLLOWED_UP_FLAG_PERMILLE: u32 = 400;
const WAITS_FLAG_CENTI: u32 = 200;
const VERSION_CHANGE_POINTS: i32 = 20;

/// Figures for one role (or one agent) on one prompt version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupStats {
    /// The role.
    pub role: String,
    /// The agent; `None` for a role-wide group.
    pub agent: Option<AgentName>,
    /// The prompt version.
    pub prompt_version: String,
    /// First UTC day with a task in the group.
    pub first_day: i64,
    /// Finished, errored and stopped tasks (lost and open ones count in no rate).
    pub counted: u32,
    /// Stopped tasks per thousand counted.
    pub stopped_permille: u32,
    /// Errored tasks per thousand counted.
    pub errored_permille: u32,
    /// Followed-up tasks per thousand counted.
    pub followed_up_permille: u32,
    /// Waits per task, times 100.
    pub waits_per_task_centi: u32,
    /// Median duration; a bucket midpoint when any old day contributes.
    pub median_ms: Option<u64>,
    /// Whether `median_ms` comes from exact durations.
    pub median_exact: bool,
}

/// What a flag says is high.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    /// Many tasks were stopped by you.
    StoppedByYou,
    /// Many tasks errored.
    Errored,
    /// You often sent input right after a task ended.
    FollowedUp,
    /// Tasks often waited on you.
    WaitsOften,
}

/// A group whose figure is worth a look.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Flag {
    /// The role.
    pub role: String,
    /// The agent; `None` for a role-wide flag.
    pub agent: Option<AgentName>,
    /// The prompt version.
    pub prompt_version: String,
    /// What is high.
    pub kind: FlagKind,
    /// The figure: permille, or centi-waits for `WaitsOften`.
    pub value: u32,
}

/// A role's stopped rate moved by 20 points or more between two prompt versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VersionChange {
    /// The role.
    pub role: String,
    /// The older version.
    pub from: String,
    /// The newer version.
    pub to: String,
    /// Change in the stopped rate, in percentage points.
    pub delta_points: i32,
}

/// Stopped rate around an approved proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProposalEffect {
    /// Counted tasks before it was answered.
    pub n_before: u32,
    /// Stopped rate before, per thousand.
    pub stopped_before_permille: u32,
    /// Counted tasks after.
    pub n_after: u32,
    /// Stopped rate after, per thousand.
    pub stopped_after_permille: u32,
}

/// A past proposal and, when it changed something and enough tasks surround it, its effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProposalOutcome {
    /// The answered proposal.
    pub record: ProposalRecord,
    /// Before and after; `None` for a rejection or a thin sample.
    pub effect: Option<ProposalEffect>,
}

/// One feature's count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FeatureCount {
    /// The feature.
    pub feature: Feature,
    /// Times used in the window.
    pub n: u32,
}

/// The figures Duo reads in a review and `duohive stats --json` prints.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Digest {
    /// Role-wide groups.
    pub roles: Vec<GroupStats>,
    /// Per-agent groups.
    pub agents: Vec<GroupStats>,
    /// Figures worth a look.
    pub flags: Vec<Flag>,
    /// Role stopped-rate changes between prompt versions.
    pub version_changes: Vec<VersionChange>,
    /// Past proposals and their effects.
    pub proposals: Vec<ProposalOutcome>,
    /// Feature use.
    pub features: Vec<FeatureCount>,
    /// Whether the digest was cut to fit `DIGEST_MAX_BYTES`.
    pub truncated: bool,
}

#[derive(Default)]
struct Acc {
    first_day: Option<i64>,
    finished: u32,
    errored: u32,
    stopped: u32,
    followed_up: u32,
    waits: u32,
    buckets: [u32; 8],
    durations: Vec<u64>,
    has_summary: bool,
}

impl Acc {
    fn touch(&mut self, day: i64) {
        self.first_day = Some(self.first_day.map_or(day, |d| d.min(day)));
    }

    fn add_row(&mut self, row: &TaskRow) {
        self.touch(day_of(row.started_at));
        match row.outcome {
            Outcome::Finished => self.finished += 1,
            Outcome::Errored => self.errored += 1,
            Outcome::Stopped => self.stopped += 1,
            Outcome::Open | Outcome::Lost => return,
        }
        self.followed_up += u32::from(row.followed_up);
        self.waits += row.waits;
        let ms = row
            .ended_at
            .map_or(0, |end| (end - row.started_at).as_millis());
        let ms = u64::try_from(ms).unwrap_or(u64::MAX);
        self.durations.push(ms);
        if let Some(b) = self.buckets.get_mut(duration_bucket(ms)) {
            *b += 1;
        }
    }

    fn add_summary(&mut self, s: &DailySummary) {
        self.touch(s.day);
        self.has_summary = true;
        self.finished += s.finished;
        self.errored += s.errored;
        self.stopped += s.stopped;
        self.followed_up += s.followed_up;
        self.waits += s.waits;
        for (a, b) in self.buckets.iter_mut().zip(s.buckets) {
            *a += b;
        }
    }

    fn counted(&self) -> u32 {
        self.finished + self.errored + self.stopped
    }

    fn stats(&self, role: &str, agent: Option<&AgentName>, version: &str) -> GroupStats {
        let counted = self.counted();
        let exact = !self.has_summary;
        let median = if exact {
            let mut sorted = self.durations.clone();
            sorted.sort_unstable();
            sorted.get(sorted.len().saturating_sub(1) / 2).copied()
        } else {
            median_ms(&self.buckets)
        };
        GroupStats {
            role: role.to_string(),
            agent: agent.cloned(),
            prompt_version: version.to_string(),
            first_day: self.first_day.unwrap_or(0),
            counted,
            stopped_permille: per(self.stopped, 1000, counted),
            errored_permille: per(self.errored, 1000, counted),
            followed_up_permille: per(self.followed_up, 1000, counted),
            waits_per_task_centi: per(self.waits, 100, counted),
            median_ms: median,
            median_exact: exact,
        }
    }
}

fn per(part: u32, scale: u64, whole: u32) -> u32 {
    if whole == 0 {
        return 0;
    }
    u32::try_from(u64::from(part) * scale / u64::from(whole)).unwrap_or(u32::MAX)
}

type RoleKey = (String, String);
type AgentKey = (String, AgentName, String);

/// Builds the digest from raw rows, daily summaries, answered proposals and counters.
pub fn build_digest(
    raw: &[TaskRow],
    summaries: &[DailySummary],
    proposals: &[ProposalRecord],
    counters: &[(Feature, u32)],
) -> Digest {
    let mut roles: BTreeMap<RoleKey, Acc> = BTreeMap::new();
    let mut agents: BTreeMap<AgentKey, Acc> = BTreeMap::new();
    for row in raw.iter().filter(|r| r.outcome != Outcome::Open) {
        let rk = (row.role.clone(), row.prompt_version.clone());
        roles.entry(rk).or_default().add_row(row);
        let ak = (
            row.role.clone(),
            row.agent.clone(),
            row.prompt_version.clone(),
        );
        agents.entry(ak).or_default().add_row(row);
    }
    for s in summaries {
        let rk = (s.role.clone(), s.prompt_version.clone());
        roles.entry(rk).or_default().add_summary(s);
        let ak = (s.role.clone(), s.agent.clone(), s.prompt_version.clone());
        agents.entry(ak).or_default().add_summary(s);
    }
    let mut role_stats: Vec<GroupStats> = roles
        .iter()
        .map(|((r, v), a)| a.stats(r, None, v))
        .collect();
    let mut agent_stats: Vec<GroupStats> = agents
        .iter()
        .map(|((r, who, v), a)| a.stats(r, Some(who), v))
        .collect();
    role_stats.sort_by_key(|g| std::cmp::Reverse(g.counted));
    agent_stats.sort_by_key(|g| std::cmp::Reverse(g.counted));

    let mut flags = flags_of(&role_stats);
    flags.extend(flags_of(&agent_stats));
    let mut features: Vec<FeatureCount> = counters
        .iter()
        .map(|(feature, n)| FeatureCount {
            feature: *feature,
            n: *n,
        })
        .collect();
    features.sort_by_key(|f| std::cmp::Reverse(f.n));

    let digest = Digest {
        version_changes: version_changes_of(&role_stats),
        proposals: proposals.iter().map(|p| outcome_of(p, raw)).collect(),
        roles: role_stats,
        agents: agent_stats,
        flags,
        features,
        truncated: false,
    };
    cut_to_limit(digest)
}

fn flags_of(groups: &[GroupStats]) -> Vec<Flag> {
    let mut out = Vec::new();
    for g in groups.iter().filter(|g| g.counted >= MIN_SAMPLE) {
        let checks = [
            (
                FlagKind::StoppedByYou,
                g.stopped_permille,
                STOPPED_FLAG_PERMILLE,
            ),
            (FlagKind::Errored, g.errored_permille, ERRORED_FLAG_PERMILLE),
            (
                FlagKind::FollowedUp,
                g.followed_up_permille,
                FOLLOWED_UP_FLAG_PERMILLE,
            ),
            (
                FlagKind::WaitsOften,
                g.waits_per_task_centi,
                WAITS_FLAG_CENTI,
            ),
        ];
        for (kind, value, threshold) in checks {
            if value >= threshold {
                out.push(Flag {
                    role: g.role.clone(),
                    agent: g.agent.clone(),
                    prompt_version: g.prompt_version.clone(),
                    kind,
                    value,
                });
            }
        }
    }
    out
}

fn version_changes_of(roles: &[GroupStats]) -> Vec<VersionChange> {
    let mut by_role: BTreeMap<&str, Vec<&GroupStats>> = BTreeMap::new();
    for g in roles.iter().filter(|g| g.counted >= MIN_SAMPLE) {
        by_role.entry(g.role.as_str()).or_default().push(g);
    }
    let mut out = Vec::new();
    for (role, mut versions) in by_role {
        versions.sort_by(|a, b| {
            (a.first_day, &a.prompt_version).cmp(&(b.first_day, &b.prompt_version))
        });
        for pair in versions.windows(2) {
            let [from, to] = pair else { continue };
            let delta = i32::try_from(to.stopped_permille).unwrap_or(i32::MAX)
                - i32::try_from(from.stopped_permille).unwrap_or(i32::MAX);
            let points = delta / 10;
            if points.abs() >= VERSION_CHANGE_POINTS {
                out.push(VersionChange {
                    role: role.to_string(),
                    from: from.prompt_version.clone(),
                    to: to.prompt_version.clone(),
                    delta_points: points,
                });
            }
        }
    }
    out
}

fn outcome_of(record: &ProposalRecord, raw: &[TaskRow]) -> ProposalOutcome {
    let changed = record.outcome == "approved" || record.outcome == "edited";
    let effect = if changed {
        effect_of(record, raw)
    } else {
        None
    };
    ProposalOutcome {
        record: record.clone(),
        effect,
    }
}

fn effect_of(record: &ProposalRecord, raw: &[TaskRow]) -> Option<ProposalEffect> {
    let side = |after: bool| {
        let (mut counted, mut stopped) = (0u32, 0u32);
        for row in raw {
            let in_role = record.role.as_ref().is_none_or(|r| *r == row.role);
            let counts = matches!(
                row.outcome,
                Outcome::Finished | Outcome::Errored | Outcome::Stopped
            );
            let is_after = row.started_at >= record.answered_at;
            if in_role && counts && is_after == after {
                counted += 1;
                stopped += u32::from(row.outcome == Outcome::Stopped);
            }
        }
        (counted, per(stopped, 1000, counted))
    };
    let (n_before, before) = side(false);
    let (n_after, after) = side(true);
    (n_before >= MIN_SAMPLE && n_after >= MIN_SAMPLE).then_some(ProposalEffect {
        n_before,
        stopped_before_permille: before,
        n_after,
        stopped_after_permille: after,
    })
}

fn json_len(d: &Digest) -> usize {
    serde_json::to_string(d).map_or(usize::MAX, |s| s.len())
}

fn drop_tail<T>(items: &mut Vec<T>, digest_len: usize) {
    let excess = digest_len.saturating_sub(DIGEST_MAX_BYTES);
    let keep = items.len().saturating_sub((excess / 64).max(1));
    items.truncate(keep);
}

/// Drops the least significant entries until the JSON fits; sets `truncated`.
fn cut_to_limit(mut d: Digest) -> Digest {
    while json_len(&d) > DIGEST_MAX_BYTES {
        d.truncated = true;
        let len = json_len(&d);
        if !d.agents.is_empty() {
            drop_tail(&mut d.agents, len);
        } else if !d.features.is_empty() {
            drop_tail(&mut d.features, len);
        } else if !d.proposals.is_empty() {
            drop_tail(&mut d.proposals, len);
        } else if !d.version_changes.is_empty() {
            drop_tail(&mut d.version_changes, len);
        } else if !d.flags.is_empty() {
            drop_tail(&mut d.flags, len);
        } else if !d.roles.is_empty() {
            drop_tail(&mut d.roles, len);
        } else {
            break;
        }
    }
    d
}
