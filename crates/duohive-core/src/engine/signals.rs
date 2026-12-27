//! Hook signals, screen reads and exits (TD §4.2, §5.5, §6.1; D2, D17, D21).

use super::{Engine, ExitPending};
use crate::adapter::{GoalSignal, HookCoverage, HookSignal, ScreenState};
use crate::event::Event;
use crate::hook::HookMessage;
use crate::inherit::resolve;
use crate::launch::WindowId;
use crate::names::AgentName;
use crate::status::{AgentState, Trigger, WaitingOn, transition};
use crate::worktree::RunIn;

/// How an agent's window ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Exit {
    /// The pane's process ended; `None` when killed by a signal.
    PaneDied(Option<i32>),
    /// The window vanished.
    WindowGone,
}

/// Longest CLI session id kept.
const MAX_SESSION_ID_LEN: usize = 128;

/// An id is `[A-Za-z0-9_][A-Za-z0-9_-]{0,127}`: it never starts with a dash, so
/// on a CLI's argv it can't be read as an option.
pub(super) fn is_valid_session_id(id: &str) -> bool {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    (1..=MAX_SESSION_ID_LEN).contains(&id.len())
        && id.bytes().next().is_some_and(word)
        && id.bytes().all(|b| word(b) || b == b'-')
}

/// What the exit rules decide (TD §5.5).
enum ExitOutcome {
    Stopped,
    Errored(String),
    /// A zero exit waiting for its end hook (D21).
    Wait,
}

impl Engine {
    /// A hook (TD §6.1): authenticated by agent and token, then mapped to a trigger.
    pub(super) fn on_hook(&mut self, message: &HookMessage) -> Vec<Event> {
        let Some(agent) = self.authenticate(message) else {
            tracing::warn!(
                agent = ?message.agent,
                event = ?message.event,
                "hook dropped: unknown agent or wrong token"
            );
            return Vec::new();
        };
        let (signal, session_id, goal) = self
            .with_running_adapter(&agent, |a| {
                (
                    a.parse_hook(&message.event, &message.payload),
                    a.cli_session_id(&message.event, &message.payload),
                    a.goal_signal(&message.event, &message.payload),
                )
            })
            .unwrap_or((None, None, None));
        let recorded = self.record_cli_session_id(&agent, session_id);
        let now = self.ports.clock.now();
        let rt = self.rt_mut(&agent);
        rt.last_signal_at = now;
        let was_quiet = rt.status.quiet;
        rt.status.quiet = false;
        rt.status.quiet_since = None;
        // The listener runs connections concurrently, so a hook can arrive after
        // a newer one; `0` is an unknown send time and applies as it comes.
        let sent = message.sent_at_ms;
        let stale = sent != 0 && sent < rt.last_hook_sent_at;
        if sent != 0 && !stale {
            rt.last_hook_sent_at = sent;
        }
        let mut out = Vec::new();
        // A goal's sign counts even late: only what came before it can overtake it.
        if let Some(goal) = goal.filter(|g| !stale || *g == GoalSignal::Active) {
            self.on_goal_signal(&agent, &goal, false, &mut out);
        }
        let moved = match signal {
            Some(HookSignal::SessionEnded) => self.on_end_hook(&agent, &mut out),
            Some(signal) if stale => {
                self.apply_stale_hook(&agent, signal, &mut out);
                false
            }
            Some(signal) => self.apply_hook(&agent, signal, &mut out),
            None => false,
        };
        if recorded && !moved && !was_quiet {
            self.save_row(&agent, &mut out);
        }
        if was_quiet && !moved {
            let status = self.rt_mut(&agent).status.clone();
            out.push(Event::AgentStatusChanged {
                agent: agent.clone(),
                status,
            });
            self.save_row(&agent, &mut out);
        }
        out
    }

    /// Keeps the first valid id a launch reports; later ones and odd ones are ignored.
    /// Returns whether `id` was recorded.
    fn record_cli_session_id(&mut self, agent: &AgentName, id: Option<String>) -> bool {
        let Some(id) = id.filter(|id| is_valid_session_id(id)) else {
            return false;
        };
        let rt = self.rt_mut(agent);
        if rt.cli_session_id.is_some() {
            return false;
        }
        rt.cli_session_id = Some(id);
        true
    }

