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
use crate::status::{AgentState, Trigger};
use crate::time::Millis;
use crate::usage::prompt_hash;

/// How long a goal passed at launch waits, once the CLI is up, for its sign: the CLI may
/// still be loading before it takes its first prompt.
const LAUNCH_GOAL_WAIT: Duration = Duration::from_secs(15);

/// How long an agent stays working after a turn end when nothing more is heard of its goal.
const GOAL_HOLD: Duration = Duration::from_secs(30);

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
    /// `/goal clear` was the last thing typed in.
    clearing: bool,
    /// A question DuoHive hadn't heard of held the last paste back: nothing more goes into
    /// this turn until the agent waits on you, or rests.
    held_back: bool,
    /// The CLI paused it: the next turn end is the end of the work.
    paused: bool,
    /// When a turn ended that the goal held back: the agent is working between turns.
    turn_over: Option<Millis>,
    /// Nothing more was heard of the goal: a screen at rest ends the work.
    last_look: bool,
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

    /// When a turn end held back is looked at once more. A typed goal's own wait goes first.
    pub(super) fn hold_due(&self) -> Option<Millis> {
        let since = self.turn_over.filter(|_| self.paste.is_none())?;
        Some(since + GOAL_HOLD)
    }

    /// Whether the agent is between turns, so its screen may say how the goal went (SG-D2).
    pub(super) fn is_between_turns(&self) -> bool {
        self.turn_over.is_some()
    }

    /// Whether a screen at rest ends the work.
    pub(super) fn ends_at_rest(&self) -> bool {
        self.last_look
    }

    /// The agent goes on, or its work is over: no turn end is held back.
    pub(super) fn clear_hold(&mut self) {
        self.turn_over = None;
        self.last_look = false;
    }

    /// A busy screen: the work is not over yet.
    pub(super) fn seen_busy(&mut self) {
        self.last_look = false;
    }

    /// The agent is not in a turn any more, or waits on you: DuoHive knows of the question.
    pub(super) fn turn_left(&mut self) {
        self.clear_hold();
        self.held_back = false;
    }

    /// The hash of the goal the agent is to have.
    fn wanted(&self) -> Option<&String> {
        let row = self.row.as_ref();
        row.filter(|r| r.state != GoalState::Removed)
            .map(|r| &r.hash)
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
        if goal.wanted() == wanted.as_ref() {
            return;
        }
        // A stopped agent's goal comes back with its session, if that is resumed.
        let in_session = if running {
            goal.live || goal.paste.is_some() || goal.launched.is_some()
        } else {
            goal.is(GoalState::Pending) || goal.is(GoalState::Active)
        };
        let old = goal.row.take().filter(|_| in_session);
        goal.note = None;
        goal.failed = false;
        goal.urgent = urgent && wanted.is_some();
        let state = match wanted {
            Some(_) => GoalState::Pending,
            None => GoalState::Removed,
        };
        goal.row = wanted.or(old.map(|r| r.hash)).map(|hash| GoalRow {
            agent: agent.clone(),
            hash,
            state,
            reason: None,
        });
        self.save_goal_row(agent, out);
        let typed = self.deliver_goal(agent, out);
        let goal = &self.rt_mut(agent).goal;
        // The goal that held the last turn end is gone. A new one you saved goes in soon.
        if goal.turn_over.is_some() && !typed && !goal.urgent {
            self.release(agent, out);
        }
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
        if held || rt.delivery.is_some() || rt.stopping || !can_take || rt.goal.held_back {
            return false;
        }
        if rt.goal.is(GoalState::Removed) {
            self.clear_goal(agent, out);
            return false;
        }
        let pending =
            rt.goal.is(GoalState::Pending) && !rt.goal.failed && (at_rest || rt.goal.urgent);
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

    /// Types `/goal clear` for a goal taken off the agent.
    fn clear_goal(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        if let Err(reason) = self.type_goal(agent, CLEAR_COMMAND.to_owned(), false) {
            tracing::warn!(%agent, reason, "couldn't clear the goal");
            return;
        }
        let goal = &mut self.rt_mut(agent).goal;
        goal.row = None;
        goal.live = false;
        goal.clearing = true;
        self.save_goal_row(agent, out);
    }

    /// `PasteFailed` for a goal or a clear; false when neither was typed in. `dialog`: the
    /// screen showed one, or a question.
    pub(super) fn goal_paste_failed(
        &mut self,
        agent: &AgentName,
        reason: &str,
        dialog: bool,
        out: &mut Vec<Event>,
    ) -> bool {
        let in_turn = !self.state_of(agent).is_at_rest();
        let rt = self.rt_mut(agent);
        let is_working = rt.status.state == AgentState::Working;
        if rt.goal.paste.is_none() {
            if !rt.goal.clearing || rt.delivery.is_some() {
                return false;
            }
            tracing::warn!(%agent, reason, "couldn't clear the goal");
            rt.goal.clearing = false;
            if rt.goal.row.is_none() {
                rt.goal.held_back = is_working;
                rt.goal.row = Some(GoalRow {
                    agent: agent.clone(),
                    hash: String::new(),
                    state: GoalState::Removed,
                    reason: None,
                });
                self.save_goal_row(agent, out);
            }
            return true;
        }
        if !(dialog && in_turn) {
            self.goal_not_set(agent, reason, out);
            return true;
        }
        rt.goal.held_back = is_working;
        self.update_run(agent, out, |rt| rt.goal.paste = None);
        self.refresh_notice(agent, out);
        self.look_at_goal(agent);
        self.recheck_waits(agent, out);
        true
    }

    /// Pastes `text` and submits it, after interrupting the turn when `interrupt`.
    fn type_goal(
        &mut self,
        agent: &AgentName,
        text: String,
        interrupt: bool,
    ) -> Result<(), String> {
        // The keys before a paste are for an agent at rest: in a turn they start an interrupt,
        // or answer a question.
        let at_rest = self.state_of(agent).is_at_rest();
        let (before, keys, dialog, submit) = self.with_running_adapter(agent, |a| {
            let (before, dialog) = if at_rest {
                (a.before_paste_keys(), a.dialog_check())
            } else {
                (Vec::new(), a.question_check())
            };
            (before, a.interrupt(), dialog, a.submit_keys())
        })?;
        self.rt_mut(agent).goal.clearing = false;
        if interrupt {
            self.ports
                .runtime
                .interrupt_and_paste(agent, keys, dialog, text, submit);
        } else {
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
        let current = goal.wanted().cloned();
        if current.is_some() && tried.is_none_or(|p| Some(p.hash) == current) {
            goal.failed = true;
            // The text you saved has had its turn: tried again at rest.
            goal.urgent = false;
            goal.note = Some(format!("couldn't set the goal \u{b7} {reason}"));
            self.refresh_notice(agent, out);
        }
        self.deliver_next(agent, out);
        if self.rt_mut(agent).goal.paste.is_none() {
            // It may have been taken all the same, or its turn may be over.
            self.look_at_goal(agent);
        }
        // Nothing changed state, so waits held by the paste end here (P3-D23).
        self.recheck_waits(agent, out);
    }

    /// Reads the screen once more: at rest, the agent's work is over.
    pub(super) fn look_at_goal(&mut self, agent: &AgentName) {
        if self.state_of(agent) == AgentState::Working {
            let now = self.ports.clock.now();
            let goal = &mut self.rt_mut(agent).goal;
            goal.turn_over = Some(now);
            goal.last_look = true;
        }
        self.ports.runtime.capture(agent);
    }

    /// Whether a turn end is not the end of the agent's work.
    pub(super) fn holds_turn_end(&self, agent: &AgentName) -> bool {
        self.agents.get(agent).is_some_and(|rt| {
            rt.goal.paste.is_some() || (rt.goal.is(GoalState::Active) && !rt.goal.paused)
        })
    }

    /// A turn ended and the agent goes on: its reply is kept, and its screen is read for the
    /// goal's verdict.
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
        if self.state_of(agent) == AgentState::Waiting {
            // A declined prompt ended the turn.
            self.change(agent, &Trigger::Answered, None, out);
        }
        self.wait_for_verdict(agent);
    }

    /// A working agent is between turns: its screen is read soon.
    fn wait_for_verdict(&mut self, agent: &AgentName) {
        if self.state_of(agent) != AgentState::Working {
            return;
        }
        let now = self.ports.clock.now();
        let settle_due = now + self.cfg.settle_after;
        let rt = self.rt_mut(agent);
        rt.goal.turn_over = Some(now);
        rt.goal.last_look = false;
        rt.settle_due = Some(settle_due);
    }

    /// The turn end held back was the end of the work.
    pub(super) fn release(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        self.rt_mut(agent).goal.clear_hold();
        if self.state_of(agent) == AgentState::Working {
            let is_duo = self.org.is_duo(agent);
            self.change(agent, &Trigger::TurnEnded { is_duo }, None, out);
        }
    }

    /// After a restart: a goal may have ended while DuoHive was closed.
    pub(super) fn recheck_goals(&mut self) {
        for agent in self.agent_names() {
            if self.rt_mut(&agent).goal.live {
                self.wait_for_verdict(&agent);
            }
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
            GoalSignal::Paused => {
                self.rt_mut(agent).goal.paused = true;
                self.release_if_held(agent, out);
            }
            GoalSignal::Met | GoalSignal::Cleared => self.goal_over(agent, None, out),
            GoalSignal::Ended { reason } => self.goal_over(agent, Some(reason), out),
        }
    }

    /// The goal ended; `reason` is why the CLI gave up on it.
    fn goal_over(&mut self, agent: &AgentName, reason: Option<&String>, out: &mut Vec<Event>) {
        let goal = &mut self.rt_mut(agent).goal;
        goal.live = false;
        if goal.is(GoalState::Active) {
            goal.note = reason.map(|r| format!("goal ended \u{b7} {r}"));
            self.set_goal_state(agent, GoalState::Ended, reason.cloned(), out);
            self.refresh_notice(agent, out);
        }
        self.release_if_held(agent, out);
    }

    fn release_if_held(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        if self.rt_mut(agent).goal.turn_over.is_some() {
            self.release(agent, out);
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
        goal.paused = false;
        goal.launched = None;
        if !from_screen {
            goal.clear_hold();
        }
        let current = goal.wanted().cloned();
        if goal.is(GoalState::Removed) || taken.is_some_and(|p| Some(p.hash) != current) {
            // The text changed while the old one went in, or the goal was taken off the agent.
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
    pub(super) fn launch_goal(
        &mut self,
        agent: &AgentName,
        out: &mut Vec<Event>,
    ) -> Option<String> {
        // Goals are taken up at the end of the reconnect; this start came sooner.
        if self.reconnect.is_some() && self.load_goals(out) {
            self.sync_goal(agent, false, out);
        }
        let pending = self.rt_mut(agent).goal.is(GoalState::Pending);
        pending.then(|| self.goal_text(agent)).flatten()
    }

    /// A new session is starting, with `goal` as its first prompt if any.
    pub(super) fn goal_launched(
        &mut self,
        agent: &AgentName,
        goal: Option<&str>,
        out: &mut Vec<Event>,
    ) {
        let is_resumed = self.rt_mut(agent).cli_session_id.is_some();
        if !is_resumed && self.rt_mut(agent).goal.is(GoalState::Removed) {
            self.rt_mut(agent).goal.row = None;
            self.save_goal_row(agent, out);
        }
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

    /// The session is over: nothing typed into it matters any more. An agent about to be
    /// resumed after a restart keeps its active goal.
    pub(super) fn goal_session_over(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        let rt = self.rt_mut(agent);
        rt.goal = GoalRt {
            row: rt.goal.row.take(),
            failed: rt.goal.failed,
            note: rt.goal.note.take(),
            ..GoalRt::default()
        };
        if rt.interrupted_from.is_none() {
            self.goal_lost(agent, out);
        }
    }

    /// The session with the goal is gone: it is set again at the next start.
    pub(super) fn goal_lost(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        if self.rt_mut(agent).goal.is(GoalState::Active) {
            self.set_goal_state(agent, GoalState::Pending, None, out);
        }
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
