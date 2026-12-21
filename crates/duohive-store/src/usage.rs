//! Recorded usage in `state.db` (TD §5.8): tasks, daily summaries, counters, prompt versions.
//!
//! Rotation folds closed raw rows into `task_daily` and deletes what is past its limit, in one
//! transaction. There is no `VACUUM`: freed pages are reused.

use duohive_core::card::{CardChange, CardOutcome};
use duohive_core::names::AgentName;
use duohive_core::ports::StoreError;
use duohive_core::time::Millis;
use duohive_core::usage::{
    DailySummary, Feature, MS_PER_DAY, Outcome, ProposalRecord, RetentionLimits, TaskRow,
    UsageRows, day_of, fold_rows, prompt_text,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::cards::load_answered_review_cards;
use crate::db::{db_err, to_i64};

/// Counters older than this many days before the newest one are left out of a digest.
const COUNTER_WINDOW_DAYS: i64 = 30;

const TASK_COLUMNS: &str =
    "id, agent, role, prompt_version, started_at, ended_at, outcome, waits, followed_up";

const USAGE_OBJECTS: &str = "name IN ('tasks', 'task_daily', 'usage_counters', 'prompt_versions', \
     'reviews', 'usage_erased', 'tasks_started', 'sqlite_autoindex_task_daily_1', 'sqlite_autoindex_usage_counters_1', \
     'sqlite_autoindex_prompt_versions_1')";

fn outcome_text(o: Outcome) -> &'static str {
    match o {
        Outcome::Open => "open",
        Outcome::Finished => "finished",
        Outcome::Errored => "errored",
        Outcome::Stopped => "stopped",
        Outcome::Lost => "lost",
    }
}

fn outcome_from(text: &str) -> Option<Outcome> {
    [
        Outcome::Open,
        Outcome::Finished,
        Outcome::Errored,
        Outcome::Stopped,
        Outcome::Lost,
    ]
    .into_iter()
    .find(|o| outcome_text(*o) == text)
}

fn millis(v: i64) -> Millis {
    Millis(u64::try_from(v).unwrap_or(0))
}

fn count(v: i64) -> u32 {
    u32::try_from(v).unwrap_or(0)
}

fn feature_from(id: &str) -> Option<Feature> {
    Feature::ALL.iter().copied().find(|f| f.id() == id)
}

/// A task row, or the id of one that could not be read.
fn read_task(r: &Row<'_>) -> rusqlite::Result<Result<TaskRow, i64>> {
    let id: i64 = r.get("id")?;
    let agent: String = r.get("agent")?;
    let outcome: String = r.get("outcome")?;
    let ended: Option<i64> = r.get("ended_at")?;
    let (Ok(agent), Some(outcome)) = (AgentName::parse(&agent), outcome_from(&outcome)) else {
        return Ok(Err(id));
    };
    Ok(Ok(TaskRow {
        id: u64::try_from(id).unwrap_or(0),
        agent,
        role: r.get("role")?,
        prompt_version: r.get("prompt_version")?,
        started_at: millis(r.get("started_at")?),
        ended_at: ended.map(millis),
        outcome,
        waits: count(r.get("waits")?),
        followed_up: r.get::<_, i64>("followed_up")? != 0,
    }))
}

fn query_tasks(
    conn: &Connection,
    sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<Vec<TaskRow>, StoreError> {
    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| db_err("cannot read tasks", &e))?;
    let rows = stmt
        .query_map(args, read_task)
        .map_err(|e| db_err("cannot read tasks", &e))?;
    let mut tasks = Vec::new();
    for row in rows {
        match row.map_err(|e| db_err("cannot read a task", &e))? {
            Ok(task) => tasks.push(task),
            Err(id) => tracing::warn!(id, "skipping unreadable task row"),
        }
    }
    Ok(tasks)
}

pub(crate) fn save_task(conn: &Connection, row: &TaskRow) -> Result<u64, StoreError> {
    if row.id == 0 {
        conn.execute(
            "INSERT INTO tasks (agent, role, prompt_version, started_at, ended_at, outcome, waits, followed_up) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                row.agent.as_str(),
                row.role,
                row.prompt_version,
                to_i64(row.started_at.0),
                row.ended_at.map(|m| to_i64(m.0)),
                outcome_text(row.outcome),
                i64::from(row.waits),
                i64::from(row.followed_up),
            ],
        )
        .map_err(|e| db_err("cannot save a task", &e))?;
        return Ok(u64::try_from(conn.last_insert_rowid()).unwrap_or(0));
    }
    conn.execute(
        "UPDATE tasks SET agent = ?1, role = ?2, prompt_version = ?3, started_at = ?4, ended_at = ?5, \
         outcome = ?6, waits = ?7, followed_up = ?8 WHERE id = ?9",
        params![
            row.agent.as_str(),
            row.role,
            row.prompt_version,
            to_i64(row.started_at.0),
            row.ended_at.map(|m| to_i64(m.0)),
            outcome_text(row.outcome),
            i64::from(row.waits),
            i64::from(row.followed_up),
            to_i64(row.id),
        ],
    )
    .map_err(|e| db_err("cannot update a task", &e))?;
    Ok(row.id)
}

