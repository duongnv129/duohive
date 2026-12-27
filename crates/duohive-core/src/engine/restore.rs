//! Picking up after a restart (TD §5.7): agents that were working, waiting or starting when
//! DuoHive closed are resumed in their own CLI sessions, a few at a time, Duo first.
//!
//! The queue reuses the session catalog and the `ResumeSession` path (RR-D1). Its listings are
//! answered here and never reach the picker.

use std::collections::{HashSet, VecDeque};

use super::Engine;
use crate::event::Event;
use crate::names::AgentName;
use crate::restore::RESTORE_BATCH;
use crate::session_catalog::{CatalogError, SessionInfo};
use crate::status::AgentState;

/// The agents still to resume, and how far along the restore is.
#[derive(Debug, Default)]
pub(super) struct Restore {
    /// Agents not yet asked about, in the order they go.
    queue: VecDeque<AgentName>,
    /// Agents whose listing is out, so at most [`RESTORE_BATCH`].
    pub(super) in_flight: HashSet<AgentName>,
    /// How many agents were queued.
    total: u32,
    /// How many have been resumed or given up on.
    done: u32,
}

impl Restore {
    /// Whether `agent` is queued or its listing is out.
    pub(super) fn holds(&self, agent: &AgentName) -> bool {
        self.queue.contains(agent) || self.in_flight.contains(agent)
    }
}

impl Engine {
    /// Queues every marked, stopped agent (Duo first, then tree order) and starts asking.
    pub(super) fn start_restore(&mut self, out: &mut Vec<Event>) {
        let queue: VecDeque<AgentName> = self
            .agent_names()
            .into_iter()
            .filter(|a| self.is_marked(a))
            .collect();
        if queue.is_empty() {
            return;
        }
        let total = u32::try_from(queue.len()).unwrap_or(u32::MAX);
        self.restore = Restore {
            queue,
            in_flight: HashSet::new(),
            total,
            done: 0,
        };
        out.push(Event::RestoreProgress { total, done: 0 });
        self.pump_restore(out);
    }

    /// Whether `agent` waits to be resumed: stopped, with its interruption mark.
    fn is_marked(&self, agent: &AgentName) -> bool {
        self.agents.get(agent).is_some_and(|rt| {
            rt.interrupted_from.is_some() && rt.status.state == AgentState::Stopped
        })
    }

    /// Asks about queued agents until [`RESTORE_BATCH`] listings are out. Waits for the CLI
    /// inventory, which says whether each CLI is installed.
    pub(super) fn pump_restore(&mut self, out: &mut Vec<Event>) {
        if self.cli.is_none() {
            return;
        }
        while self.restore.in_flight.len() < RESTORE_BATCH {
            let Some(agent) = self.restore.queue.pop_front() else {
                break;
            };
            // The user may have started, renamed or deleted it while it waited.
            if !self.knows(&agent) || !self.is_marked(&agent) {
                self.settle_one(&agent, out);
                continue;
            }
            self.restore.in_flight.insert(agent.clone());
            let events = self.request_listing(agent.clone());
            let mut failure = None;
            for event in events {
                match event {
                    Event::CommandRejected { reason }
                    | Event::SessionsUnreadable { reason, .. } => {
                        failure.get_or_insert(reason);
                    }
                    other => out.push(other),
                }
            }
            if let Some(reason) = failure {
                self.give_up(&agent, &reason, out);
                self.settle_one(&agent, out);
            }
        }
    }

    /// The catalog's answer for an agent the restore asked about.
    pub(super) fn restore_listed(
        &mut self,
        agent: &AgentName,
        result: Result<Vec<SessionInfo>, CatalogError>,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        if !self.knows(agent) || !self.is_marked(agent) {
            // Started, renamed or deleted meanwhile: whatever it is now, the answer is not for it.
            self.pending_lists.remove(agent);
        } else {
            self.resume_from_listing(agent, result, &mut out);
        }
        self.settle_one(agent, &mut out);
        self.pump_restore(&mut out);
        out
    }

    /// Resumes the agent's saved session when the listing has it and nobody else holds it.
    fn resume_from_listing(
        &mut self,
        agent: &AgentName,
        result: Result<Vec<SessionInfo>, CatalogError>,
        out: &mut Vec<Event>,
    ) {
        let sessions = match self.store_listing(agent, result) {
            Ok(sessions) => sessions,
            Err(reason) => return self.give_up(agent, &reason, out),
        };
        let saved = self
            .agents
            .get(agent)
            .and_then(|rt| rt.cli_session_id.clone());
        let Some(session) = sessions.iter().find(|s| Some(&s.id) == saved.as_ref()) else {
            return self.give_up(agent, "session not found", out);
        };
        if let Some(holder) = &session.in_use_by {
            let reason = format!("{holder} is using this session");
            return self.give_up(agent, &reason, out);
        }
        let from = self.agents.get(agent).and_then(|rt| rt.interrupted_from);
        let mut failure = None;
        for event in self.resume_session(agent.clone(), session.id.clone()) {
            match event {
                // A refusal means the resume failed only when no launch followed: a store error
                // raised by a launch that went ahead is for the user, not for the agent's note.
                Event::CommandRejected { reason }
                    if self.state_of(agent) == AgentState::Stopped =>
                {
                    failure.get_or_insert(reason);
                }
                other => out.push(other),
            }
        }
        if let Some(reason) = failure {
            self.give_up(agent, &reason, out);
        } else if let Some(from) = from
            && self.state_of(agent) == AgentState::Starting
        {
            // Said after the launch, which clears the note of an earlier restart.
            self.rt_mut(agent).restore_note =
                Some(format!("resumed after restart \u{b7} was {}", from.word()));
            self.refresh_notice(agent, out);
        }
    }

    /// Counts `agent` as settled and reports the progress.
    fn settle_one(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        self.restore.in_flight.remove(agent);
        self.restore.done += 1;
        out.push(Event::RestoreProgress {
            total: self.restore.total,
            done: self.restore.done,
        });
    }

    /// The agent stays stopped: its mark and row go, and its row says why (never retried).
    fn give_up(&mut self, agent: &AgentName, reason: &str, out: &mut Vec<Event>) {
        let rt = self.rt_mut(agent);
        rt.interrupted_from = None;
        rt.restore_note = Some(format!("couldn't resume \u{b7} {reason}"));
        self.goal_lost(agent, out);
        // It no longer holds the worktree its session ran in.
        self.update_run(agent, out, |rt| rt.worktree = None);
        self.delete_row(agent, out);
        self.refresh_notice(agent, out);
    }

    /// Shows the version notice, the restore note and the goal's note together under the row (RR-D3).
    pub(super) fn refresh_notice(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        let rt = self.rt_mut(agent);
        let parts: Vec<&str> = [
            rt.version_notice.as_deref(),
            rt.restore_note.as_deref(),
            rt.goal.note(rt.status.state),
        ]
        .into_iter()
        .flatten()
        .collect();
        let shown = (!parts.is_empty()).then(|| parts.join(" \u{b7} "));
        if rt.notice != shown {
            rt.notice.clone_from(&shown);
            out.push(Event::AgentNoticeChanged {
                agent: agent.clone(),
                notice: shown,
            });
        }
    }
}

#[cfg(test)]
mod tests;