    /// The agent a hook names, when it is known and the token is its current one.
    fn authenticate(&self, message: &HookMessage) -> Option<AgentName> {
        let agent = AgentName::parse(&message.agent).ok()?;
        if !self.knows(&agent) {
            return None;
        }
        let token = self.agents.get(&agent)?.token.as_ref()?;
        same_token(&token.0, &message.token).then_some(agent)
    }

    /// Ready, busy, needs-input and turn-end hooks. Returns whether the agent moved.
    fn apply_hook(&mut self, agent: &AgentName, signal: HookSignal, out: &mut Vec<Event>) -> bool {
        let state = self.state_of(agent);
        match &signal {
            HookSignal::Ready => self.goal_cli_ready(agent, out),
            // The goal goes on.
            HookSignal::Busy | HookSignal::NeedsInput { .. } => {
                self.rt_mut(agent).goal.clear_hold();
            }
            _ => {}
        }
        let is_duo = self.org.is_duo(agent);
        let task_at_launch = self.rt_mut(agent).task_at_launch;
        let mut error = None;
        let (trigger, prompt, reply) = match signal {
            HookSignal::Ready => (
                Trigger::Ready {
                    has_task: task_at_launch,
                },
                None,
                None,
            ),
            HookSignal::Busy => match state {
                AgentState::Starting => (Trigger::Ready { has_task: true }, None, None),
                AgentState::Waiting => (Trigger::Answered, None, None),
                // D2: a new turn typed straight into the pane.
                _ => (Trigger::NewWork, None, None),
            },
            HookSignal::NeedsInput { prompt } => (Trigger::NeedsInput, prompt, None),
            HookSignal::TurnEnded { last_reply } => {
                (Trigger::TurnEnded { is_duo }, None, last_reply)
            }
            // P2-D24: errored with the reason; the window stays recorded, so
            // `s` or a fresh launch kills the session still up in it.
            HookSignal::TurnFailed { reason } => {
                error = Some(reason);
                (Trigger::TurnFailed, None, None)
            }
            HookSignal::SessionEnded => return false,
        };
        if matches!(trigger, Trigger::TurnEnded { .. }) && self.holds_turn_end(agent) {
            self.hold_turn_end(agent, reply, out);
            return false;
        }
        if transition(state, &trigger).is_none() {
            return false;
        }
        // TD §6.5: each of Duo's turn ends with a reply is a chat line, even a
        // repeated one (`take_reply`'s dedupe is for `LastReplyChanged` only).
        if is_duo && let Some(r) = &reply {
            self.chat_reply(r.clone(), out);
        }
        // The reply goes out before the state change it came with, so a turn end lands
        // with its reply already current (P2-D8).
        out.extend(self.take_reply(agent, reply));
        self.change(agent, &trigger, error, out);
        if trigger == Trigger::NeedsInput {
            self.rt_mut(agent).waiting_prompt = prompt;
        }
        true
    }

    /// A hook older than one already applied: only its reply is kept.
    fn apply_stale_hook(&mut self, agent: &AgentName, signal: HookSignal, out: &mut Vec<Event>) {
        tracing::debug!(%agent, ?signal, "hook older than the last applied, state kept");
        let HookSignal::TurnEnded {
            last_reply: Some(reply),
        } = signal
        else {
            return;
        };
        if self.org.is_duo(agent) {
            self.chat_reply(reply.clone(), out);
        }
        if let Some(event) = self.take_reply(agent, Some(reply)) {
            self.save_row(agent, out);
            out.push(event);
        }
    }

    /// The end hook: remembered, and it settles a zero exit waiting for it (D21).
    fn on_end_hook(&mut self, agent: &AgentName, out: &mut Vec<Event>) -> bool {
        let now = self.ports.clock.now();
        let rt = self.rt_mut(agent);
        rt.saw_end_hook = true;
        let Some(pending) = rt.exit_pending.take() else {
            self.save_row(agent, out);
            return false;
        };
        let outcome = if now < pending.due {
            ExitOutcome::Stopped
        } else {
            late_exit(rt.stopping, pending.status)
        };
        out.extend(self.finish_exit(agent, &pending.window, true, outcome));
        true
    }

