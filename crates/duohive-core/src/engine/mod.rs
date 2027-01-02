//! The sans-I/O engine (TD §3.3): one owner of all state. It takes commands and
//! adapter inputs, publishes events, and reaches the world only through the ports.

mod alerts;
mod assign;
mod cards;
mod chat;
mod create_org;
mod driver;
mod duo;
mod goal;
#[cfg(test)]
mod harness;
mod inbox;
mod lifecycle;
mod org_edit;
mod reconnect;
mod replace;
mod restore;
mod resume;
mod review;
mod review_rows;
mod rights;
mod signals;
mod stats;
mod timers;
mod tools;
mod usage_record;
mod worktrees;

pub use driver::run_core;
use duo::{Read, Wait};
pub use org_edit::preview_edit;
use reconnect::{Held, Reconnect};
use replace::PendingReplace;
use rights::Caller;
use signals::Exit;
use tools::Parked;
use worktrees::Creating;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::adapter::{Adapters, CliPresence, ModelList};
use crate::card::{Card, CardId};
use crate::chat::ChatEntry;
use crate::cli_kind::CliKind;
use crate::command::Command;
use crate::event::{AgentView, Event, NeedsYouItem, Snapshot};
use crate::hook::HookMessage;
use crate::inbox::{Message, MessageId};
use crate::inherit::{expand_home, resolve};
use crate::launch::{Token, WindowId};
use crate::names::AgentName;
use crate::org::Org;
use crate::ports::{
    Clock, Git, GitEvent, Ids, Notifier, OrgFileError, Runtime, RuntimeEvent, SessionRow, Store,
};
use crate::restore::{InterruptedFrom, ViewState};
use crate::session_catalog::{CatalogError, SessionCatalog, SessionInfo};
use crate::settings::Settings;
use crate::status::{AgentState, Status, Trigger, WaitingOn, transition};
use crate::time::Millis;
use crate::tool::ToolCall;
use crate::usage::{Feature, TaskRow};
use crate::validate::{DirProbe, DirStatus, agent_problem};
use crate::worktree::{TaskId, WorktreeRow};

/// Timings and places the engine needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineConfig {
    /// The user's home directory.
    pub home: PathBuf,
    /// DuoHive's data directory (D18).
    pub data_dir: PathBuf,
    /// The `duohive` executable that hooks call.
    pub hook_exe: PathBuf,
    /// How long a start may take before it errors (120 s, D6).
    pub start_timeout: Duration,
    /// How long a stop waits after the quit keys before killing (5 s, D6).
    pub stop_grace: Duration,
    /// Settle read delay after the last activity change (1.5 s, D6).
    pub settle_after: Duration,
    /// How long a zero exit waits for an end hook (500 ms, D21).
    pub end_hook_grace: Duration,
}

/// The ports the engine talks through.
pub struct Ports {
    /// The terminal multiplexer.
    pub runtime: Box<dyn Runtime>,
    /// Persistence.
    pub store: Box<dyn Store>,
    /// The wall clock.
    pub clock: Box<dyn Clock>,
    /// Token source.
    pub ids: Box<dyn Ids>,
    /// Directory probe (D26).
    pub dirs: Arc<dyn DirProbe>,
    /// Desktop alerts.
    pub notifier: Box<dyn Notifier>,
    /// Git worktrees.
    pub git: Box<dyn Git>,
    /// A CLI's past sessions.
    pub sessions: Box<dyn SessionCatalog>,
}

