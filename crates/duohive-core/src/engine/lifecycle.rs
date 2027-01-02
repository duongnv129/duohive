//! Starting, stopping, viewing and giving work (TD §5.1, §5.5; D24, D26, D27, D30, P2-D11).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::timers::DELIVERY_WAIT;
use super::{AgentRt, Delivery, Engine, reject};
use crate::adapter::{CliAdapter, CliPresence, untested_notice};
use crate::cli_kind::CliKind;
use crate::command::Command;
use crate::event::Event;
use crate::goal::set_command;
use crate::inbox::MessageId;
use crate::inherit::{expand_home, resolve};
use crate::launch::{Key, LaunchSpec, ResumeTarget};
use crate::names::AgentName;
use crate::ports::HeldBy;
use crate::status::{AgentState, Trigger};
use crate::tool::Given;
use crate::validate::{DirStatus, agent_problem};
use crate::worktree::{RunIn, TaskId};

impl Engine {
    /// `StartAgent`: a fresh launch with no task, from stopped or errored.
    pub(super) fn start_agent(&mut self, agent: AgentName) -> Vec<Event> {
        if !self.knows(&agent) {
            return reject(format!("no agent named {agent}"));
        }
        if self.creating_worktree(&agent) {
            return reject(getting_ready(&agent));
        }
        if self.state_of(&agent).is_running() {
            return reject(format!("{agent} is already running"));
        }
        self.launch_or_queue(agent, None, RunIn::Directory)
    }

    /// `GiveWork` by state (TD §5.1). `run` applies to a fresh launch only: a
    /// finished or idle agent takes the task where its session already runs.
    pub(super) fn give_work(&mut self, agent: AgentName, task: String, run: RunIn) -> Vec<Event> {
        let mut out = Vec::new();
        match self.give_by(&agent, task, run, Giver::You, &mut out) {
            Ok(_) | Err(GiveRefusal::Launch(_)) => out,
            Err(GiveRefusal::Unknown) => reject(format!("no agent named {agent}")),
            Err(GiveRefusal::EmptyTask) => reject("the task is empty"),
            Err(GiveRefusal::GettingReady) => reject(getting_ready(&agent)),
            Err(GiveRefusal::Typing) => reject(typing_into(&agent)),
            Err(GiveRefusal::Pending) => vec![Event::GiveWorkRefused {
                state: self.state_of(&agent),
                agent,
                pending: true,
            }],
            Err(GiveRefusal::Busy(state)) => vec![Event::GiveWorkRefused {
                agent,
                state,
                pending: false,
            }],
        }
    }

    /// Gives work by state (TD §5.1) for anything but your Give work:
    /// `start_agent`, `assign_to_role`, cards and your messages. Nothing is
    /// typed into the agent you are typing into (P3-D19).
    pub(super) fn give(
        &mut self,
        agent: &AgentName,
        task: String,
        run: RunIn,
        out: &mut Vec<Event>,
    ) -> Result<Given, GiveRefusal> {
        self.give_by(agent, task, run, Giver::Other, out)
    }