    /// Sets the last reply; the event to emit when it changed.
    pub(super) fn take_reply(&mut self, agent: &AgentName, reply: Option<String>) -> Option<Event> {
        let reply = reply?;
        let rt = self.rt_mut(agent);
        if rt.last_reply.as_deref() == Some(reply.as_str()) {
            return None;
        }
        rt.last_reply = Some(reply.clone());
        Some(Event::LastReplyChanged {
            agent: agent.clone(),
            reply: Some(reply),
        })
    }

    /// A settled screen read (TD §4.2, D2): moves only where no hook covers the move.
    pub(super) fn on_screen(&mut self, agent: &AgentName, text: &str) -> Vec<Event> {
        let state = self.state_of(agent);
        if !self.agents.contains_key(agent) || !state.is_running() {
            return Vec::new();
        }
        let Ok((signal, coverage)) =
            self.with_running_adapter(agent, |a| (a.read_screen(text), a.coverage()))
        else {
            return Vec::new();
        };
        let mut goal_out = Vec::new();
        if let Some(goal) = signal.goal {
            self.on_goal_signal(agent, &goal, true, &mut goal_out);
        }
        // The goal's end may have moved it.
        let state = self.state_of(agent);
        let is_duo = self.org.is_duo(agent);
        let task_at_launch = self.rt_mut(agent).task_at_launch;
        let trigger = signal
            .state
            .and_then(|seen| screen_trigger(state, seen, coverage, task_at_launch, is_duo));
        let reply_event = if coverage.last_reply {
            None
        } else {
            self.take_reply(agent, signal.last_reply)
        };
        let had_reply = reply_event.is_some();
        // The reply goes out before the state change it came with (P2-D8).
        let mut out: Vec<Event> = reply_event.into_iter().chain(goal_out).collect();
        let asks = signal.state == Some(ScreenState::NeedsInput);
        let waiting_on = signal.waiting_on.filter(|_| asks);
        let goal = &mut self.rt_mut(agent).goal;
        let work_over = signal.state == Some(ScreenState::AtRest) && goal.ends_at_rest();
        if signal.state == Some(ScreenState::Busy) {
            goal.seen_busy();
        }
        let ends_turn = matches!(trigger, Some(Trigger::TurnEnded { .. }));
        let moved = if work_over {
            self.release(agent, &mut out);
            true
        } else if ends_turn && self.holds_turn_end(agent) {
            // Each read at rest says it again: only the first one starts the hold.
            if !self.rt_mut(agent).goal.is_between_turns() {
                self.hold_turn_end(agent, None, &mut out);
            }
            false
        } else {
            trigger.is_some_and(|t| self.change_with(agent, &t, None, true, waiting_on, &mut out))
        };
        if !moved && had_reply {
            self.save_row(agent, &mut out);
        }
        if !moved && asks && state == AgentState::Waiting {
            self.set_waiting_on(agent, waiting_on, &mut out);
        }
        out
    }

    /// A waiting agent's screen shows a prompt: what it waits on follows the screen
    /// (P2-D23), in place, so a waiting agent restored after a restart gets it at its
    /// next read. Not saved.
    fn set_waiting_on(
        &mut self,
        agent: &AgentName,
        waiting_on: Option<WaitingOn>,
        out: &mut Vec<Event>,
    ) {
        let rt = self.rt_mut(agent);
        if rt.status.waiting_on == waiting_on {
            return;
        }
        rt.status.waiting_on = waiting_on;
        let status = rt.status.clone();
        out.push(Event::AgentStatusChanged {
            agent: agent.clone(),
            status,
        });
    }

