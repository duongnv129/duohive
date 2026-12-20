//! What DuoHive records about its own use, and the pure figures built from it (TD §5.8).
//!
//! No I/O here: the engine writes the rows through the store port, and the digest is a pure
//! function over what the store returns.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::card::CardId;
use crate::names::AgentName;
use crate::status::AgentState;
use crate::time::Millis;

mod digest;
mod feature;

pub use digest::{
    Digest, Flag, FlagKind, GroupStats, ProposalEffect, ProposalOutcome, VersionChange,
    build_digest,
};
pub use feature::Feature;

/// Finished tasks since the last review that raise a review card.
pub const REVIEW_AFTER_TASKS: u32 = 20;
/// Fewest counted tasks a group needs before a figure about it is flagged.
pub const MIN_SAMPLE: u32 = 8;
/// Most changes one review may propose.
pub const MAX_REVIEW_PROPOSALS: u32 = 3;
/// Longest `reason` a proposal may carry, in characters.
pub const REASON_MAX: usize = 200;
/// How soon after a task closes your input counts as a follow-up.
pub const FOLLOW_UP_WINDOW: Duration = Duration::from_secs(10 * 60);
/// How often the engine writes its in-memory counts.
pub const COUNTER_FLUSH: Duration = Duration::from_secs(60);
/// How long an approved review's proposal limit stays open.
pub const REVIEW_OPEN_LIMIT: Duration = Duration::from_secs(30 * 60);
/// Most raw task rows kept, whatever their age.
pub const RAW_MAX_ROWS: usize = 100_000;
/// Default days a raw task row is kept before it is folded into a summary.
pub const DEFAULT_RAW_DAYS: u32 = 14;
/// Default days a summary and a counter are kept (about six months).
pub const DEFAULT_SUMMARY_DAYS: u32 = 183;
/// Upper bounds, in minutes, of the first seven duration buckets; the eighth is open-ended.
pub const DURATION_BOUNDS_MIN: [u32; 7] = [1, 2, 5, 10, 20, 45, 90];
/// Largest digest `read_stats` and `duohive stats --json` return.
pub const DIGEST_MAX_BYTES: usize = 16 * 1024;
/// Longest prompt text kept per prompt version.
pub const PROMPT_TEXT_MAX: usize = 8 * 1024;

pub(crate) const MS_PER_MIN: u64 = 60_000;
/// Milliseconds in one UTC day.
pub const MS_PER_DAY: u64 = 86_400_000;

/// How a task ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Still running.
    Open,
    /// The agent finished or went idle.
    Finished,
    /// An error.
    Errored,
    /// Stopped by you, or by Duo through a card.
    Stopped,
    /// The window went with no stop (a restart or a dead tmux); it counts in no rate.
    Lost,
}

/// One task: a working period of an agent other than Duo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRow {
    /// Row id; 0 until the store has inserted it.
    pub id: u64,
    /// The agent.
    pub agent: AgentName,
    /// The agent's role, as shown.
    pub role: String,
    /// Hash of the stacked prompt the launch used.
    pub prompt_version: String,
    /// When it started.
    pub started_at: Millis,
    /// When it ended; `None` while open.
    pub ended_at: Option<Millis>,
    /// How it ended.
    pub outcome: Outcome,
    /// How often it waited on you.
    pub waits: u32,
    /// Whether you sent the agent input soon after it ended.
    pub followed_up: bool,
}

/// Between a team and a role in a recorded role (the breadcrumb separator names cannot hold).
pub const ROLE_SEP: &str = " › ";

/// The role a task is recorded under: `Team › Role`, or the bare name for a root role, so two
/// teams' same-named roles stay apart and a moved agent's old tasks stay where they were.
pub fn role_label(team: Option<&str>, role: &str) -> String {
    team.map_or_else(|| role.to_owned(), |t| format!("{t}{ROLE_SEP}{role}"))
}

/// Closed tasks of one UTC day, agent and prompt version, folded from raw rows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailySummary {
    /// Days since the unix epoch (UTC).
    pub day: i64,
    /// The agent.
    pub agent: AgentName,
    /// The agent's role.
    pub role: String,
    /// The prompt version.
    pub prompt_version: String,
    /// Closed tasks, `lost` ones included.
    pub n: u32,
    /// Finished tasks.
    pub finished: u32,
    /// Errored tasks.
    pub errored: u32,
    /// Stopped tasks.
    pub stopped: u32,
    /// Lost tasks.
    pub lost: u32,
    /// Counted tasks that were followed up.
    pub followed_up: u32,
    /// Waits across counted tasks.
    pub waits: u32,
    /// Total duration of counted tasks.
    pub dur_sum_ms: u64,
    /// Counted tasks by duration (`DURATION_BOUNDS_MIN`).
    pub buckets: [u32; 8],
}

/// A past proposal's answer, for the digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalRecord {
    /// The card.
    pub card: CardId,
    /// What kind of change, in a few words.
    pub kind: String,
    /// `approved`, `edited` or `rejected`.
    pub outcome: String,
    /// The role it changed; `None` for an org or team change, which touches every role.
    pub role: Option<String>,
    /// When you answered it.
    pub answered_at: Millis,
}

/// Everything the store holds that a digest reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageRows {
    /// Raw task rows.
    pub raw: Vec<TaskRow>,
    /// Daily summaries (days older than the raw rows).
    pub summaries: Vec<DailySummary>,
    /// Feature counts over the window.
    pub counters: Vec<(Feature, u32)>,
    /// Answered proposals.
    pub proposals: Vec<ProposalRecord>,
}