    /// Gives work by state (TD §5.1): the one path for Give work, `start_agent`,
    /// `assign_to_role` and your messages. A launch's events go to `out`; a new
    /// worktree gives `CreatingWorktree`, and the launch follows its `Created`.
    fn give_by(
        &mut self,
        agent: &AgentName,
        task: String,
        run: RunIn,
        giver: Giver,
        out: &mut Vec<Event>,
    ) -> Result<Given, GiveRefusal> {
        if !self.knows(agent) {
            return Err(GiveRefusal::Unknown);
        }
        if task.trim().is_empty() {
            return Err(GiveRefusal::EmptyTask);
        }
        if self.creating_worktree(agent) {
            return Err(GiveRefusal::GettingReady);
        }
        match self.state_of(agent) {
            AgentState::Stopped | AgentState::Errored => {
                let launched = self.launch_or_queue(agent.clone(), Some(task), run);
                let rejected = launched.iter().find_map(|e| match e {
                    Event::CommandRejected { reason } => Some(reason.clone()),
                    _ => None,
                });
                out.extend(launched);
                if self.creating_worktree(agent) {
                    return Ok(Given::CreatingWorktree);
                }
                match self.state_of(agent) {
                    AgentState::Errored | AgentState::Stopped => {
                        let reason = self
                            .agents
                            .get(agent)
                            .and_then(|rt| rt.status.error.clone())
                            .or(rejected)
                            .unwrap_or_else(|| "couldn't start".to_owned());
                        Err(GiveRefusal::Launch(reason))
                    }
                    _ => Ok(Given::Started { worktree: false }),
                }
            }
            // P2-D11: one delivery at a time.
            AgentState::Finished | AgentState::Idle
                if self.agents.get(agent).is_some_and(AgentRt::is_pending) =>
            {
                Err(GiveRefusal::Pending)
            }
            // P3-D19: a paste would join your half-typed line; only your own
            // Give work goes in.
            AgentState::Finished | AgentState::Idle
                if giver == Giver::Other && self.typing.as_ref() == Some(agent) =>
            {
                Err(GiveRefusal::Typing)
            }
            AgentState::Finished | AgentState::Idle => {
                match self.type_next_turn(agent, task, None) {
                    Ok(events) => out.extend(events),
                    Err(reason) => out.extend(reject(reason)),
                }
                Ok(Given::TypedIn)
            }
            // Starting has no input box yet; working and waiting are busy.
            state @ (AgentState::Starting | AgentState::Working | AgentState::Waiting) => {
                Err(GiveRefusal::Busy(state))
            }
        }
    }

    /// `StopAgent`: quit a running agent, or clear an errored one. Refused while
    /// its worktree is being created, so the launch can't run over the stop (P2-D20).
    pub(super) fn stop_agent(&mut self, agent: &AgentName) -> Vec<Event> {
        if !self.knows(agent) {
            return reject(format!("no agent named {agent}"));
        }
        if self.creating_worktree(agent) {
            return reject(getting_ready(agent));
        }
        let mut out = Vec::new();
        match self.state_of(agent) {
            AgentState::Stopped => {}
            AgentState::Errored => {
                if let Some(window) = self.rt_mut(agent).window.take() {
                    self.ports.runtime.kill(agent, &window);
                }
                self.change(agent, &Trigger::Stop, None, &mut out);
            }
            // A key could answer the open prompt ("Yes" is often the default),
            // so the window is killed with no keys; the exit still ends stopped.
            AgentState::Waiting => {
                let rt = self.rt_mut(agent);
                rt.stopping = true;
                match rt.window.clone() {
                    Some(window) => self.ports.runtime.kill(agent, &window),
                    None => self
                        .ports
                        .runtime
                        .stop(agent, Vec::new(), None, Duration::ZERO),
                }
            }
            AgentState::Starting
            | AgentState::Working
            | AgentState::Finished
            | AgentState::Idle => {
                self.rt_mut(agent).stopping = true;
                // The runtime reads the screen before each key: a prompt DuoHive hasn't
                // heard of gets none, as above. Stopping must always work: with no
                // adapter there are no quit keys, and the runtime kills the window
                // after the grace.
                let mut keys = vec![Key::Escape];
                let (quit, question) = self
                    .with_running_adapter(agent, |a| (a.quit_keys(), a.question_check()))
                    .unwrap_or_default();
                keys.extend(quit);
                let grace = self.cfg.stop_grace;
                self.ports.runtime.stop(agent, keys, question, grace);
            }
        }
        out
    }

    /// `ViewAgent`: finished → idle; anything else is unchanged.
    pub(super) fn view_agent(&mut self, agent: &AgentName) -> Vec<Event> {
        if !self.knows(agent) {
            return reject(format!("no agent named {agent}"));
        }
        let mut out = Vec::new();
        if self.state_of(agent) == AgentState::Finished {
            self.change(agent, &Trigger::Viewed, None, &mut out);
        }
        out
    }

    /// `StartFailed`: the window could not open; `last_task` stays for a retry.
    pub(super) fn on_start_failed(&mut self, agent: &AgentName, reason: String) -> Vec<Event> {
        let mut out = Vec::new();
        if self.agents.contains_key(agent) {
            self.change(agent, &Trigger::LaunchFailed, Some(reason), &mut out);
        }
        out
    }