/// Everything the engine reacts to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A command from the UI (or Duo).
    Command(Command),
    /// A report from the runtime.
    Runtime(RuntimeEvent),
    /// A hook from an agent's CLI.
    Hook(HookMessage),
    /// Which CLIs are installed; launches wait for the first one (D30).
    CliInventory(Vec<(CliKind, CliPresence)>),
    /// D26: every resolved agent directory, probed after the first frame.
    DirInventory(Vec<(PathBuf, DirStatus)>),
    /// A report from git.
    Git(GitEvent),
    /// The user clicked an agent's alert.
    AlertClicked {
        /// Which agent.
        agent: AgentName,
    },
    /// A CLI's model list, read after the first frame; forwarded to the UI (TD §5.2).
    ModelsListed {
        /// Which CLI.
        cli: CliKind,
        /// The list, or why it couldn't be read.
        result: Result<ModelList, String>,
    },
    /// The session catalog's answer to a request for an agent's past sessions.
    SessionsListed {
        /// Which agent.
        agent: AgentName,
        /// The sessions, or why they couldn't be read.
        result: Result<Vec<SessionInfo>, CatalogError>,
    },
    /// A timer is due.
    Tick,
}

/// A zero exit waiting briefly for its end hook (D21).
#[derive(Clone, Debug, PartialEq, Eq)]
struct ExitPending {
    window: WindowId,
    status: Option<i32>,
    due: Millis,
}

/// A task pasted as the next turn, waiting for a sign the agent took it (P2-D11).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Delivery {
    task: String,
    due: Millis,
    /// The message this paste carries; `None` for a task you gave.
    message: Option<MessageId>,
}

/// One agent's runtime state.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent per-agent flags read separately across the engine"
)]
struct AgentRt {
    status: Status,
    /// The current launch's token (D1).
    token: Option<Token>,
    /// The current window: set by `Started`, cleared on a relaunch until the next `Started`.
    window: Option<WindowId>,
    task_at_launch: bool,
    stopping: bool,
    saw_end_hook: bool,
    last_signal_at: Millis,
    /// The newest `sent_at_ms` of a hook applied this launch (0 = none), so a
    /// hook that arrives after a newer one moves nothing.
    last_hook_sent_at: u64,
    last_activity_secs: Option<u64>,
    settle_due: Option<Millis>,
    start_deadline: Option<Millis>,
    last_reply: Option<String>,
    /// The note shown under the row: the version notice and the restore note, joined.
    notice: Option<String>,
    /// The untested-CLI-version note of the current launch.
    version_notice: Option<String>,
    /// What the restart did to this agent (TD §5.7).
    restore_note: Option<String>,
    last_task: Option<String>,
    restart_after_stop: bool,
    /// The `NeedsInput { prompt }` text while waiting (Task 13's excerpt).
    waiting_prompt: Option<String>,
    pre_read_done: bool,
    exit_pending: Option<ExitPending>,
    /// The window the start timeout killed, so a late `Started` for it is ignored.
    /// Kept across launches: tmux window ids are unique, so it never matches a new window.
    killed_window: Option<WindowId>,
    /// The CLI the current session was launched on (org edits apply on the next start).
    cli: Option<CliKind>,
    /// The worktree the current session runs in (saved on its session row).
    worktree: Option<TaskId>,
    /// The current session was launched as Duo (P3-D30).
    launched_as_duo: bool,
    /// The CLI's own id for the current session: the first valid one the launch reports.
    cli_session_id: Option<String>,
    /// The state this agent was in when its window was found gone at start-up: it waits to be
    /// resumed, and its stopped row is kept (TD §5.7).
    interrupted_from: Option<InterruptedFrom>,
    /// A next-turn paste not yet taken (P2-D11).
    delivery: Option<Delivery>,
    /// The worktree being created for the next launch (P2-D20).
    creating: Option<Creating>,
    /// Your message the next launch carries as its task (P3-D18).
    launch_message: Option<MessageId>,
    /// The recorded task this agent is working on (TD §5.8).
    open_task: Option<TaskRow>,
    /// The task that closed last, kept for the follow-up window.
    closed_task: Option<TaskRow>,
    /// The hash of the stacked prompt the current launch used.
    prompt_version: Option<String>,
    /// Its session goal (TD §5.9).
    goal: goal::GoalRt,
}