    /// `Started`: records the agent's current window. A window reported after
    /// its launch already ended never leaks: an errored agent with no window
    /// keeps it (so a stop or relaunch kills it), any other is killed now.
    pub(super) fn on_started(&mut self, agent: &AgentName, window: WindowId) -> Vec<Event> {
        if !self.agents.contains_key(agent) {
            tracing::debug!(%agent, window = %window.0, "window started for an unknown agent");
            return Vec::new();
        }
        let state = self.state_of(agent);
        let rt = self.rt_mut(agent);
        if rt.killed_window.as_ref() == Some(&window) {
            tracing::debug!(%agent, window = %window.0, "window already killed, ignored");
            return Vec::new();
        }
        let keep = state.is_running() || (state == AgentState::Errored && rt.window.is_none());
        if !keep {
            tracing::debug!(%agent, window = %window.0, ?state, "late window killed");
            self.ports.runtime.kill(agent, &window);
            return Vec::new();
        }
        rt.window = Some(window);
        let mut out = Vec::new();
        self.save_row(agent, &mut out);
        out
    }

    /// `PaneDied` or `WindowGone`: the exit rules, for the agent's current window only.
    pub(super) fn on_exit(
        &mut self,
        agent: &AgentName,
        window: &WindowId,
        exit: Exit,
    ) -> Vec<Event> {
        let current = self.agents.get(agent).filter(|rt| {
            rt.window.as_ref() == Some(window)
                && rt.status.state.is_running()
                && rt.exit_pending.is_none()
        });
        if current.is_none() {
            if let Some(out) = self.held_exit(agent, window, exit) {
                return out;
            }
            tracing::debug!(%agent, window = %window.0, ?exit, "exit of a window not current, ignored");
            return Vec::new();
        }
        let (status, dead_pane) = match exit {
            Exit::PaneDied(status) => (status, true),
            Exit::WindowGone => (None, false),
        };
        match self.exit_outcome(agent, status) {
            ExitOutcome::Wait => {
                let due = self.ports.clock.now() + self.cfg.end_hook_grace;
                self.rt_mut(agent).exit_pending = Some(ExitPending {
                    window: window.clone(),
                    status,
                    due,
                });
                Vec::new()
            }
            outcome => self.finish_exit(agent, window, dead_pane, outcome),
        }
    }

    /// Rules 1–5 of TD §5.5 for an exit with `status`.
    fn exit_outcome(&mut self, agent: &AgentName, status: Option<i32>) -> ExitOutcome {
        let has_end_hook = self
            .with_running_adapter(agent, |a| a.coverage().session_end)
            .unwrap_or(false);
        let binary = self.binary_of(agent);
        let rt = self.rt_mut(agent);
        if rt.stopping {
            return ExitOutcome::Stopped;
        }
        if rt.status.state == AgentState::Starting {
            return ExitOutcome::Errored(match status {
                Some(127) => format!("{binary} not found (code 127)"),
                Some(code) => format!("{binary} exited at start (code {code})"),
                None => format!("{binary} exited at start (killed by a signal)"),
            });
        }
        match status {
            Some(0) if rt.saw_end_hook || !has_end_hook => ExitOutcome::Stopped,
            Some(0) => ExitOutcome::Wait,
            _ => ExitOutcome::Errored(unexpected(status)),
        }
    }

    /// Applies an exit's outcome: the window is forgotten (and killed when its
    /// pane is dead); stopped may relaunch when a restart was asked for.
    fn finish_exit(
        &mut self,
        agent: &AgentName,
        window: &WindowId,
        dead_pane: bool,
        outcome: ExitOutcome,
    ) -> Vec<Event> {
        let rt = self.rt_mut(agent);
        let restart = rt.stopping && rt.restart_after_stop;
        rt.window = None;
        rt.exit_pending = None;
        rt.stopping = false;
        rt.restart_after_stop = false;
        if dead_pane {
            self.ports.runtime.kill(agent, window);
        }
        let mut out = Vec::new();
        match outcome {
            ExitOutcome::Stopped => {
                self.change(agent, &Trigger::Stop, None, &mut out);
                if restart {
                    out.extend(self.launch_or_queue(agent.clone(), None, RunIn::Directory));
                }
            }
            ExitOutcome::Errored(reason) => {
                self.change(agent, &Trigger::UnexpectedExit, Some(reason), &mut out);
            }
            ExitOutcome::Wait => {}
        }
        out
    }