    /// Records which CLIs exist, then runs the queued launches in order (D30).
    pub(super) fn on_cli_inventory(&mut self, list: Vec<(CliKind, CliPresence)>) -> Vec<Event> {
        self.cli = Some(list.into_iter().collect());
        let mut out: Vec<Event> = std::mem::take(&mut self.queued_launches)
            .into_iter()
            .flat_map(|c| self.on_command(c))
            .collect();
        // A restore that was waiting for the CLIs can go on (TD §5.7).
        self.pump_restore(&mut out);
        out
    }

    /// Caches directory statuses and reports each agent's problem (D26). The
    /// first one, after the first frame, is start-up's worktree check (TD §5.3).
    pub(super) fn on_dir_inventory(&mut self, list: Vec<(PathBuf, DirStatus)>) -> Vec<Event> {
        let first = self.dirs.is_none();
        self.dirs = Some(list.into_iter().collect());
        let mut out = vec![Event::OrgChanged {
            org: Box::new(self.org.clone()),
            problems: self.problems(),
        }];
        if first {
            self.check_worktrees(None, &mut out);
        }
        out
    }

    /// Queues a launch until the first `CliInventory` (D30), else runs it: in
    /// the agent's directory, or in a new worktree when `run` asks for one and
    /// there is a task. The queued command keeps `run` and runs through
    /// `on_command` again, so its state is re-checked.
    pub(super) fn launch_or_queue(
        &mut self,
        agent: AgentName,
        task: Option<String>,
        run: RunIn,
    ) -> Vec<Event> {
        if self.replace.is_some() {
            return reject(super::replace::REPLACING.to_owned());
        }
        if self.cli.is_none() {
            self.queued_launches.push(match task {
                None => Command::StartAgent { agent },
                Some(task) => Command::GiveWork { agent, task, run },
            });
            return Vec::new();
        }
        match (task, run) {
            (Some(task), RunIn::NewWorktree) => self.begin_worktree(&agent, task),
            (task, _) => self.launch(&agent, task, None, None),
        }
    }

