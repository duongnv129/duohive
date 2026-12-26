//! Session goals (TD §5.9): an agent's own prompt typed into its CLI as `/goal`, when the
//! agent can take it, and the CLI's word on how it goes. DuoHive never judges a goal.

use std::time::Duration;

use super::Engine;
use super::timers::DELIVERY_WAIT;
use crate::adapter::GoalSignal;
use crate::event::Event;
use crate::goal::{CLEAR_COMMAND, GoalRow, GoalState, set_command};
use crate::inherit::resolve;
use crate::names::AgentName;
use crate::org::Org;
use crate::ports::StoreError;
use crate::status::AgentState;
use crate::time::Millis;
use crate::usage::prompt_hash;

/// How long a goal passed at launch waits, once the CLI is up, for its sign: the CLI may
/// still be loading before it takes its first prompt.
const LAUNCH_GOAL_WAIT: Duration = Duration::from_secs(15);

/// A goal given to the CLI, waiting for its sign.
#[derive(Clone, Debug, PartialEq, Eq)]
struct GoalPaste {
    /// The hash of the text given.
    hash: String,
    due: Millis,
}

/// One agent's goal, and what is under way with it.
#[derive(Clone, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each set and read on its own"
)]
pub(super) struct GoalRt {
    /// The saved state; `None` when the agent has no goal.
    pub(super) row: Option<GoalRow>,
    paste: Option<GoalPaste>,
    /// The hash of the goal the current launch carries as its first prompt, until the CLI is up.
    launched: Option<String>,
    /// Saved in DuoHive: it may interrupt a turn (SG-D4).
    urgent: bool,
    /// The last try failed: not tried again until the next save or start.
    failed: bool,
    /// The session has a goal, maybe an older one than the row's.
    live: bool,
    /// The session's goal is to be cleared.
    clear: bool,
    /// Why it couldn't be set, or how it ended.
    note: Option<String>,
}

impl GoalRt {
    /// Whether a goal was typed in and not yet taken.
    pub(super) fn is_typed(&self) -> bool {
        self.paste.is_some()
    }

    /// When the wait for a typed goal's sign ends.
    pub(super) fn due(&self) -> Option<Millis> {
        self.paste.as_ref().map(|p| p.due)
    }

    fn is(&self, state: GoalState) -> bool {
        self.row.as_ref().is_some_and(|r| r.state == state)
    }

    /// The row's note about the goal (UI §4.4.1), for an agent in `state`.
    pub(super) fn note(&self, state: AgentState) -> Option<&str> {
        let held = self.urgent && self.is(GoalState::Pending) && state == AgentState::Waiting;
        if held {
            return Some("goal waits for your answer");
        }
        self.note.as_deref()
    }
}

impl Engine {
    /// Compares each agent's goal with its saved row. `urgent`: a save in DuoHive, which
    /// may interrupt a turn (SG-D4).
    pub(super) fn sync_goals(&mut self, urgent: bool, out: &mut Vec<Event>) {
        // With the rows unread, every goal would look new and be set again.
        if !self.load_goals(out) {
            return;
        }
        for agent in self.agent_names() {
            self.sync_goal(&agent, urgent, out);
        }
    }

    /// Takes up the saved rows of known agents that have none here. False when they can't be read.
    pub(super) fn load_goals(&mut self, out: &mut Vec<Event>) -> bool {
        let rows = match self.ports.store.load_goals() {
            Ok(rows) => rows,
            Err(e) => {
                out.push(Event::CommandRejected {
                    reason: format!("couldn't load state: {e}"),
                });
                return false;
            }
        };
        for row in rows {
            if !self.knows(&row.agent) {
                continue;
            }
            let goal = &mut self.rt_mut(&row.agent).goal;
            if goal.row.is_none() {
                goal.live = row.state == GoalState::Active;
                goal.row = Some(row);
            }
        }
        true
    }

    fn sync_goal(&mut self, agent: &AgentName, urgent: bool, out: &mut Vec<Event>) {
        let wanted = self.goal_text(agent).map(|text| prompt_hash(&text));
        let running = self.state_of(agent).is_running();
        let goal = &mut self.rt_mut(agent).goal;
        if goal.row.as_ref().map(|r| &r.hash) == wanted.as_ref() {
            return;
        }
        goal.note = None;
        goal.failed = false;
        goal.urgent = urgent && wanted.is_some();
        goal.clear = wanted.is_none() && running && (goal.live || goal.paste.is_some());
        goal.row = wanted.map(|hash| GoalRow {
            agent: agent.clone(),
            hash,
            state: GoalState::Pending,
            reason: None,
        });
        self.save_goal_row(agent, out);
        self.deliver_goal(agent, out);
        self.refresh_notice(agent, out);
    }