impl AgentRt {
    fn stopped(now: Millis) -> Self {
        Self {
            status: Status {
                state: AgentState::Stopped,
                quiet: false,
                quiet_since: None,
                from_screen: false,
                since: now,
                error: None,
                waiting_on: None,
            },
            token: None,
            window: None,
            task_at_launch: false,
            stopping: false,
            saw_end_hook: false,
            last_signal_at: now,
            last_hook_sent_at: 0,
            last_activity_secs: None,
            settle_due: None,
            start_deadline: None,
            last_reply: None,
            notice: None,
            version_notice: None,
            restore_note: None,
            last_task: None,
            restart_after_stop: false,
            waiting_prompt: None,
            pre_read_done: false,
            exit_pending: None,
            killed_window: None,
            cli: None,
            worktree: None,
            launched_as_duo: false,
            cli_session_id: None,
            interrupted_from: None,
            delivery: None,
            creating: None,
            launch_message: None,
            open_task: None,
            closed_task: None,
            prompt_version: None,
            goal: goal::GoalRt::default(),
        }
    }

    /// Whether something typed in is waiting for a sign that the agent took it: a task or
    /// message (P2-D11), or a goal (TD §5.9).
    fn is_pending(&self) -> bool {
        self.delivery.is_some() || self.goal.is_typed()
    }
}

/// The engine. See the module docs.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent engine-wide flags, each read in its own place"
)]
pub struct Engine {
    org: Org,
    org_error: Option<OrgFileError>,
    settings: Settings,
    settings_error: Option<OrgFileError>,
    agents: BTreeMap<AgentName, AgentRt>,
    /// `None` until the first `CliInventory` (D30).
    cli: Option<HashMap<CliKind, CliPresence>>,
    /// `None` until the first `DirInventory`: pending (D26).
    dirs: Option<HashMap<PathBuf, DirStatus>>,
    /// No org exists yet: the detected CLIs, until `CreateOrg` (UI §4.3).
    first_run: Option<Vec<(CliKind, CliPresence)>>,
    /// A replace waiting for the old tree's agents to stop (UI §4.8).
    replace: Option<PendingReplace>,
    /// The pending replace may be applied as soon as this dispatch returns.
    replace_ready: bool,
    /// Launch commands that arrived before the first `CliInventory`, in order (D30).
    queued_launches: Vec<Command>,
    /// The sessions last listed for each asking agent, for `ResumeSession` to
    /// check an id against, with the fingerprint they were read for.
    /// Replaced on every listing.
    last_listed: HashMap<AgentName, (resume::ListFingerprint, Vec<SessionInfo>)>,
    /// The listing in flight for each agent, with the fingerprint it was
    /// requested for: one request per agent at a time.
    pending_lists: HashMap<AgentName, resume::ListFingerprint>,
    /// The org pane's saved folds and selection (TD §5.7).
    view_state: Option<ViewState>,
    /// Agents interrupted by a restart, waiting to be resumed (TD §5.7).
    restore: restore::Restore,
    /// The Needs you list last reported in `NeedsYouChanged`.
    needs_you_shown: Vec<NeedsYouItem>,
    /// Set from `start_up` until the start-up inventory is applied (Task 15).
    reconnect: Option<Reconnect>,
    /// Start-up is replaying history: no alerts until `Reconnected` (P2-D14).
    replaying: bool,
    /// Rows of running agents no org names (controller ruling B).
    held: Held,
    /// The worktree rows last published in `Worktrees` (and `Snapshot`).
    worktrees_shown: Vec<WorktreeRow>,
    /// A worktree row, or whether one is in use, may have changed since.
    worktrees_stale: bool,
    /// When the 10-minute worktree check is next due (TD §5.3).
    worktree_check_due: Millis,
    /// Each worktree row's incarnation, given at its first check and dropped
    /// with the row, so a late answer never reaches a newer row of the same
    /// agent and task.
    worktree_generations: HashMap<(AgentName, TaskId), u64>,
    /// The next incarnation number.
    next_generation: u64,
    /// Messages queued or delivered, and the last 10 minutes' others, by id (TD §6.3).
    inbox: Vec<Message>,
    /// The next message id.
    next_message: u64,
    /// The agent you are typing into, which nothing is pasted into (P3-D19).
    typing: Option<AgentName>,
    /// Calls queued while DuoHive was closed, with the callers start-up
    /// found for their tokens; run after `Reconnected` (P3-D24).
    closed_calls: Vec<(Caller, ToolCall)>,
    /// The chat's last [`crate::chat::CHAT_LOAD`] entries, oldest first (TD §6.5).
    chat: Vec<ChatEntry>,
    /// The next chat entry id.
    next_chat: u64,
    /// Pending cards, oldest first (TD §6.2).
    cards: Vec<Card>,
    /// The next card id.
    next_card: u64,
    /// Tool calls waiting for an agent's worktree creation, oldest first (P3-D23).
    parked: Vec<Parked>,
    /// Duo's `wait_for_agent` calls not yet answered, oldest first (P3-D23).
    waits: Vec<Wait>,
    /// Duo's `read_agent` calls waiting for a screen, oldest first (P3-D23).
    reads: Vec<Read>,
    /// The last usage write failed, so the footer note was said and is not repeated (TD §5.8).
    usage_failing: bool,
    /// The task a change ends was lost, not stopped: its window went with no stop.
    task_lost: bool,
    /// Uses counted since the last flush (TD §5.8).
    counts: BTreeMap<Feature, u32>,
    /// When `counts` is written: set by the first count after a flush.
    counts_due: Option<Millis>,
    /// The UTC day usage was last rotated, once start-up has rotated.
    rotated_day: Option<i64>,
    /// The last rotation failed: the next tick tries again.
    rotation_failed: bool,
    /// Raw task rows in the store, as far as this process knows.
    raw_rows: usize,
    /// When each review's card was answered, oldest first (TD §5.8, `read_stats`).
    review_answers: Vec<Millis>,
    /// Finished tasks since the last review was answered.
    finished_since: u32,
    /// The task of an approved review, until it is delivered.
    review_task: Option<(MessageId, CardId)>,
    /// The review being run: its task was delivered and Duo's turn has not ended.
    open_review: Option<review::OpenReview>,
    cfg: EngineConfig,
    ports: Ports,
    adapters: Arc<Adapters>,
}