/// How long recorded data is kept (TD §5.8, *Retention and rotation*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetentionLimits {
    /// Days a raw row is kept.
    pub raw_days: u32,
    /// Days a summary and a counter are kept.
    pub summary_days: u32,
    /// Most raw rows kept.
    pub raw_max_rows: usize,
}

impl Default for RetentionLimits {
    fn default() -> Self {
        Self {
            raw_days: DEFAULT_RAW_DAYS,
            summary_days: DEFAULT_SUMMARY_DAYS,
            raw_max_rows: RAW_MAX_ROWS,
        }
    }
}

/// How a task ended, when a status change from `from` to `to` ends one (TD §5.8): only a move out
/// of `working` or `waiting` does. A stop by you or a card is `Stopped`; without
/// `stopped_by_user` (the window went with no stop) it is `Lost`.
pub fn task_outcome(from: AgentState, to: AgentState, stopped_by_user: bool) -> Option<Outcome> {
    use AgentState::{Errored, Finished, Idle, Stopped, Waiting, Working};
    if !matches!(from, Working | Waiting) {
        return None;
    }
    match to {
        Finished | Idle => Some(Outcome::Finished),
        Errored => Some(Outcome::Errored),
        Stopped if stopped_by_user => Some(Outcome::Stopped),
        Stopped => Some(Outcome::Lost),
        _ => None,
    }
}

/// A stable name for a stacked prompt: its FNV-1a 64-bit hash, in hex. It needs to be stable,
/// not secret.
pub fn prompt_hash(text: &str) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let hash = text
        .bytes()
        .fold(OFFSET, |h, b| (h ^ u64::from(b)).wrapping_mul(PRIME));
    format!("{hash:016x}")
}

/// `text` cut to `PROMPT_TEXT_MAX` bytes at a character boundary: what is kept of a prompt version.
pub fn prompt_text(text: &str) -> &str {
    let mut end = text.len().min(PROMPT_TEXT_MAX);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.get(..end).unwrap_or_default()
}

/// The UTC day (days since the epoch) of an instant.
pub fn day_of(at: Millis) -> i64 {
    i64::try_from(at.0 / MS_PER_DAY).unwrap_or(i64::MAX)
}

/// Which of the eight duration buckets a duration falls in.
pub fn duration_bucket(ms: u64) -> usize {
    DURATION_BOUNDS_MIN
        .iter()
        .position(|bound| ms < u64::from(*bound) * MS_PER_MIN)
        .unwrap_or(DURATION_BOUNDS_MIN.len())
}

/// The middle bucket's midpoint (the open last bucket reports its lower bound); `None` with no tasks.
pub fn median_ms(buckets: &[u32; 8]) -> Option<u64> {
    let total: u64 = buckets.iter().map(|n| u64::from(*n)).sum();
    if total == 0 {
        return None;
    }
    let rank = total.div_ceil(2);
    let mut seen = 0u64;
    for (i, n) in buckets.iter().enumerate() {
        seen += u64::from(*n);
        if seen >= rank {
            return Some(bucket_midpoint_ms(i));
        }
    }
    None
}

fn bucket_midpoint_ms(i: usize) -> u64 {
    let bound = |k: usize| u64::from(DURATION_BOUNDS_MIN.get(k).copied().unwrap_or(0));
    match i {
        0 => bound(0) * MS_PER_MIN / 2,
        i if i >= DURATION_BOUNDS_MIN.len() => bound(DURATION_BOUNDS_MIN.len() - 1) * MS_PER_MIN,
        i => (bound(i - 1) + bound(i)) * MS_PER_MIN / 2,
    }
}

/// Folds closed raw rows into daily summaries (open rows are skipped).
pub fn fold_rows(rows: &[TaskRow]) -> Vec<DailySummary> {
    let mut out: Vec<DailySummary> = Vec::new();
    for row in rows.iter().filter(|r| r.outcome != Outcome::Open) {
        let day = day_of(row.started_at);
        let found = out.iter().position(|s| {
            s.day == day
                && s.agent == row.agent
                && s.role == row.role
                && s.prompt_version == row.prompt_version
        });
        let i = found.unwrap_or_else(|| {
            out.push(DailySummary {
                day,
                agent: row.agent.clone(),
                role: row.role.clone(),
                prompt_version: row.prompt_version.clone(),
                n: 0,
                finished: 0,
                errored: 0,
                stopped: 0,
                lost: 0,
                followed_up: 0,
                waits: 0,
                dur_sum_ms: 0,
                buckets: [0; 8],
            });
            out.len() - 1
        });
        if let Some(s) = out.get_mut(i) {
            add_row(s, row);
        }
    }
    out
}

fn add_row(s: &mut DailySummary, row: &TaskRow) {
    s.n += 1;
    match row.outcome {
        Outcome::Lost => {
            s.lost += 1;
            return;
        }
        Outcome::Finished => s.finished += 1,
        Outcome::Errored => s.errored += 1,
        Outcome::Stopped => s.stopped += 1,
        Outcome::Open => return,
    }
    s.followed_up += u32::from(row.followed_up);
    s.waits += row.waits;
    let ms = row
        .ended_at
        .map_or(0, |end| (end - row.started_at).as_millis());
    let ms = u64::try_from(ms).unwrap_or(u64::MAX);
    s.dur_sum_ms = s.dur_sum_ms.saturating_add(ms);
    if let Some(b) = s.buckets.get_mut(duration_bucket(ms)) {
        *b += 1;
    }
}

#[cfg(test)]
mod tests;
