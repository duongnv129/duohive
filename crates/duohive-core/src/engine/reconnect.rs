//! Reconnect at start-up (TD §4.1 Start-up; Review Focus 3; D9, D10, D22, D26).
//!
//! `start_up` restores the session rows and asks for the live windows; the
//! inventory then settles each row, replays the hooks queued while DuoHive
//! was closed (and the live ones that arrived meanwhile), and only then
//! applies the exit rules to dead panes.

mod held;

pub(super) use held::Held;
use held::is_live;

use super::org_edit::drop_refusal;
use super::signals::is_valid_session_id;
use super::{Engine, Exit, reject};
use crate::event::Event;
use crate::hook::HookMessage;
use crate::launch::WindowId;
use crate::names::AgentName;
use crate::org::Org;
use crate::ports::{LiveWindow, OrgFileError, SessionRow};
use crate::restore::{InterruptedFrom, ViewState};
use crate::status::{AgentState, Trigger};
use crate::worktree::TaskId;

/// What start-up holds until the inventory arrives.
#[derive(Debug)]
pub(super) struct Reconnect {
    /// Agents whose rows were restored.
    restored: Vec<AgentName>,
    /// Rows for agents the org doesn't name, settled by the inventory.
    orphans: Vec<SessionRow>,
    /// Live hooks that arrived before the replay, in arrival order.
    buffered: Vec<HookMessage>,
    /// Restored rows in a running state (UI §4.1.2's "Reconnecting to N agents…").
    pub(super) reconnecting: u32,
}

/// A dead pane found by the inventory, settled after the replay.
type DeadPane = (AgentName, WindowId, Option<i32>);

impl Engine {
    /// Restores the session rows, asks the runtime for its windows and returns
    /// the `Snapshot`. Never probes directories (D26).
    pub fn start_up(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        let rows = self.ports.store.load_sessions().unwrap_or_else(|e| {
            out.push(Event::CommandRejected {
                reason: format!("couldn't load state: {e}"),
            });
            Vec::new()
        });
        // Before the inventory settles any row, so a token is checked against
        // the sessions as they were when DuoHive closed (P3-D24).
        self.take_closed_calls(&rows, &mut out);
        self.view_state = self.ports.store.load_view_state().unwrap_or_else(|e| {
            out.push(Event::CommandRejected {
                reason: format!("couldn't load state: {e}"),
            });
            None
        });
        self.load_inbox(&mut out);
        self.load_chat(&mut out);
        self.load_cards(&mut out);
        // Stopped means no row: a stale one goes. The exception is a marked row of an agent the org
        // names, kept while `resume_after_restart` is on (TD §5.7).
        let resume = self.settings.resume_after_restart;
        let (stopped, rows): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .partition(|r| r.status.state == AgentState::Stopped);
        let (kept, stopped): (Vec<_>, Vec<_>) = stopped
            .into_iter()
            .partition(|r| resume && r.interrupted_from.is_some() && self.knows(&r.agent));
        for row in stopped {
            self.delete_row(&row.agent, &mut out);
        }
        let rows: Vec<_> = kept.into_iter().chain(rows).collect();
        let (known, orphans): (Vec<_>, Vec<_>) =
            rows.into_iter().partition(|r| self.knows(&r.agent));
        let running = known.iter().filter(|r| r.status.state.is_running()).count();
        let restored = known.into_iter().map(|row| self.restore(row)).collect();
        // Before the replay, whose hooks may say how a goal went.
        self.load_goals(&mut out);
        self.usage_start_up(&mut out);
        // With rows for agents the org no longer names, the inventory decides.
        if orphans.is_empty() && self.org_error.is_none() {
            self.mark_last_good(&mut out);
        }
        self.reconnect = Some(Reconnect {
            restored,
            orphans,
            buffered: Vec::new(),
            reconnecting: u32::try_from(running).unwrap_or(u32::MAX),
        });
        self.needs_you_shown = self.needs_you();
        self.replaying = true;
        self.ports.runtime.inventory();
        // The restored sessions say which worktrees are in use (P2-D6).
        self.reset_removing(&mut out);
        self.worktrees_stale = true;
        self.publish_worktrees(&mut out);
        out.insert(0, Event::Snapshot(Box::new(self.snapshot())));
        self.alerts_unavailable(&mut out);
        out
    }