impl Engine {
    /// An engine with every agent stopped (D29: the caller passes any file errors).
    pub fn new(
        org: Org,
        org_error: Option<OrgFileError>,
        settings: Settings,
        settings_error: Option<OrgFileError>,
        cfg: EngineConfig,
        ports: Ports,
        adapters: Arc<Adapters>,
    ) -> Engine {
        let now = ports.clock.now();
        let mut engine = Engine {
            org,
            org_error,
            settings,
            settings_error,
            agents: BTreeMap::new(),
            cli: None,
            dirs: None,
            first_run: None,
            replace: None,
            replace_ready: false,
            queued_launches: Vec::new(),
            last_listed: HashMap::new(),
            pending_lists: HashMap::new(),
            view_state: None,
            restore: restore::Restore::default(),
            needs_you_shown: Vec::new(),
            reconnect: None,
            replaying: false,
            held: Held::default(),
            worktrees_shown: Vec::new(),
            worktrees_stale: false,
            worktree_check_due: now + timers::WORKTREE_CHECK_EVERY,
            worktree_generations: HashMap::new(),
            next_generation: 0,
            inbox: Vec::new(),
            next_message: 1,
            typing: None,
            closed_calls: Vec::new(),
            chat: Vec::new(),
            next_chat: 1,
            cards: Vec::new(),
            next_card: 1,
            parked: Vec::new(),
            waits: Vec::new(),
            reads: Vec::new(),
            usage_failing: false,
            task_lost: false,
            counts: BTreeMap::new(),
            counts_due: None,
            rotated_day: None,
            rotation_failed: false,
            raw_rows: 0,
            review_answers: Vec::new(),
            finished_since: 0,
            review_task: None,
            open_review: None,
            cfg,
            ports,
            adapters,
        };
        engine.agents = engine
            .agent_names()
            .into_iter()
            .map(|name| (name, AgentRt::stopped(now)))
            .collect();
        engine
    }