pub(crate) fn count_tasks(conn: &Connection) -> Result<usize, StoreError> {
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))
        .map_err(|e| db_err("cannot count tasks", &e))?;
    Ok(usize::try_from(n).unwrap_or(0))
}

/// Finished tasks that ended at or after `at`: raw rows, and the daily summaries of later days.
pub(crate) fn count_finished_since(conn: &Connection, at: Millis) -> Result<u32, StoreError> {
    let raw: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE outcome = 'finished' AND ended_at >= ?1",
            [to_i64(at.0)],
            |r| r.get(0),
        )
        .map_err(|e| db_err("cannot count tasks", &e))?;
    let folded: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(finished), 0) FROM task_daily WHERE day > ?1",
            [day_of(at)],
            |r| r.get(0),
        )
        .map_err(|e| db_err("cannot count tasks", &e))?;
    Ok(u32::try_from(raw + folded).unwrap_or(u32::MAX))
}

pub(crate) fn load_open_tasks(conn: &Connection) -> Result<Vec<TaskRow>, StoreError> {
    let sql =
        format!("SELECT {TASK_COLUMNS} FROM tasks WHERE outcome = 'open' ORDER BY started_at, id");
    query_tasks(conn, &sql, &[])
}

pub(crate) fn save_prompt_version(
    conn: &Connection,
    hash: &str,
    text: &str,
    at: Millis,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO prompt_versions (hash, text, first_seen) VALUES (?1, ?2, ?3)",
        params![hash, prompt_text(text), to_i64(at.0)],
    )
    .map(drop)
    .map_err(|e| db_err("cannot save a prompt version", &e))
}

pub(crate) fn add_counters(
    conn: &mut Connection,
    day: i64,
    counts: &[(Feature, u32)],
) -> Result<(), StoreError> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| db_err("cannot start a counter write", &e))?;
    for (feature, n) in counts {
        tx.execute(
            "INSERT INTO usage_counters (day, feature, n) VALUES (?1, ?2, ?3) \
             ON CONFLICT(day, feature) DO UPDATE SET n = n + excluded.n",
            params![day, feature.id(), i64::from(*n)],
        )
        .map_err(|e| db_err("cannot save a counter", &e))?;
    }
    tx.commit().map_err(|e| db_err("cannot save counters", &e))
}

fn read_summary(r: &Row<'_>) -> rusqlite::Result<Option<DailySummary>> {
    let agent: String = r.get("agent")?;
    let Ok(agent) = AgentName::parse(&agent) else {
        return Ok(None);
    };
    let mut buckets = [0u32; 8];
    for (i, slot) in buckets.iter_mut().enumerate() {
        *slot = count(r.get(format!("b{i}").as_str())?);
    }
    Ok(Some(DailySummary {
        day: r.get("day")?,
        agent,
        role: r.get("role")?,
        prompt_version: r.get("prompt_version")?,
        n: count(r.get("n")?),
        finished: count(r.get("finished")?),
        errored: count(r.get("errored")?),
        stopped: count(r.get("stopped")?),
        lost: count(r.get("lost")?),
        followed_up: count(r.get("followed_up")?),
        waits: count(r.get("waits")?),
        dur_sum_ms: u64::try_from(r.get::<_, i64>("dur_sum")?).unwrap_or(0),
        buckets,
    }))
}

fn load_summaries(conn: &Connection, first_day: i64) -> Result<Vec<DailySummary>, StoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT * FROM task_daily WHERE day >= ?1 ORDER BY day, agent, role, prompt_version",
        )
        .map_err(|e| db_err("cannot read summaries", &e))?;
    let rows = stmt
        .query_map([first_day], read_summary)
        .map_err(|e| db_err("cannot read summaries", &e))?;
    let mut out = Vec::new();
    for row in rows {
        if let Some(s) = row.map_err(|e| db_err("cannot read a summary", &e))? {
            out.push(s);
        }
    }
    Ok(out)
}