    /// The agent was saved: a goal that couldn't be set is tried again.
    pub(super) fn retry_goal(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        let goal = &mut self.rt_mut(agent).goal;
        if !goal.failed {
            return;
        }
        goal.failed = false;
        goal.note = None;
        self.deliver_goal(agent, out);
        self.refresh_notice(agent, out);
    }

    /// Types a pending goal, or a clear, if the agent can take it now. True while a goal
    /// waits for its sign, so nothing else goes in.
    pub(super) fn deliver_goal(&mut self, agent: &AgentName, out: &mut Vec<Event>) -> bool {
        let held =
            self.replaying || self.typing.as_ref() == Some(agent) || self.creating_worktree(agent);
        let Some(rt) = self.agents.get(agent) else {
            return false;
        };
        if rt.goal.paste.is_some() {
            return true;
        }
        let state = rt.status.state;
        let at_rest = state.is_at_rest();
        // Never into a waiting agent: a key could answer its prompt.
        let can_take = at_rest || state == AgentState::Working;
        if held || rt.delivery.is_some() || rt.stopping || !can_take {
            return false;
        }
        let pending =
            rt.goal.is(GoalState::Pending) && !rt.goal.failed && (at_rest || rt.goal.urgent);
        if rt.goal.clear {
            let goal = &mut self.rt_mut(agent).goal;
            goal.clear = false;
            goal.live = false;
            if let Err(reason) = self.type_goal(agent, CLEAR_COMMAND.to_owned(), false) {
                tracing::warn!(%agent, reason, "couldn't clear the goal");
            }
        }
        if !pending {
            return false;
        }
        let Some(text) = self.goal_text(agent) else {
            return false;
        };
        if let Err(reason) = self.type_goal(agent, set_command(&text), !at_rest) {
            self.goal_not_set(agent, &reason, out);
            return false;
        }
        self.expect_goal(agent, prompt_hash(&text), DELIVERY_WAIT, out);
        true
    }

    /// Pastes `text` and submits it, after interrupting the turn when `interrupt`.
    fn type_goal(
        &mut self,
        agent: &AgentName,
        text: String,
        interrupt: bool,
    ) -> Result<(), String> {
        let (before, keys, dialog, submit) = self.with_running_adapter(agent, |a| {
            (
                a.before_paste_keys(),
                a.interrupt(),
                a.dialog_check(),
                a.submit_keys(),
            )
        })?;
        if interrupt {
            self.ports
                .runtime
                .interrupt_and_paste(agent, keys, dialog, text, submit);
        } else {
            // The keys before a paste are for an agent at rest: in a turn they start an interrupt.
            let at_rest = self.state_of(agent).is_at_rest();
            let before = if at_rest { before } else { Vec::new() };
            self.ports
                .runtime
                .paste(agent, before, dialog, text, submit);
        }
        self.rt_mut(agent).last_signal_at = self.ports.clock.now();
        Ok(())
    }

    /// Waits `wait` for the sign that the CLI took the goal `hash`.
    fn expect_goal(
        &mut self,
        agent: &AgentName,
        hash: String,
        wait: Duration,
        out: &mut Vec<Event>,
    ) {
        let due = self.ports.clock.now() + wait;
        self.update_run(agent, out, |rt| {
            rt.goal.paste = Some(GoalPaste { hash, due });
        });
    }

    /// The typed goal was not taken, for `reason`. A newer text goes in now; the same one
    /// waits for the next save or start.
    pub(super) fn goal_not_set(&mut self, agent: &AgentName, reason: &str, out: &mut Vec<Event>) {
        let mut tried = None;
        self.update_run(agent, out, |rt| tried = rt.goal.paste.take());
        let goal = &mut self.rt_mut(agent).goal;
        let current = goal.row.as_ref().map(|r| r.hash.clone());
        if current.is_some() && tried.is_none_or(|p| Some(p.hash) == current) {
            goal.failed = true;
            goal.note = Some(format!("couldn't set the goal \u{b7} {reason}"));
            // It may have been taken all the same, or its turn may be over.
            self.ports.runtime.capture(agent);
            self.refresh_notice(agent, out);
        }
        self.deliver_next(agent, out);
        // Nothing changed state, so waits held by the paste end here (P3-D23).
        self.recheck_waits(agent, out);
    }

    /// Whether a turn end is not the end of the agent's work.
    pub(super) fn holds_turn_end(&self, agent: &AgentName) -> bool {
        self.agents
            .get(agent)
            .is_some_and(|rt| rt.goal.paste.is_some())
    }

    /// A turn ended and the agent goes on: only its reply is kept.
    pub(super) fn hold_turn_end(
        &mut self,
        agent: &AgentName,
        reply: Option<String>,
        out: &mut Vec<Event>,
    ) {
        if let Some(event) = self.take_reply(agent, reply) {
            self.save_row(agent, out);
            out.push(event);
        }
    }