    /// Whether a session row the inventory hasn't settled yet, for an agent
    /// the org doesn't name, ran in `task`'s worktree: it may still be live,
    /// so the worktree counts as in use (P2-D6).
    pub(super) fn orphan_in(&self, agent: &AgentName, task: &TaskId) -> bool {
        self.reconnect.as_ref().is_some_and(|r| {
            r.orphans
                .iter()
                .any(|row| &row.agent == agent && row.worktree.as_ref() == Some(task))
        })
    }

    /// Shutdown (Review Focus 3): hooks taken but not applied (the start-up
    /// buffer, then `queued`, in arrival order) go to `pending_hooks`, so the
    /// next start replays them. A failed write is logged; the rest are still tried.
    pub(super) fn keep_unapplied_hooks(&mut self, queued: Vec<HookMessage>) {
        let buffered = self
            .reconnect
            .as_mut()
            .map(|r| std::mem::take(&mut r.buffered))
            .unwrap_or_default();
        let now = self.ports.clock.now();
        for message in buffered.into_iter().chain(queued) {
            if let Err(e) = self.ports.store.queue_pending_hook(&message, now) {
                tracing::warn!(agent = %message.agent, error = %e, "hook lost at shutdown");
            }
        }
    }

    /// A hook: buffered until the start-up replay, else handled now.
    pub(super) fn hook_or_buffer(&mut self, message: HookMessage) -> Vec<Event> {
        if let Some(reconnect) = self.reconnect.as_mut() {
            reconnect.buffered.push(message);
            return Vec::new();
        }
        self.on_hook(&message)
    }

    /// The start-up inventory, in D9's order. A later one only settles held rows.
    pub(super) fn on_inventory(&mut self, windows: &[LiveWindow]) -> Vec<Event> {
        let Some(reconnect) = self.reconnect.take() else {
            let mut out = self.check_adopted(windows);
            out.extend(self.settle_held(windows));
            return out;
        };
        let mut out = Vec::new();
        let mut restored = reconnect.restored;
        let adopted = self.settle_orphans(reconnect.orphans, &restored, windows, &mut out);
        restored.extend(adopted);
        let dead = self.match_windows(&restored, windows, &mut out);
        let unknown = windows
            .iter()
            .filter(|w| !restored.contains(&w.agent) && !self.is_held(&w.agent));
        for w in unknown {
            tracing::info!(agent = %w.agent, window = %w.window.0, "window with no session row left running");
        }
        self.replay(reconnect.buffered, &mut out);
        for (agent, window, status) in dead {
            out.extend(self.on_exit(&agent, &window, Exit::PaneDied(status)));
        }
        self.finish_reconnect(&mut out);
        self.start_restore(&mut out);
        out
    }

    /// `ConnectionLost`. Before the start-up inventory it ends the reconnect:
    /// the server took every window, so orphan rows go; queued then buffered
    /// hooks replay in order, then running agents are errored.
    pub(super) fn connection_lost(&mut self, reason: &str) -> Vec<Event> {
        let Some(reconnect) = self.reconnect.take() else {
            let mut out = self.settle_held(&[]);
            out.extend(self.on_connection_lost(reason));
            return out;
        };
        let mut out = Vec::new();
        self.drop_rows(reconnect.orphans, &[], &mut out);
        if self.org_error.is_none() {
            self.mark_last_good(&mut out);
        }
        self.replay(reconnect.buffered, &mut out);
        out.extend(self.on_connection_lost(reason));
        self.finish_reconnect(&mut out);
        out
    }

    /// Step 4: `NeedsYouChanged` (always) and `Reconnected`; then the calls
    /// queued while closed run (P3-D24), and agents at rest get their waiting messages.
    fn finish_reconnect(&mut self, out: &mut Vec<Event>) {
        let items = self.needs_you();
        self.needs_you_shown.clone_from(&items);
        out.push(Event::NeedsYouChanged(items));
        self.replaying = false;
        // Orphan sessions no longer hold their worktrees in use.
        self.worktrees_stale = true;
        out.push(Event::Reconnected);
        self.sync_goals(false, out);
        self.recheck_goals();
        self.run_closed_calls(out);
        self.deliver_all(out);
    }

