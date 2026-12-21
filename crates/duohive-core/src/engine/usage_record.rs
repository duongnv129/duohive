//! Recording tasks from status changes (TD §5.8): one row opens when an agent other than Duo
//! starts working, stays open through `waiting`, and closes when the agent leaves for
//! finished, idle, errored or stopped.
//!
//! A failed write is reported once and never stops a task. With `record_usage` off nothing is
//! written.

use super::Engine;
use crate::event::Event;
use crate::inherit::resolve;
use crate::names::AgentName;
use crate::ports::StoreError;
use crate::status::AgentState;
use crate::time::Millis;
use crate::tool::{CallId, ErrorCode, ToolError, ToolOk};
use crate::usage::{
    COUNTER_FLUSH, FOLLOW_UP_WINDOW, Feature, Outcome, RAW_MAX_ROWS, TaskRow, day_of, prompt_hash,
    prompt_text, role_label, task_outcome,
};

/// The version recorded when a task opens on an agent whose launch DuoHive did not make.
const UNKNOWN_VERSION: &str = "unknown";

fn is_busy(state: AgentState) -> bool {
    matches!(state, AgentState::Working | AgentState::Waiting)
}

impl Engine {
    /// Whether tasks are recorded: `record_usage` is on.
    fn recording(&self) -> bool {
        self.settings.record_usage
    }

    /// Whether `agent`'s tasks are recorded: recording is on and it is not Duo, whose own working
    /// periods are never counted (a review must not trigger the next one).
    fn records(&self, agent: &AgentName) -> bool {
        self.recording() && !self.org.is_duo(agent)
    }

    /// Runs a usage write; a failure is said once in the footer and logged, never fatal.
    pub(super) fn usage_write<T>(
        &mut self,
        out: &mut Vec<Event>,
        write: impl FnOnce(&mut dyn crate::ports::Store) -> Result<T, StoreError>,
    ) -> Option<T> {
        match write(self.ports.store.as_mut()) {
            Ok(value) => {
                self.usage_failing = false;
                Some(value)
            }
            Err(e) => {
                tracing::warn!(error = %e, "could not record usage");
                if !self.usage_failing {
                    self.usage_failing = true;
                    out.push(Event::CommandRejected {
                        reason: format!("couldn't record usage: {e}"),
                    });
                }
                None
            }
        }
    }

    /// A launch of `agent` with the stacked prompt `stack`: the version its tasks will carry.
    pub(super) fn usage_launch(&mut self, agent: &AgentName, stack: &str, out: &mut Vec<Event>) {
        if !self.records(agent) {
            self.rt_mut(agent).prompt_version = None;
            return;
        }
        let hash = prompt_hash(stack);
        let now = self.ports.clock.now();
        let (version, text) = (hash.clone(), prompt_text(stack).to_owned());
        self.usage_write(out, |store| store.save_prompt_version(&version, &text, now));
        self.rt_mut(agent).prompt_version = Some(hash);
    }

    /// The version a new task of `agent` carries: its launch's, else the stack as it is now.
    fn version_for(&mut self, agent: &AgentName, out: &mut Vec<Event>) -> String {
        if let Some(version) = self.rt_mut(agent).prompt_version.clone() {
            return version;
        }
        let Ok(resolved) = resolve(&self.org, agent) else {
            return UNKNOWN_VERSION.to_owned();
        };
        self.usage_launch(agent, &resolved.prompt, out);
        self.rt_mut(agent)
            .prompt_version
            .clone()
            .unwrap_or_else(|| UNKNOWN_VERSION.to_owned())
    }

    /// `agent` moved from `before` to `to`: open, count a wait on, or close its task.
    pub(super) fn usage_changed(
        &mut self,
        agent: &AgentName,
        before: AgentState,
        to: AgentState,
        out: &mut Vec<Event>,
    ) {
        if !self.records(agent) {
            return;
        }
        if is_busy(before) && !is_busy(to) {
            self.close_task(agent, before, to, out);
        } else if to == AgentState::Working && self.rt_mut(agent).open_task.is_none() {
            self.open_task(agent, out);
        } else if to == AgentState::Waiting && before == AgentState::Working {
            self.count_wait(agent, out);
        }
    }