    /// Marks the session a first run: no `org.toml` yet, and this inventory is
    /// what the wizard shows (UI §4.3). Called before `start_up`.
    pub fn set_first_run(&mut self, inventory: Vec<(CliKind, CliPresence)>) {
        self.first_run = Some(inventory);
    }

    /// Handles one input and returns the events it caused, ending with
    /// `Worktrees` when the worktree rows changed and `NeedsYouChanged` when
    /// the Needs you list changed.
    pub fn handle(&mut self, input: Input) -> Vec<Event> {
        let mut out = self.dispatch(input);
        // Applying inside dispatch would let `sync_agents` drop an agent's
        // runtime state while the exit path still uses it (P2-D20's ghost).
        if std::mem::take(&mut self.replace_ready) {
            self.apply_replace(&mut out);
        }
        self.publish_worktrees(&mut out);
        self.publish_needs_you(&mut out);
        out
    }

    fn dispatch(&mut self, input: Input) -> Vec<Event> {
        match input {
            Input::Command(c) => self.on_command(c),
            Input::Runtime(RuntimeEvent::StartFailed { agent, reason }) => {
                self.on_start_failed(&agent, reason)
            }
            Input::Runtime(RuntimeEvent::Started { agent, window }) => {
                self.on_started(&agent, window)
            }
            Input::Runtime(RuntimeEvent::Screen { agent, text }) => {
                let mut out = self.on_screen(&agent, &text);
                self.answer_reads(&agent, &text, &mut out);
                out
            }
            Input::Runtime(RuntimeEvent::PaneDied {
                agent,
                window,
                status,
            }) => self.on_exit(&agent, &window, Exit::PaneDied(status)),
            Input::Runtime(RuntimeEvent::WindowGone { agent, window }) => {
                self.on_exit(&agent, &window, Exit::WindowGone)
            }
            Input::Runtime(RuntimeEvent::ConnectionLost { reason }) => {
                self.connection_lost(&reason)
            }
            Input::Hook(message) => self.hook_or_buffer(message),
            Input::CliInventory(list) => self.on_cli_inventory(list),
            Input::ModelsListed { cli, result } => vec![Event::ModelsListed { cli, result }],
            Input::SessionsListed { agent, result } => self.on_sessions_listed(agent, result),
            Input::DirInventory(list) => self.on_dir_inventory(list),
            Input::Runtime(RuntimeEvent::Activity { agent, at_secs }) => {
                self.on_activity(&agent, at_secs)
            }
            Input::Git(GitEvent::Created {
                agent,
                task,
                result,
            }) => self.on_created(&agent, &task, result),
            Input::Git(GitEvent::Checked {
                agent,
                task,
                merge,
                dirty_files,
                base,
                generation,
            }) => self.on_checked(&agent, &task, merge, dirty_files, base, generation),
            Input::Git(GitEvent::Removed {
                agent,
                task,
                result,
            }) => self.on_removed(&agent, &task, result),
            Input::AlertClicked { agent } => vec![Event::AlertClicked { agent }],
            Input::Tick => self.on_tick(),
            Input::Runtime(RuntimeEvent::Inventory(windows)) => self.on_inventory(&windows),
            Input::Runtime(RuntimeEvent::PasteFailed {
                agent,
                reason,
                dialog,
                unsent,
            }) => self.on_paste_failed(&agent, reason, dialog, unsent),
        }
    }