    /// Zero exits whose end hook never came: errored at their due time (D21),
    /// or stopped when a stop arrived during the grace.
    pub(super) fn expire_exits(&mut self) -> Vec<Event> {
        let now = self.ports.clock.now();
        let due: Vec<(AgentName, ExitPending)> = self
            .agents
            .iter()
            .filter_map(|(a, rt)| rt.exit_pending.clone().map(|p| (a.clone(), p)))
            .filter(|(_, p)| p.due <= now)
            .collect();
        due.into_iter()
            .flat_map(|(agent, p)| {
                let outcome = late_exit(self.rt_mut(&agent).stopping, p.status);
                self.finish_exit(&agent, &p.window, true, outcome)
            })
            .collect()
    }

    /// `ConnectionLost`: every running agent is errored; windows stay recorded
    /// so a relaunch kills them first.
    pub(super) fn on_connection_lost(&mut self, reason: &str) -> Vec<Event> {
        tracing::warn!(reason, "tmux connection lost");
        let running: Vec<AgentName> = self
            .agents
            .iter()
            .filter(|(_, rt)| rt.status.state.is_running())
            .map(|(a, _)| a.clone())
            .collect();
        let mut out = Vec::new();
        for agent in running {
            let rt = self.rt_mut(&agent);
            rt.stopping = false;
            rt.restart_after_stop = false;
            rt.exit_pending = None;
            let reason = Some("tmux server exited".to_owned());
            self.while_lost(|engine| {
                engine.change(&agent, &Trigger::UnexpectedExit, reason, &mut out)
            });
        }
        out
    }

    /// The executable of the CLI `agent` was launched on, else the one it resolves to.
    fn binary_of(&self, agent: &AgentName) -> &'static str {
        self.agents
            .get(agent)
            .and_then(|rt| rt.cli)
            .or_else(|| resolve(&self.org, agent).ok().map(|r| r.cli))
            .map_or("the CLI", |cli| cli.binary())
    }
}

/// The trigger a settled screen implies, or `None` where a hook covers it (D2).
fn screen_trigger(
    state: AgentState,
    seen: ScreenState,
    coverage: HookCoverage,
    task_at_launch: bool,
    is_duo: bool,
) -> Option<Trigger> {
    use AgentState::{Finished, Idle, Starting, Waiting, Working};
    match (state, seen) {
        (Starting, ScreenState::Busy) if !coverage.busy => Some(Trigger::Ready { has_task: true }),
        (Finished | Idle, ScreenState::Busy) if !coverage.busy => Some(Trigger::NewWork),
        // D2: no hook reports the user's answer to a prompt.
        (Waiting, ScreenState::Busy) => Some(Trigger::Answered),
        // D2: a trust or login prompt shows before any hook can fire.
        (Starting, ScreenState::NeedsInput) => Some(Trigger::NeedsInput),
        (Working, ScreenState::NeedsInput) if !coverage.needs_input => Some(Trigger::NeedsInput),
        (Working, ScreenState::AtRest) if !coverage.turn_end => Some(Trigger::TurnEnded { is_duo }),
        // D2: a declined prompt fires no hook (spike S1).
        (Waiting, ScreenState::AtRest) => Some(Trigger::TurnEnded { is_duo }),
        (Starting, ScreenState::AtRest) if !coverage.ready => Some(Trigger::Ready {
            has_task: task_at_launch,
        }),
        _ => None,
    }
}

/// A zero exit whose end hook missed the grace: rule 5, unless a stop was asked for.
fn late_exit(stopping: bool, status: Option<i32>) -> ExitOutcome {
    if stopping {
        ExitOutcome::Stopped
    } else {
        ExitOutcome::Errored(unexpected(status))
    }
}

/// Rule 5's row text.
fn unexpected(status: Option<i32>) -> String {
    match status {
        Some(code) => format!("exited unexpectedly (code {code})"),
        None => "exited unexpectedly".to_owned(),
    }
}

/// Compares tokens in time independent of where they differ (TD §6.1).
pub(crate) fn same_token(expected: &str, given: &str) -> bool {
    let (a, b) = (expected.as_bytes(), given.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod failed;
#[cfg(test)]
mod order;
#[cfg(test)]
mod races;
#[cfg(test)]
mod session_id;
#[cfg(test)]
mod tests;