    fn open_task(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        let Some(role) = self
            .org
            .find_agent(agent)
            .map(|loc| role_label(loc.team.map(|t| t.name.as_str()), loc.role.name.as_str()))
        else {
            return;
        };
        let version = self.version_for(agent, out);
        let mut row = TaskRow {
            id: 0,
            agent: agent.clone(),
            role,
            prompt_version: version,
            started_at: self.ports.clock.now(),
            ended_at: None,
            outcome: Outcome::Open,
            waits: 0,
            followed_up: false,
        };
        if let Some(id) = self.usage_write(out, |store| store.save_task(&row)) {
            row.id = id;
            self.raw_rows += 1;
        }
        let rt = self.rt_mut(agent);
        rt.closed_task = None;
        rt.open_task = Some(row);
    }

    fn count_wait(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        let Some(mut row) = self.rt_mut(agent).open_task.take() else {
            return;
        };
        row.waits += 1;
        if let Some(id) = self.usage_write(out, |store| store.save_task(&row)) {
            row.id = id;
        }
        self.rt_mut(agent).open_task = Some(row);
    }

    fn close_task(
        &mut self,
        agent: &AgentName,
        before: AgentState,
        to: AgentState,
        out: &mut Vec<Event>,
    ) {
        let Some(mut row) = self.rt_mut(agent).open_task.take() else {
            return;
        };
        let outcome = if self.task_lost {
            Some(Outcome::Lost)
        } else {
            task_outcome(before, to, true)
        };
        let Some(outcome) = outcome else {
            self.rt_mut(agent).open_task = Some(row);
            return;
        };
        row.outcome = outcome;
        row.ended_at = Some(self.ports.clock.now());
        if let Some(id) = self.usage_write(out, |store| store.save_task(&row)) {
            row.id = id;
        }
        let finished = row.outcome == Outcome::Finished;
        self.rt_mut(agent).closed_task = Some(row);
        if finished {
            self.offer_review(out);
        }
    }

    /// Recording is being turned off: every open row ends `Lost` now, so a later turn on starts
    /// fresh and no row stays open for good.
    pub(super) fn close_open_tasks_lost(&mut self, out: &mut Vec<Event>) {
        let now = self.ports.clock.now();
        let names: Vec<AgentName> = self.agents.keys().cloned().collect();
        for name in names {
            let rt = self.rt_mut(&name);
            rt.closed_task = None;
            let Some(mut row) = rt.open_task.take() else {
                continue;
            };
            row.outcome = Outcome::Lost;
            row.ended_at = Some(now);
            self.usage_write(out, |store| store.save_task(&row));
        }
    }