    fn on_command(&mut self, c: Command) -> Vec<Event> {
        if self.replace.is_some()
            && let Some(reason) = replace::replacing_refusal(&c)
        {
            return reject(reason.to_owned());
        }
        match c {
            Command::StartAgent { agent } => self.start_agent(agent),
            Command::SaveViewState(v) => self.save_view_state(v),
            Command::StopAgent { agent } => self.stop_agent(&agent),
            Command::GiveWork { agent, task, run } => self.give_work(agent, task, run),
            Command::ViewAgent { agent } => self.view_agent(&agent),
            Command::EditOrg(edit) => self.edit_org(&edit),
            Command::ReloadOrg => self.reload_org(),
            Command::CheckWorktrees => {
                let mut out = Vec::new();
                self.check_worktrees(None, &mut out);
                out
            }
            Command::DeleteWorktree {
                agent,
                task,
                confirmed,
            } => self.delete_worktree(&agent, &task, confirmed),
            Command::UpdateSettings(s) => self.update_settings(s),
            // Shutdown ends the driver loop before it gets here.
            Command::Shutdown => Vec::new(),
            Command::EraseUsage => self.erase_usage(),
            Command::EraseUsageFor { call_id } => self.erase_usage_for(call_id),
            Command::ReviewNow => self.review_now(),
            Command::Count(feature) => {
                self.count_feature(feature);
                Vec::new()
            }
            Command::Tool {
                call_id,
                token,
                call,
            } => self.on_tool(call_id, &token, &call),
            Command::SendMessage { to, text } => self.send_yours(to, text),
            Command::Typing { agent } => self.typing(agent),
            Command::ChatToDuo { text } => self.chat_to_duo(text),
            Command::ApproveCard { card, edited } => self.approve_card(card, edited.map(|c| *c)),
            Command::RejectCard { card } => self.reject_card(card),
            Command::AssignToRole {
                role,
                task,
                pick,
                run,
            } => self.assign_yours(role, task, pick, run),
            Command::CreateOrg {
                template,
                your_name,
                duo_cli,
            } => self.create_org(&template, your_name, duo_cli),
            Command::NewOrgFromTemplate { template } => self.start_replace(&template),
            Command::ListSessions { agent } => self.list_sessions(agent),
            Command::ResumeSession { agent, session_id } => self.resume_session(agent, session_id),
        }
    }

    /// Everything the UI needs to draw a frame.
    pub fn snapshot(&self) -> Snapshot {
        let mut problems = self.problems();
        let now = self.ports.clock.now();
        let agents = self
            .agent_names()
            .into_iter()
            .map(|name| {
                let rt = self.agents.get(&name);
                let view = AgentView {
                    status: rt.map_or_else(|| AgentRt::stopped(now).status, |r| r.status.clone()),
                    last_reply: rt.and_then(|r| r.last_reply.clone()),
                    notice: rt.and_then(|r| r.notice.clone()),
                    problem: problems.remove(&name),
                    cli: rt.and_then(|r| r.cli),
                    worktree: rt.and_then(|r| r.worktree.clone()),
                    delivery_pending: rt.is_some_and(AgentRt::is_pending),
                    inbox: self.waiting(&name),
                };
                (name, view)
            })
            .collect();
        Snapshot {
            org: self.org.clone(),
            agents,
            needs_you: self.needs_you(),
            org_error: self.org_error.clone(),
            settings_error: self.settings_error.clone(),
            reconnecting: self.reconnect.as_ref().map_or(0, |r| r.reconnecting),
            worktrees: self.worktrees_shown.clone(),
            cards: self.cards.clone(),
            chat: self.chat.clone(),
            your_queued: self.your_queued(),
            first_run: self.first_run.clone(),
            view_state: self.view_state.clone(),
        }
    }

    /// Duo, then every agent in tree order.
    fn agent_names(&self) -> Vec<AgentName> {
        std::iter::once(self.org.duo.name.clone())
            .chain(self.org.agents().into_iter().map(|a| a.agent.name.clone()))
            .collect()
    }