fn load_counters(conn: &Connection) -> Result<Vec<(Feature, u32)>, StoreError> {
    let newest: Option<i64> = conn
        .query_row("SELECT MAX(day) FROM usage_counters", [], |r| r.get(0))
        .map_err(|e| db_err("cannot read counters", &e))?;
    let Some(newest) = newest else {
        return Ok(Vec::new());
    };
    let mut stmt = conn
        .prepare("SELECT feature, SUM(n) FROM usage_counters WHERE day > ?1 GROUP BY feature")
        .map_err(|e| db_err("cannot read counters", &e))?;
    let rows = stmt
        .query_map([newest - COUNTER_WINDOW_DAYS], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|e| db_err("cannot read counters", &e))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, n) = row.map_err(|e| db_err("cannot read a counter", &e))?;
        if let Some(feature) = feature_from(&id) {
            out.push((feature, count(n)));
        }
    }
    Ok(out)
}

fn outcome_word(o: &CardOutcome) -> &'static str {
    match o {
        CardOutcome::Approved => "approved",
        CardOutcome::EditedApproved => "edited",
        CardOutcome::Rejected => "rejected",
        CardOutcome::NotApplied(_) => "not_applied",
    }
}

/// The proposals answered since the last erase (the cards stay; they are just not history).
fn load_proposals(conn: &Connection) -> Result<Vec<ProposalRecord>, StoreError> {
    let erased: i64 = conn
        .query_row("SELECT COALESCE(MAX(at), 0) FROM usage_erased", [], |r| {
            r.get(0)
        })
        .map_err(|e| db_err("cannot read the erase time", &e))?;
    Ok(load_answered_review_cards(conn)?
        .into_iter()
        .filter_map(|card| {
            let (outcome, at) = card.answer.as_ref()?;
            if to_i64(at.0) <= erased {
                return None;
            }
            Some(ProposalRecord {
                card: card.id,
                kind: card.change.proposal_kind().to_owned(),
                outcome: outcome_word(outcome).to_owned(),
                role: card.change.proposal_role(),
                answered_at: *at,
            })
        })
        .collect())
}

pub(crate) fn load_usage(
    conn: &Connection,
    since: Option<Millis>,
) -> Result<UsageRows, StoreError> {
    let from = since.map_or(0, |m| to_i64(m.0));
    let raw_sql =
        format!("SELECT {TASK_COLUMNS} FROM tasks WHERE started_at >= ?1 ORDER BY started_at, id");
    Ok(UsageRows {
        raw: query_tasks(conn, &raw_sql, &[&from])?,
        summaries: load_summaries(conn, since.map_or(i64::MIN, day_of))?,
        counters: load_counters(conn)?,
        proposals: load_proposals(conn)?,
    })
}

/// Closed rows that are older than `cutoff_ms`, then, over the cap, the oldest closed rows.
fn rows_to_fold(
    tx: &Connection,
    cutoff_ms: i64,
    max_rows: usize,
) -> Result<Vec<TaskRow>, StoreError> {
    let old_sql = format!(
        "SELECT {TASK_COLUMNS} FROM tasks WHERE outcome != 'open' AND started_at < ?1 \
         ORDER BY started_at, id"
    );
    let mut folded = query_tasks(tx, &old_sql, &[&cutoff_ms])?;
    let total: i64 = tx
        .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))
        .map_err(|e| db_err("cannot count tasks", &e))?;
    let remaining = usize::try_from(total)
        .unwrap_or(usize::MAX)
        .saturating_sub(folded.len());
    if remaining > max_rows {
        let excess = i64::try_from(remaining - max_rows).unwrap_or(i64::MAX);
        let cap_sql = format!(
            "SELECT {TASK_COLUMNS} FROM tasks WHERE outcome != 'open' AND started_at >= ?1 \
             ORDER BY started_at, id LIMIT ?2"
        );
        folded.extend(query_tasks(tx, &cap_sql, &[&cutoff_ms, &excess])?);
    }
    Ok(folded)
}

fn add_summary(tx: &Connection, s: &DailySummary) -> Result<(), StoreError> {
    let b = s.buckets.map(i64::from);
    tx.execute(
        "INSERT INTO task_daily (day, agent, role, prompt_version, n, finished, errored, stopped, lost, \
         followed_up, waits, dur_sum, b0, b1, b2, b3, b4, b5, b6, b7) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20) \
         ON CONFLICT(day, agent, role, prompt_version) DO UPDATE SET \
         n = n + excluded.n, finished = finished + excluded.finished, errored = errored + excluded.errored, \
         stopped = stopped + excluded.stopped, lost = lost + excluded.lost, \
         followed_up = followed_up + excluded.followed_up, waits = waits + excluded.waits, \
         dur_sum = dur_sum + excluded.dur_sum, b0 = b0 + excluded.b0, b1 = b1 + excluded.b1, \
         b2 = b2 + excluded.b2, b3 = b3 + excluded.b3, b4 = b4 + excluded.b4, b5 = b5 + excluded.b5, \
         b6 = b6 + excluded.b6, b7 = b7 + excluded.b7",
        params![
            s.day,
            s.agent.as_str(),
            s.role,
            s.prompt_version,
            i64::from(s.n),
            i64::from(s.finished),
            i64::from(s.errored),
            i64::from(s.stopped),
            i64::from(s.lost),
            i64::from(s.followed_up),
            i64::from(s.waits),
            to_i64(s.dur_sum_ms),
            b[0],
            b[1],
            b[2],
            b[3],
            b[4],
            b[5],
            b[6],
            b[7],
        ],
    )
    .map(drop)
    .map_err(|e| db_err("cannot save a summary", &e))
}