    /// What a hook, or a screen (`from_screen`), said about the goal.
    pub(super) fn on_goal_signal(
        &mut self,
        agent: &AgentName,
        signal: &GoalSignal,
        from_screen: bool,
        out: &mut Vec<Event>,
    ) {
        match signal {
            GoalSignal::Active => self.goal_active(agent, from_screen, out),
            // About the goal being replaced, or one you set yourself.
            _ if self.rt_mut(agent).goal.paste.is_some() => {}
            GoalSignal::Paused => {}
            GoalSignal::Met | GoalSignal::Ended { .. } | GoalSignal::Cleared => {
                self.rt_mut(agent).goal.live = false;
            }
        }
    }

    fn goal_active(&mut self, agent: &AgentName, from_screen: bool, out: &mut Vec<Event>) {
        let goal = &self.rt_mut(agent).goal;
        // A screen can't say which goal it shows: an older one may still be there.
        let unclear = goal.paste.is_some() || (goal.live && goal.is(GoalState::Pending));
        if from_screen && unclear {
            return;
        }
        let mut taken = None;
        self.update_run(agent, out, |rt| taken = rt.goal.paste.take());
        let goal = &mut self.rt_mut(agent).goal;
        goal.live = true;
        goal.launched = None;
        let current = goal.row.as_ref().map(|r| r.hash.clone());
        if taken.is_some_and(|p| Some(p.hash) != current) {
            // The text changed while the old one went in.
            self.deliver_goal(agent, out);
            return;
        }
        goal.urgent = false;
        goal.failed = false;
        goal.note = None;
        self.set_goal_state(agent, GoalState::Active, None, out);
        self.refresh_notice(agent, out);
    }

    fn set_goal_state(
        &mut self,
        agent: &AgentName,
        state: GoalState,
        reason: Option<String>,
        out: &mut Vec<Event>,
    ) {
        let Some(row) = self.rt_mut(agent).goal.row.as_mut() else {
            return;
        };
        if row.state != state || row.reason != reason {
            row.state = state;
            row.reason = reason;
            self.save_goal_row(agent, out);
        }
    }

    /// The first prompt of a launch with no task and no session to resume: a pending goal.
    pub(super) fn launch_goal(&mut self, agent: &AgentName) -> Option<String> {
        let pending = self.rt_mut(agent).goal.is(GoalState::Pending);
        pending.then(|| self.goal_text(agent)).flatten()
    }

    /// A new session is starting, with `goal` as its first prompt if any.
    pub(super) fn goal_launched(&mut self, agent: &AgentName, goal: Option<&str>) {
        let rt = &mut self.rt_mut(agent).goal;
        *rt = GoalRt {
            row: rt.row.take(),
            launched: goal.map(prompt_hash),
            ..GoalRt::default()
        };
        // A resumed session brings its own goal back.
        rt.live = rt.is(GoalState::Active);
    }

    /// The CLI is up: the goal it was launched with has to show soon.
    pub(super) fn goal_cli_ready(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        if let Some(hash) = self.rt_mut(agent).goal.launched.take() {
            self.expect_goal(agent, hash, LAUNCH_GOAL_WAIT, out);
        }
    }

    /// The session is over: nothing typed into it matters any more.
    pub(super) fn goal_session_over(&mut self, agent: &AgentName) {
        let goal = &mut self.rt_mut(agent).goal;
        goal.paste = None;
        goal.launched = None;
        goal.urgent = false;
        goal.live = false;
        goal.clear = false;
    }

    /// Moves a renamed agent's row to its new name.
    pub(super) fn move_goal(&mut self, from: &AgentName, to: &AgentName, out: &mut Vec<Event>) {
        let Some(row) = self.rt_mut(to).goal.row.as_mut() else {
            return;
        };
        row.agent = to.clone();
        self.save_goal_row(to, out);
        self.delete_goal(from, out);
    }

    /// Deletes the rows of the agents `old` had and the org no longer names.
    pub(super) fn drop_goals_of(&mut self, old: &Org, out: &mut Vec<Event>) {
        for located in old.agents() {
            if !self.knows(&located.agent.name) {
                self.delete_goal(&located.agent.name, out);
            }
        }
    }

    fn goal_text(&self, agent: &AgentName) -> Option<String> {
        resolve(&self.org, agent).ok()?.goal
    }

    /// Writes the agent's row, or deletes it when it has no goal.
    fn save_goal_row(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        match self.rt_mut(agent).goal.row.clone() {
            Some(row) => goal_saved(self.ports.store.save_goal(&row), out),
            None => self.delete_goal(agent, out),
        }
    }

    fn delete_goal(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        goal_saved(self.ports.store.delete_goal(agent), out);
    }
}

/// Reports a goal row that couldn't be written; not fatal.
fn goal_saved(result: Result<(), StoreError>, out: &mut Vec<Event>) {
    if let Err(e) = result {
        out.push(Event::CommandRejected {
            reason: format!("couldn't save state: {e}"),
        });
    }
}

#[cfg(test)]
mod tests;