    /// A fresh launch (TD §5.1), in `worktree`'s path when given.
    pub(super) fn launch(
        &mut self,
        agent: &AgentName,
        task: Option<String>,
        worktree: Option<(TaskId, PathBuf)>,
        resume: Option<ResumeTarget>,
    ) -> Vec<Event> {
        let r = match resolve(&self.org, agent) {
            Ok(r) => r,
            Err(e) => return reject(e.message),
        };
        let home = self.cfg.home.clone();
        let probe = r
            .directory
            .as_deref()
            .map(|d| self.ports.dirs.probe(&expand_home(d, &home)));
        if let Some(problem) = agent_problem(&r, &home, probe) {
            return reject(problem);
        }
        let cli = r.cli;
        let adapters = Arc::clone(&self.adapters);
        let presence = self.cli.as_ref().and_then(|m| m.get(&cli)).cloned();
        let (Some(CliPresence::Found { version }), Some(adapter)) = (presence, adapters.get(cli))
        else {
            return self.launch_fails(agent, task, not_found(cli));
        };
        let mut out = Vec::new();
        if let Some(old) = self.rt_mut(agent).window.take() {
            self.ports.runtime.kill(agent, &old);
        }
        self.last_listed.remove(agent);
        let (worktree, cwd) = worktree.unzip();
        let resumed_id = resume.as_ref().map(|r| r.session_id.clone());
        let stacked_prompt = r.prompt.clone();
        if resume.is_none() {
            self.goal_lost(agent, &mut out);
        }
        let goal = (task.is_none() && resume.is_none())
            .then(|| self.launch_goal(agent, &mut out))
            .flatten();
        let spec = LaunchSpec {
            agent: r,
            task: task.clone().or_else(|| goal.as_deref().map(set_command)),
            run_dir: self.cfg.data_dir.join("run").join(agent.as_str()),
            hook_exe: self.cfg.hook_exe.clone(),
            home,
            cwd,
            resume,
        };
        let mut cmd = match adapter.launch(&spec) {
            Ok(cmd) => cmd,
            Err(e) => return self.launch_fails(agent, task, e.to_string()),
        };
        let token = self.ports.ids.new_token();
        cmd.env.extend([
            ("DUOHIVE_TOKEN".to_owned(), token.0.clone()),
            ("DUOHIVE_AGENT".to_owned(), agent.to_string()),
            (
                "DUOHIVE_DATA_DIR".to_owned(),
                self.cfg.data_dir.to_string_lossy().into_owned(),
            ),
        ]);
        self.ports.runtime.start(agent, cmd);
        let now = self.ports.clock.now();
        let deadline = now + self.cfg.start_timeout;
        let as_duo = self.org.is_duo(agent);
        let rt = self.rt_mut(agent);
        rt.token = Some(token);
        rt.launched_as_duo = as_duo;
        // A resumed launch already knows its session (V11-D4); a hook's id
        // can't replace it (first id wins).
        rt.cli_session_id = resumed_id;
        rt.interrupted_from = None;
        rt.last_hook_sent_at = 0;
        rt.task_at_launch = task.is_some() || goal.is_some();
        rt.last_task = task;
        rt.start_deadline = Some(deadline);
        rt.last_signal_at = now;
        rt.stopping = false;
        rt.saw_end_hook = false;
        rt.waiting_prompt = None;
        rt.pre_read_done = false;
        rt.exit_pending = None;
        rt.settle_due = None;
        rt.last_activity_secs = None;
        // Saved on the session row by the change below, so a restart keeps it.
        self.update_run(agent, &mut out, |rt| {
            rt.cli = Some(cli);
            rt.worktree = worktree;
            rt.delivery = None;
        });
        self.goal_launched(agent, goal.as_deref(), &mut out);
        self.usage_launch(agent, &stacked_prompt, &mut out);
        self.change(agent, &Trigger::Launch, None, &mut out);
        // Your message to a stopped agent is taken by the launch it starts (P3-D18).
        let rt = self.rt_mut(agent);
        if rt.task_at_launch
            && let Some(id) = rt.launch_message.take()
        {
            self.mark_delivered(id, &mut out);
        }
        let rt = self.rt_mut(agent);
        rt.version_notice = untested_notice(cli.binary(), &version, adapter.tested_versions());
        self.refresh_notice(agent, &mut out);
        out
    }

    /// A launch that fails before any window: starting, then errored (D24).
    pub(super) fn launch_fails(
        &mut self,
        agent: &AgentName,
        task: Option<String>,
        reason: String,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        let rt = self.rt_mut(agent);
        // No window runs this launch, so hooks from an older one must not match.
        rt.token = None;
        rt.interrupted_from = None;
        rt.task_at_launch = task.is_some();
        rt.last_task = task;
        self.update_run(agent, &mut out, |rt| rt.worktree = None);
        self.change(agent, &Trigger::Launch, None, &mut out);
        self.change(
            agent,
            &Trigger::LaunchFailed,
            Some(reason.clone()),
            &mut out,
        );
        if let Some(id) = self.rt_mut(agent).launch_message.take() {
            self.drop_message(id, reason, &mut out);
        }
        out
    }

    /// Give work on finished or idle: the task is typed in as the next turn. The
    /// agent stays at rest until a sign it took the task (P2-D11): a busy or
    /// prompt-submit hook, or a `~` busy read, moves it to working. A message
    /// (`message` set) goes in the same way but isn't the agent's last task.
    pub(super) fn type_next_turn(
        &mut self,
        agent: &AgentName,
        task: String,
        message: Option<MessageId>,
    ) -> Result<Vec<Event>, String> {
        let (before, checks, submit) = self.with_running_adapter(agent, |a| {
            (a.before_paste_keys(), a.screen_checks(), a.submit_keys())
        })?;
        self.ports
            .runtime
            .paste(agent, before, checks, task.clone(), submit);
        let now = self.ports.clock.now();
        let rt = self.rt_mut(agent);
        if message.is_none() {
            rt.last_task = Some(task.clone());
        }
        rt.last_signal_at = now;
        let mut out = Vec::new();
        self.update_run(agent, &mut out, |rt| {
            rt.delivery = Some(Delivery {
                task,
                due: now + DELIVERY_WAIT,
                message,
            });
        });
        self.save_row(agent, &mut out);
        Ok(out)
    }