    /// `SaveViewState`: stores the org pane's folds and selection; a failure is reported, not fatal.
    pub(super) fn save_view_state(&mut self, v: ViewState) -> Vec<Event> {
        match self.ports.store.save_view_state(&v) {
            Ok(()) => {
                self.view_state = Some(v);
                Vec::new()
            }
            Err(e) => reject(format!("couldn't save state: {e}")),
        }
    }

    /// Puts a row's state back, with `last_signal_at = now`: time DuoHive was
    /// closed is not silence it saw. A starting agent gets a fresh start timeout.
    pub(super) fn restore(&mut self, row: SessionRow) -> AgentName {
        let now = self.ports.clock.now();
        let deadline =
            (row.status.state == AgentState::Starting).then(|| now + self.cfg.start_timeout);
        let rt = self.rt_mut(&row.agent);
        rt.status = row.status;
        rt.token = row.token;
        rt.window = row.window;
        rt.last_reply = row.last_reply;
        rt.task_at_launch = row.task_at_launch;
        rt.saw_end_hook = row.saw_end_hook;
        rt.last_task = row.last_task;
        rt.cli = row.cli;
        rt.worktree = row.worktree;
        rt.launched_as_duo = row.launched_as_duo;
        rt.cli_session_id = row.cli_session_id;
        rt.interrupted_from = row.interrupted_from;
        rt.last_signal_at = now;
        rt.start_deadline = deadline;
        row.agent
    }

    /// Step 1: live windows keep their state, dead panes wait for step 3, and a
    /// running agent with no window is stopped without an error (D9). Other
    /// windows are never touched.
    pub(super) fn match_windows(
        &mut self,
        restored: &[AgentName],
        windows: &[LiveWindow],
        out: &mut Vec<Event>,
    ) -> Vec<DeadPane> {
        let mut dead = Vec::new();
        for agent in restored {
            if !self.agents.contains_key(agent) {
                // Named by the loaded org only, and the last good org was kept.
                self.delete_row(agent, out);
                continue;
            }
            match windows.iter().find(|w| &w.agent == agent) {
                Some(w) => {
                    self.set_window(agent, Some(w.window.clone()), out);
                    match w.dead {
                        Some(status) => dead.push((agent.clone(), w.window.clone(), status)),
                        None => self.rt_mut(agent).last_activity_secs = Some(w.activity_secs),
                    }
                }
                None if self.state_of(agent).is_running() => {
                    // A session that was busy or about to be is marked, and its row kept, so the
                    // CLI's own session can be resumed (TD §5.7).
                    let mark = self.interruption(agent);
                    let rt = self.rt_mut(agent);
                    rt.window = None;
                    rt.interrupted_from = mark;
                    self.while_lost(|engine| engine.change(agent, &Trigger::Stop, None, out));
                }
                None => self.set_window(agent, None, out),
            }
        }
        dead
    }

    /// The mark for a running `agent` whose window is gone: set when resuming is on, the agent was
    /// working, waiting or starting, and it has a valid CLI session id.
    fn interruption(&self, agent: &AgentName) -> Option<InterruptedFrom> {
        let rt = self.agents.get(agent)?;
        let id = rt.cli_session_id.as_deref()?;
        if !self.settings.resume_after_restart || !is_valid_session_id(id) {
            return None;
        }
        InterruptedFrom::of(rt.status.state)
    }

    /// Step 2: the queued hooks in order, then the live ones buffered meanwhile.
    fn replay(&mut self, buffered: Vec<HookMessage>, out: &mut Vec<Event>) {
        let pending = self.ports.store.take_pending_hooks().unwrap_or_else(|e| {
            out.push(Event::CommandRejected {
                reason: format!("couldn't read queued hooks: {e}"),
            });
            Vec::new()
        });
        for message in pending.into_iter().chain(buffered) {
            out.extend(self.on_hook(&message));
        }
    }