pub(crate) fn rotate_usage(
    conn: &mut Connection,
    now: Millis,
    limits: &RetentionLimits,
) -> Result<(), StoreError> {
    let today = day_of(now);
    let raw_days = i64::from(limits.raw_days.max(1));
    let summary_days = i64::from(limits.summary_days.max(1));
    let day_ms = i64::try_from(MS_PER_DAY).unwrap_or(i64::MAX);
    let cutoff_ms = (today - raw_days + 1).saturating_mul(day_ms).max(0);
    let expired_day = today - summary_days;

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| db_err("cannot start a rotation", &e))?;
    let folded = rows_to_fold(&tx, cutoff_ms, limits.raw_max_rows)?;
    for summary in fold_rows(&folded) {
        add_summary(&tx, &summary)?;
    }
    {
        let mut delete = tx
            .prepare("DELETE FROM tasks WHERE id = ?1")
            .map_err(|e| db_err("cannot delete folded tasks", &e))?;
        for row in &folded {
            delete
                .execute([to_i64(row.id)])
                .map_err(|e| db_err("cannot delete a folded task", &e))?;
        }
    }
    tx.execute("DELETE FROM task_daily WHERE day <= ?1", [expired_day])
        .map_err(|e| db_err("cannot delete old summaries", &e))?;
    tx.execute("DELETE FROM usage_counters WHERE day <= ?1", [expired_day])
        .map_err(|e| db_err("cannot delete old counters", &e))?;
    tx.execute(
        "DELETE FROM prompt_versions WHERE hash NOT IN \
         (SELECT prompt_version FROM tasks UNION SELECT prompt_version FROM task_daily)",
        [],
    )
    .map_err(|e| db_err("cannot delete old prompt versions", &e))?;
    tx.commit()
        .map_err(|e| db_err("cannot finish a rotation", &e))
}

pub(crate) fn erase_usage(conn: &mut Connection) -> Result<(), StoreError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    erase_usage_at(conn, now)
}

/// The erase, recording `now_ms` as its time: a proposal answered at or before it is erased.
pub(crate) fn erase_usage_at(conn: &mut Connection, now_ms: i64) -> Result<(), StoreError> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| db_err("cannot start an erase", &e))?;
    for table in [
        "tasks",
        "task_daily",
        "usage_counters",
        "prompt_versions",
        "reviews",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|e| db_err("cannot erase usage", &e))?;
    }
    empty_review_cards(&tx)?;
    tx.execute("DELETE FROM usage_erased", [])
        .and_then(|_| tx.execute("INSERT INTO usage_erased(at) VALUES (?1)", [now_ms]))
        .map_err(|e| db_err("cannot erase usage", &e))?;
    tx.commit().map_err(|e| db_err("cannot erase usage", &e))
}

/// A review card, pending or answered, stays but holds no figures any more.
fn empty_review_cards(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    let mut stmt = tx
        .prepare("SELECT id, change FROM cards WHERE source = 'review'")
        .map_err(|e| db_err("cannot erase usage", &e))?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| db_err("cannot erase usage", &e))?
        .collect::<Result<_, _>>()
        .map_err(|e| db_err("cannot erase usage", &e))?;
    let empty = serde_json::to_string(&CardChange::Review {
        tasks: 0,
        rows: Vec::new(),
    })
    .map_err(|e| db_err("cannot erase usage", &e))?;
    for (id, _) in rows {
        tx.execute(
            "UPDATE cards SET change = ?1 WHERE id = ?2",
            params![empty, id],
        )
        .map_err(|e| db_err("cannot erase usage", &e))?;
    }
    Ok(())
}

/// Bytes the usage tables and their indexes take, from SQLite's page statistics.
pub(crate) fn usage_size_bytes(conn: &Connection) -> Result<u64, StoreError> {
    let sql = format!("SELECT COALESCE(SUM(pgsize), 0) FROM dbstat WHERE {USAGE_OBJECTS}");
    let bytes: Option<i64> = conn
        .query_row(&sql, [], |r| r.get(0))
        .optional()
        .map_err(|e| db_err("cannot measure usage", &e))?;
    Ok(u64::try_from(bytes.unwrap_or(0)).unwrap_or(0))
}