    fn knows(&self, agent: &AgentName) -> bool {
        self.org.is_duo(agent) || self.org.find_agent(agent).is_some()
    }

    fn rt_mut(&mut self, agent: &AgentName) -> &mut AgentRt {
        let now = self.ports.clock.now();
        self.agents
            .entry(agent.clone())
            .or_insert_with(|| AgentRt::stopped(now))
    }

    fn state_of(&self, agent: &AgentName) -> AgentState {
        self.agents
            .get(agent)
            .map_or(AgentState::Stopped, |rt| rt.status.state)
    }

    /// Each agent's row problem, from the cached directory statuses (D26, D27).
    fn problems(&self) -> BTreeMap<AgentName, String> {
        self.agent_names()
            .into_iter()
            .filter_map(|name| {
                let r = resolve(&self.org, &name).ok()?;
                let dir = r.directory.as_deref().and_then(|d| {
                    let path = expand_home(d, &self.cfg.home);
                    self.dirs.as_ref()?.get(&path).copied()
                });
                agent_problem(&r, &self.cfg.home, dir).map(|p| (name, p))
            })
            .collect()
    }

    /// Moves `agent` by `trigger`, saves its session row (stopped deletes it unless marked) and reports the change.
    /// Returns whether it moved.
    fn change(
        &mut self,
        agent: &AgentName,
        trigger: &Trigger,
        error: Option<String>,
        out: &mut Vec<Event>,
    ) -> bool {
        self.change_with(agent, trigger, error, false, None, out)
    }

    /// [`Engine::change`], marking the new state as read from the screen (`~`) when
    /// `from_screen`, and keeping `waiting_on` when the new state is waiting (P2-D23).
    fn change_with(
        &mut self,
        agent: &AgentName,
        trigger: &Trigger,
        error: Option<String>,
        from_screen: bool,
        waiting_on: Option<WaitingOn>,
        out: &mut Vec<Event>,
    ) -> bool {
        let now = self.ports.clock.now();
        let rt = self.rt_mut(agent);
        let Some(to) = transition(rt.status.state, trigger) else {
            return false;
        };
        let before = rt.status.clone();
        if before.state.is_running() != to.is_running() {
            // Whether a session runs in a worktree may have changed (P2-D6).
            self.worktrees_stale = true;
        }
        let rt = self.rt_mut(agent);
        rt.status = Status {
            state: to,
            quiet: false,
            quiet_since: None,
            from_screen,
            since: now,
            error,
            waiting_on: waiting_on.filter(|_| to == AgentState::Waiting),
        };
        if to != AgentState::Waiting {
            rt.waiting_prompt = None;
        }
        if to != AgentState::Working {
            rt.goal.turn_left();
        }
        // What the restart did to the agent is said until it is launched again or starts a turn.
        let note_cleared = (matches!(trigger, Trigger::Launch) || to == AgentState::Working)
            && rt.restore_note.take().is_some();
        if to == AgentState::Stopped {
            // A stopped agent has no session: its token must match no hook.
            rt.token = None;
        }
        let status = rt.status.clone();
        // UI §4.8: an agent that stopped (or errored) settles the replace's wait.
        if !to.is_running() {
            let mut done = false;
            if let Some(pending) = self.replace.as_mut() {
                pending.waiting.remove(agent);
                done = pending.waiting.is_empty();
            }
            if done {
                self.replace_ready = true;
            }
        }
        out.push(Event::AgentStatusChanged {
            agent: agent.clone(),
            status,
        });
        if !to.is_running() {
            self.goal_session_over(agent, out);
        }
        if note_cleared || self.rt_mut(agent).goal.row.is_some() {
            self.refresh_notice(agent, out);
        }
        self.alert_after(agent, &before, out);
        self.usage_changed(agent, before.state, to, out);
        self.review_status_changed(agent, before.state, to);
        // P2-D11: leaving rest ends a delivery's wait; a stopped agent runs in no worktree.
        let mut ended = None;
        self.update_run(agent, out, |rt| {
            if !to.is_at_rest() {
                ended = rt.delivery.take().and_then(|d| d.message);
            }
            // A marked agent keeps its worktree: it is about to be resumed there (TD §5.7).
            if to == AgentState::Stopped && rt.interrupted_from.is_none() {
                rt.worktree = None;
            }
        });
        if let Some(id) = ended {
            self.delivery_left_rest(agent, id, to, out);
        }
        // P3-D23: a turn end, stop or error answers the waits on it.
        self.end_waits(agent, before.state, to, out);
        if to == AgentState::Stopped && self.rt_mut(agent).interrupted_from.is_none() {
            self.delete_row(agent, out);
        } else {
            self.save_row(agent, out);
        }
        // TD §5.3: an agent's worktrees are checked when it finishes.
        if to == AgentState::Finished {
            self.check_worktrees(Some(agent), out);
        }
        // TD §6.3: at rest, a waiting message may go in.
        if to.is_at_rest() {
            self.deliver_next(agent, out);
        }
        // TD §5.9: a goal held while the agent waited on you.
        if before.state == AgentState::Waiting && to == AgentState::Working {
            self.deliver_goal(agent, out);
        }
        true
    }