    /// Rows for agents `org.toml` no longer names (edited while DuoHive was
    /// closed). Rows whose window is gone or dead are dropped. While a live
    /// one remains, the loaded org is never accepted: the last good org is
    /// kept, as a reload would, when it names every live agent (those orphans
    /// and the loaded org's own); otherwise the rows are held. Returns the
    /// agents restored here.
    fn settle_orphans(
        &mut self,
        orphans: Vec<SessionRow>,
        restored: &[AgentName],
        windows: &[LiveWindow],
        out: &mut Vec<Event>,
    ) -> Vec<AgentName> {
        // With none, start-up has already accepted the org.
        if orphans.is_empty() {
            return Vec::new();
        }
        let (live, gone): (Vec<_>, Vec<_>) = orphans
            .into_iter()
            .partition(|r| is_live(windows, &r.agent));
        self.drop_rows(gone, windows, out);
        let Some(refusal) = live
            .iter()
            .find_map(|r| drop_refusal(&r.agent, r.status.state))
        else {
            if self.org_error.is_none() {
                self.mark_last_good(out);
            }
            return Vec::new();
        };
        let must_name: Vec<AgentName> = live
            .iter()
            .map(|r| r.agent.clone())
            .chain(
                restored
                    .iter()
                    .filter(|a| is_live(windows, a) && self.state_of(a) != AgentState::Stopped)
                    .cloned(),
            )
            .collect();
        let keeper = if self.org_error.is_none() {
            self.ports
                .store
                .last_good_org()
                .filter(|org| must_name.iter().all(|a| names(org, a)))
        } else {
            None
        };
        match keeper {
            Some(org) => self.keep_last_good(org, refusal, live, out),
            None => {
                self.hold(live, out);
                Vec::new()
            }
        }
    }

    /// Starts on the last good org with the banner, so a running agent the
    /// file dropped stays manageable; restores the rows (that org names them all).
    fn keep_last_good(
        &mut self,
        org: Org,
        e: OrgFileError,
        rows: Vec<SessionRow>,
        out: &mut Vec<Event>,
    ) -> Vec<AgentName> {
        let old = std::mem::replace(&mut self.org, org);
        self.sync_agents();
        let restored = rows.into_iter().map(|row| self.restore(row)).collect();
        self.load_goals(out);
        out.push(self.org_changed(&old));
        self.org_error = Some(e.clone());
        out.push(Event::OrgFileError(Some(e)));
        restored
    }

    /// Deletes rows for agents no org in use names. D9: their windows are
    /// never killed; a dead pane is left too, as it may hold the last output.
    pub(super) fn drop_rows(
        &mut self,
        rows: Vec<SessionRow>,
        windows: &[LiveWindow],
        out: &mut Vec<Event>,
    ) {
        for row in rows {
            match windows.iter().find(|w| w.agent == row.agent) {
                Some(w) if w.dead.is_some() => tracing::info!(
                    agent = %row.agent, window = %w.window.0,
                    "agent not in the org: row dropped, dead pane left with its last output"
                ),
                Some(w) => tracing::info!(
                    agent = %row.agent, window = %w.window.0,
                    "agent not in the org: row dropped, window left running"
                ),
                None => {}
            }
            self.delete_row(&row.agent, out);
        }
    }

    /// Records `agent`'s window, saving the row when it changed (a stopped
    /// agent has no row, so none is saved for it).
    fn set_window(&mut self, agent: &AgentName, window: Option<WindowId>, out: &mut Vec<Event>) {
        let stopped = self.state_of(agent) == AgentState::Stopped;
        let rt = self.rt_mut(agent);
        if rt.window != window {
            rt.window = window;
            if !stopped {
                self.save_row(agent, out);
            }
        }
    }
}

/// Whether `org` names `agent` (Duo included).
fn names(org: &Org, agent: &AgentName) -> bool {
    org.is_duo(agent) || org.find_agent(agent).is_some()
}

#[cfg(test)]
mod tests;
