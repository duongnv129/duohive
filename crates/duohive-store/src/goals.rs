//! The `goals` table (TD §5.9): how far each agent's session goal is.

use duohive_core::goal::{GoalRow, GoalState};
use duohive_core::names::AgentName;
use duohive_core::ports::StoreError;
use rusqlite::{Connection, params};

use crate::db::db_err;

/// Every readable goal, by agent; one that can't be read is skipped and logged.
pub(crate) fn load(conn: &Connection) -> Result<Vec<GoalRow>, StoreError> {
    let read_err = |e: rusqlite::Error| db_err("cannot read goals", &e);
    let mut stmt = conn
        .prepare("SELECT agent, hash, state, reason FROM goals ORDER BY agent")
        .map_err(read_err)?;
    let rows = stmt
        .query_map([], |r| {
            let (agent, state): (String, String) = (r.get(0)?, r.get(2)?);
            Ok((agent, r.get(1)?, state, r.get(3)?))
        })
        .map_err(read_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(read_err)?;
    Ok(rows
        .into_iter()
        .filter_map(|(agent, hash, state, reason)| {
            let (Ok(name), Some(state)) = (AgentName::parse(&agent), GoalState::parse(&state))
            else {
                tracing::warn!(%agent, "unreadable goal row skipped");
                return None;
            };
            Some(GoalRow {
                agent: name,
                hash,
                state,
                reason,
            })
        })
        .collect())
}

/// Inserts or replaces an agent's goal.
pub(crate) fn save(conn: &Connection, row: &GoalRow) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR REPLACE INTO goals (agent, hash, state, reason) VALUES (?1, ?2, ?3, ?4)",
        params![row.agent.as_str(), row.hash, row.state.word(), row.reason],
    )
    .map(drop)
    .map_err(|e| db_err("cannot save goal", &e))
}

/// Removes an agent's goal; one that is not there is fine.
pub(crate) fn delete(conn: &Connection, agent: &AgentName) -> Result<(), StoreError> {
    conn.execute("DELETE FROM goals WHERE agent = ?1", [agent.as_str()])
        .map(drop)
        .map_err(|e| db_err("cannot delete goal", &e))
}