    /// Applies `f` to `agent`'s runtime state, then publishes `AgentRunChanged`
    /// when its launched CLI, worktree or pending delivery changed.
    fn update_run(
        &mut self,
        agent: &AgentName,
        out: &mut Vec<Event>,
        f: impl FnOnce(&mut AgentRt),
    ) {
        let rt = self.rt_mut(agent);
        let before = (rt.worktree.clone(), rt.is_pending(), rt.cli);
        f(rt);
        let after = (rt.worktree.clone(), rt.is_pending(), rt.cli);
        if after.0 != before.0 {
            self.worktrees_stale = true;
        }
        if after != before {
            let (worktree, delivery_pending, cli) = after;
            out.push(Event::AgentRunChanged {
                agent: agent.clone(),
                cli,
                worktree,
                delivery_pending,
            });
        }
    }

    /// Deletes `agent`'s session row (stopped, Task 12); a failure is reported, not fatal.
    fn delete_row(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        if let Err(e) = self.ports.store.delete_session(agent) {
            out.push(Event::CommandRejected {
                reason: format!("couldn't save state: {e}"),
            });
        }
    }

    /// Records the current org as the last good one (D10); a failure is reported, not fatal.
    fn mark_last_good(&mut self, out: &mut Vec<Event>) {
        if let Err(e) = self.ports.store.mark_last_good(&self.org) {
            out.push(Event::CommandRejected {
                reason: format!("couldn't save org.last-good.toml: {e}"),
            });
        }
    }

    /// Saves `agent`'s session row; a failure is reported, not fatal.
    fn save_row(&mut self, agent: &AgentName, out: &mut Vec<Event>) {
        let rt = self.rt_mut(agent);
        let row = SessionRow {
            agent: agent.clone(),
            token: rt.token.clone(),
            window: rt.window.clone(),
            status: rt.status.clone(),
            last_reply: rt.last_reply.clone(),
            task_at_launch: rt.task_at_launch,
            saw_end_hook: rt.saw_end_hook,
            last_task: rt.last_task.clone(),
            worktree: rt.worktree.clone(),
            launched_as_duo: rt.launched_as_duo,
            cli_session_id: rt.cli_session_id.clone(),
            interrupted_from: rt.interrupted_from,
            cli: rt.cli,
        };
        if let Err(e) = self.ports.store.save_session(&row) {
            out.push(Event::CommandRejected {
                reason: format!("couldn't save state: {e}"),
            });
        }
    }
}

/// A refusal with `reason`.
fn reject(reason: impl Into<String>) -> Vec<Event> {
    vec![Event::CommandRejected {
        reason: reason.into(),
    }]
}