    /// Runs `change` for tasks whose window went with no stop: they close as `Lost`.
    pub(super) fn while_lost<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        self.task_lost = true;
        let result = run(self);
        self.task_lost = false;
        result
    }

    /// You typed into `agent` or sent it a message: the task that closed last, if within
    /// `FOLLOW_UP_WINDOW`, is marked followed up. Give work and Duo's messages never come here.
    pub(super) fn usage_follow_up(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        if !self.records(agent) {
            return;
        }
        let now = self.ports.clock.now();
        let Some(rt) = self.agents.get_mut(agent) else {
            return;
        };
        let (None, Some(row)) = (&rt.open_task, rt.closed_task.as_mut()) else {
            return;
        };
        let counted = matches!(
            row.outcome,
            Outcome::Finished | Outcome::Errored | Outcome::Stopped
        );
        let recent = row
            .ended_at
            .is_some_and(|ended| now - ended <= FOLLOW_UP_WINDOW);
        if row.followed_up || !counted || !recent {
            return;
        }
        row.followed_up = true;
        let row = row.clone();
        self.usage_write(out, |store| store.save_task(&row));
    }

    /// A screen, pane or action was used: held until the flush tick. Dropped with recording off.
    pub(super) fn count_feature(&mut self, feature: Feature) {
        if !self.recording() {
            return;
        }
        *self.counts.entry(feature).or_insert(0) += 1;
        let due = self.ports.clock.now() + COUNTER_FLUSH;
        self.counts_due.get_or_insert(due);
    }

    /// `EraseUsage`: every recorded row goes, and so does what the engine holds that would write
    /// it back: unflushed counts, open task rows, the review count and a pending review card's
    /// figures. Other cards stay.
    pub(super) fn erase_usage(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        if let Err(e) = self.erase_usage_now(&mut out) {
            out.push(Event::CommandRejected {
                reason: format!("couldn't erase usage: {e}"),
            });
        }
        out
    }

    /// `EraseUsageFor`: the same erase, answered with its result for the CLI that asked.
    pub(super) fn erase_usage_for(&mut self, call_id: CallId) -> Vec<Event> {
        let mut out = Vec::new();
        let result = match self.erase_usage_now(&mut out) {
            Ok(()) => Ok(ToolOk::Erased),
            Err(e) => Err(ToolError::new(
                ErrorCode::Refused,
                format!("couldn't erase usage: {e}"),
            )),
        };
        out.push(Event::ToolResult { call_id, result });
        out
    }

    /// The store first: when it fails nothing the engine holds is dropped, so nothing is lost
    /// and the erase can be asked again.
    fn erase_usage_now(&mut self, out: &mut Vec<Event>) -> Result<(), String> {
        if let Err(e) = self.ports.store.erase_usage() {
            tracing::warn!(error = %e, "could not erase usage");
            return Err(e.to_string());
        }
        self.counts.clear();
        self.counts_due = None;
        for rt in self.agents.values_mut() {
            rt.open_task = None;
            rt.closed_task = None;
        }
        self.finished_since = 0;
        self.review_answers.clear();
        self.raw_rows = 0;
        self.empty_review_cards(out);
        Ok(())
    }

    /// Writes the held counts and, when the raw rows passed their cap, rotates.
    pub fn flush_usage(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        self.write_counts(&mut out);
        if self.raw_rows > RAW_MAX_ROWS {
            self.rotate(&mut out);
        }
        out
    }

    fn write_counts(&mut self, out: &mut Vec<Event>) {
        self.counts_due = None;
        if self.counts.is_empty() {
            return;
        }
        let counts = std::mem::take(&mut self.counts);
        let day = day_of(self.ports.clock.now());
        let list: Vec<(Feature, u32)> = counts.iter().map(|(f, n)| (*f, *n)).collect();
        if self
            .usage_write(out, |store| store.add_counters(day, &list))
            .is_none()
        {
            // Keep them for the next flush, which is armed again; the failure was said once.
            self.counts = counts;
            self.counts_due = Some(self.ports.clock.now() + COUNTER_FLUSH);
        }
    }

    /// Folds and deletes what is past its limit, then reads how many raw rows remain.
    fn rotate(&mut self, out: &mut Vec<Event>) {
        let now = self.ports.clock.now();
        let limits = self.settings.usage_limits();
        if self
            .usage_write(out, |store| store.rotate_usage(now, &limits))
            .is_none()
        {
            // Never stops a task; the next tick tries again (TD §5.8).
            self.rotation_failed = true;
            return;
        }
        self.rotation_failed = false;
        self.rotated_day = Some(day_of(now));
        if let Some(n) = self.usage_write(out, |store| store.count_tasks()) {
            self.raw_rows = n;
        }
    }

    /// The tick: flush counts that are due, and rotate once when the UTC day has changed.
    pub(super) fn usage_tick(&mut self, now: Millis, out: &mut Vec<Event>) {
        if self.counts_due.is_some_and(|due| due <= now) {
            out.extend(self.flush_usage());
        }
        self.expire_review(now);
        if self.rotation_failed || self.rotated_day.is_some_and(|day| day_of(now) > day) {
            self.rotate(out);
        }
    }

    /// Start-up: rotates once, then a row still open belongs to an agent that still works, or it
    /// is `Lost`.
    pub(super) fn usage_start_up(&mut self, out: &mut Vec<Event>) {
        self.rotate(out);
        if !self.recording() {
            return;
        }
        self.review_start_up(out);
        let Some(open) = self.usage_write(out, |store| store.load_open_tasks()) else {
            return;
        };
        let now = self.ports.clock.now();
        for mut row in open {
            let working = self
                .agents
                .get(&row.agent)
                .is_some_and(|rt| is_busy(rt.status.state) && rt.open_task.is_none());
            if working {
                let agent = row.agent.clone();
                self.rt_mut(&agent).open_task = Some(row);
                continue;
            }
            row.outcome = Outcome::Lost;
            row.ended_at = Some(now);
            self.usage_write(out, |store| store.save_task(&row));
        }
    }
}

#[cfg(test)]
mod tests;