    /// `PasteFailed`: a pending delivery is reported not taken, with the reason.
    pub(super) fn on_paste_failed(
        &mut self,
        agent: &AgentName,
        reason: String,
        held_by: Option<HeldBy>,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        if self.agents.contains_key(agent)
            && self.goal_paste_failed(agent, &reason, held_by.is_some(), &mut out)
        {
            return out;
        }
        let rt = self.agents.get(agent);
        if !rt.is_some_and(|rt| rt.delivery.is_some()) {
            tracing::debug!(%agent, reason, "paste failed with no delivery pending");
            return Vec::new();
        }
        if held_by == Some(HeldBy::Question { unsent: true }) && self.requeue_held(agent, &mut out)
        {
            return out;
        }
        let question = matches!(held_by, Some(HeldBy::Question { .. }));
        self.not_taken(agent, reason, question)
    }

    /// Ends `agent`'s pending delivery as not taken (P2-D11): a task is
    /// reported, a message is dropped and never pasted again. The next waiting
    /// message may then go in.
    pub(super) fn not_taken(
        &mut self,
        agent: &AgentName,
        reason: String,
        question: bool,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        let mut ended = None;
        self.update_run(agent, &mut out, |rt| ended = rt.delivery.take());
        match ended {
            Some(Delivery {
                message: Some(id), ..
            }) => self.drop_message(id, reason, &mut out),
            Some(Delivery { task, .. }) => out.insert(
                0,
                Event::GiveWorkNotTaken {
                    agent: agent.clone(),
                    task,
                    reason,
                    question,
                },
            ),
            None => {}
        }
        self.deliver_next(agent, &mut out);
        // Nothing changed state, so waits held by the delivery end here (P3-D23).
        self.recheck_waits(agent, &mut out);
        out
    }

    /// Calls `f` with the adapter of the CLI `agent` runs on: the one it was
    /// launched on, else the one the org resolves to.
    pub(super) fn with_running_adapter<T>(
        &self,
        agent: &AgentName,
        f: impl FnOnce(&dyn CliAdapter) -> T,
    ) -> Result<T, String> {
        let cli: CliKind = self
            .agents
            .get(agent)
            .and_then(|rt| rt.cli)
            .or_else(|| resolve(&self.org, agent).ok().map(|r| r.cli))
            .ok_or_else(|| format!("no agent named {agent}"))?;
        self.adapters.get(cli).map(f).ok_or_else(|| not_found(cli))
    }
}

/// P3-D19's refusal while you type into `agent`.
pub(super) fn typing_into(agent: &AgentName) -> String {
    format!("you are typing into {agent}")
}

/// P2-D20's refusal while `agent`'s worktree is being created.
pub(super) fn getting_ready(agent: &AgentName) -> String {
    format!("{agent} is getting a worktree ready")
}

/// D24's row text for a CLI that is not installed.
pub(super) fn not_found(cli: CliKind) -> String {
    format!(
        "{} not found · install it or change its CLI (e)",
        cli.binary()
    )
}

/// Who gives the work: your Give work types in even while you type into
/// the agent (it is your own act); anything else is held back (P3-D19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Giver {
    /// Your Give work.
    You,
    /// A tool, a card, an assignment or a message.
    Other,
}

#[cfg(test)]
mod delivery_tests;
#[cfg(test)]
mod stop_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod worktree_tests;

/// Why work could not be given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum GiveRefusal {
    /// No agent has that name.
    Unknown,
    /// Busy in this state.
    Busy(AgentState),
    /// A delivery is still waiting to be taken (P2-D11).
    Pending,
    /// You are typing into the agent (P3-D19).
    Typing,
    /// Its worktree is being created (P2-D20).
    GettingReady,
    /// The task is empty.
    EmptyTask,
    /// The launch failed; its events say why.
    Launch(String),
}
