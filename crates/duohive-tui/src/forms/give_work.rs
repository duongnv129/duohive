//! The Give work dialog (UI §4.5, P2-D11, P2-D20, P3-D28, P3-D29): a task box, and for a
//! stopped or errored agent where the fresh session runs. A finished or idle agent takes it as
//! its next turn; a busy one gets it as a message instead; one still taking the last task
//! can't be given work yet. A role's variant gives it to a free agent, or proposes a new one.

use std::path::Path;

use duohive_core::command::Command;
use duohive_core::event::AgentView;
use duohive_core::inherit::{expand_home, resolve};
use duohive_core::names::AgentName;
use duohive_core::org::{NodeKey, Org, RoleKey};
use duohive_core::status::AgentState;
use duohive_core::time::Millis;
use duohive_core::validate::{DirProbe, DirStatus};
use duohive_core::worktree::{RunIn, TaskId};

use ratatui::layout::{Position, Rect};

use crate::input::Action;
use crate::render::task_area;
use crate::text_editor::{DISCARD_QUESTION, TextEditor};

/// The keys while the work can't be given.
const HINT_CLOSE: &str = "esc close";
/// `esc` on a task that was waiting to be given again.
const HINT_KEEP: &str = "esc keep for later";

/// What the agent's state, or the role's free agents, let the dialog do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Stopped or errored: a fresh session, run in the directory or a new worktree.
    Fresh,
    /// Finished or idle: the next turn of the session, where it already runs.
    NextTurn {
        /// The worktree it runs in, if any.
        worktree: Option<TaskId>,
    },
    /// Starting, working or waiting: Give work is disabled; the task can go as a message.
    Busy,
    /// At rest, but still taking the last task (P2-D11).
    Pending,
    /// A role with a free agent: `free[pick]` takes the task (P3-D28).
    Role {
        /// The role.
        role: RoleKey,
        /// Its free agents, at rest longest first.
        free: Vec<AgentName>,
        /// All its agents.
        total: usize,
        /// The one in `Goes to`.
        pick: usize,
    },
    /// A role with no free agent: `enter` proposes one (P3-D3).
    RoleNoneFree {
        /// The role.
        role: RoleKey,
        /// All its agents.
        total: usize,
    },
}

/// What has the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiveFocus {
    /// The task box.
    Task,
    /// A role's `Goes to`.
    Pick,
    /// The Run choice.
    Run,
    /// The button that gives the work, or sends it as a message.
    Give,
    /// Cancel.
    Cancel,
}

/// What a key did to the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GiveOutcome {
    /// Keep it open.
    Continue,
    /// Close it.
    Close,
    /// Close it, and put its held task back among those waiting.
    Keep,
    /// Give the work, and close.
    Send(Box<Command>),
    /// Give the work, and stay open for the engine's answer (a role's, P3-D28).
    Wait(Box<Command>),
}

/// An agent the dialog gives work to: what its title and Run row need.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    agent: AgentName,
    state: AgentState,
    since: Millis,
    worktree: Option<TaskId>,
    dir: Option<String>,
    default_worktree: bool,
    worktree_blocked: Option<String>,
}

impl Target {
    fn new(
        org: &Org,
        agent: &AgentName,
        view: &AgentView,
        dirs: &dyn DirProbe,
        home: &Path,
    ) -> Self {
        let resolved = resolve(org, agent).ok();
        let dir = resolved.as_ref().and_then(|r| r.directory.clone());
        let default_worktree = resolved.is_some_and(|r| r.worktree);
        let worktree_blocked = match &dir {
            Some(d) if dirs.probe(&expand_home(d, home)) == DirStatus::GitRepo => None,
            Some(d) => Some(format!("new worktree needs a git repo; {d} isn't one")),
            None => Some("new worktree needs a git repo; no directory is set".to_owned()),
        };
        Self {
            agent: agent.clone(),
            state: view.status.state,
            since: view.status.since,
            worktree: view.worktree.clone(),
            dir,
            default_worktree,
            worktree_blocked,
        }
    }

    /// Where a role with no free agent points: nobody (Duo's name stands in).
    fn nobody(org: &Org) -> Self {
        Self {
            agent: org.duo.name.clone(),
            state: AgentState::Stopped,
            since: Millis(0),
            worktree: None,
            dir: None,
            default_worktree: false,
            worktree_blocked: None,
        }
    }

    /// The Run choice preset from the agent's default, where a worktree can be made.
    fn preset(&self) -> RunIn {
        if self.default_worktree && self.worktree_blocked.is_none() {
            RunIn::NewWorktree
        } else {
            RunIn::Directory
        }
    }
}

/// An open Give work dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GiveWork {
    /// Who the work goes to: a role's pick; Duo's name stands in while none is free.
    pub agent: AgentName,
    /// Its state, for the title and a role's `Goes to`.
    pub state: AgentState,
    /// When that state began.
    pub since: Millis,
    /// What the state allows.
    pub variant: Variant,
    /// The task.
    pub task: TextEditor,
    /// The screen the dialog is drawn on; set before each event.
    pub screen: Rect,
    /// Where a fresh session runs.
    pub run: RunIn,
    /// What has the keys.
    pub focus: GiveFocus,
    /// The agent's directory, as configured.
    pub dir: Option<String>,
    /// The agent's own worktree default.
    pub default_worktree: bool,
    /// Why `new worktree` can't be chosen, when it can't.
    pub worktree_blocked: Option<String>,
    /// A line under the task box (the task wasn't taken).
    pub note: Option<String>,
    /// A role's task is with the engine; giving it again waits for its answer.
    pub sent: bool,
    /// Asking whether to drop the task; only the answer does anything then.
    pub asking: bool,
    /// Why its task came back, when it was waiting to be given again: `esc` then puts it
    /// back, so you can reach the agent without losing it.
    pub held: Option<String>,
    /// A role's path, `Payments › Backend` or `Generalist`.
    path: String,
    /// A role's free agents, in `Variant::Role`'s order.
    targets: Vec<Target>,
}

impl GiveWork {
    /// The dialog for `agent`, with `task` already in the box.
    pub fn new(
        org: &Org,
        agent: &AgentName,
        view: &AgentView,
        task: &str,
        dirs: &dyn DirProbe,
        home: &Path,
    ) -> Self {
        let t = Target::new(org, agent, view, dirs, home);
        Self::with(&t, variant_of(view), task, String::new(), Vec::new())
    }

    /// The dialog for `role`, whose agents in tree order are `members`. Its free agents
    /// (stopped, finished or idle, not still taking a task) are offered at rest longest
    /// first, ties in tree order (P3-D28).
    pub fn for_role(
        org: &Org,
        role: &RoleKey,
        members: &[(AgentName, AgentView)],
        task: &str,
        dirs: &dyn DirProbe,
        home: &Path,
    ) -> Self {
        let mut free: Vec<&(AgentName, AgentView)> =
            members.iter().filter(|(_, v)| is_free(v)).collect();
        // Stable, so equal times keep tree order.
        free.sort_by_key(|(_, v)| v.status.since);
        let targets: Vec<Target> = free
            .iter()
            .map(|(a, v)| Target::new(org, a, v, dirs, home))
            .collect();
        let total = members.len();
        let variant = if targets.is_empty() {
            Variant::RoleNoneFree {
                role: role.clone(),
                total,
            }
        } else {
            Variant::Role {
                role: role.clone(),
                free: targets.iter().map(|t| t.agent.clone()).collect(),
                total,
                pick: 0,
            }
        };
        let first = targets
            .first()
            .cloned()
            .unwrap_or_else(|| Target::nobody(org));
        let path = org.breadcrumb(&NodeKey::Role(role.clone()));
        Self::with(&first, variant, task, path, targets)
    }

    fn with(t: &Target, variant: Variant, task: &str, path: String, targets: Vec<Target>) -> Self {
        Self {
            agent: t.agent.clone(),
            state: t.state,
            since: t.since,
            variant,
            task: TextEditor::new(task),
            screen: Rect::default(),
            run: t.preset(),
            focus: GiveFocus::Task,
            dir: t.dir.clone(),
            default_worktree: t.default_worktree,
            worktree_blocked: t.worktree_blocked.clone(),
            note: None,
            sent: false,
            asking: false,
            held: None,
            path,
            targets,
        }
    }

    /// The role the dialog gives work to, if it is a role's.
    pub fn role(&self) -> Option<&RoleKey> {
        match &self.variant {
            Variant::Role { role, .. } | Variant::RoleNoneFree { role, .. } => Some(role),
            _ => None,
        }
    }

    /// The worktree a role's finished or idle pick runs in.
    pub fn pick_worktree(&self) -> Option<&TaskId> {
        match &self.variant {
            Variant::Role { pick, .. } => self.targets.get(*pick)?.worktree.as_ref(),
            _ => None,
        }
    }

    /// Keeps the run choice the work was last sent with, where it can still be chosen.
    pub fn set_run(&mut self, run: Option<RunIn>) {
        if let Some(run) = run
            && (run == RunIn::Directory || self.worktree_blocked.is_none())
        {
            self.run = run;
        }
    }

    /// Follows the agent: its state or pending delivery changed while the dialog was open.
    pub fn sync(&mut self, view: &AgentView) {
        self.state = view.status.state;
        self.since = view.status.since;
        self.variant = variant_of(view);
        self.keep_focus_valid();
    }

    /// Follows the role: `fresh` is the dialog rebuilt from its agents' states now. The
    /// task, note, focus and pick (while it is still free) carry over.
    pub fn follow_role(&mut self, mut fresh: GiveWork) {
        let was = match &self.variant {
            Variant::Role { free, pick, .. } => free.get(*pick).cloned(),
            _ => None,
        };
        let at = match (&was, &fresh.variant) {
            (Some(name), Variant::Role { free, .. }) => free.iter().position(|a| a == name),
            _ => None,
        };
        if let Some(i) = at {
            fresh.select(i);
            fresh.set_run(Some(self.run));
        }
        fresh.task = std::mem::take(&mut self.task);
        fresh.screen = self.screen;
        fresh.note = self.note.take();
        fresh.sent = self.sent;
        fresh.asking = self.asking;
        fresh.focus = self.focus;
        fresh.keep_focus_valid();
        *self = fresh;
    }

    /// The title in the top border.
    pub fn title(&self) -> String {
        match &self.variant {
            Variant::Role { total, .. } | Variant::RoleNoneFree { total, .. } => format!(
                "Give work · role {} ({} of {total} free)",
                self.path,
                self.targets.len()
            ),
            _ => format!(
                "Give work · {} · {} {}",
                self.agent,
                self.state.glyph(),
                self.state.word()
            ),
        }
    }

    /// Run is a choice for a fresh session: a stopped or errored agent, or such a pick
    /// (P3-D29).
    pub fn has_run_choice(&self) -> bool {
        match self.variant {
            Variant::Fresh => true,
            Variant::Role { .. } => {
                matches!(self.state, AgentState::Stopped | AgentState::Errored)
            }
            _ => false,
        }
    }

    /// The work can be given: the variant allows it, the task isn't empty, and a role's last
    /// task isn't still with the engine.
    pub fn can_give(&self) -> bool {
        self.takes_work() && !self.task.text().trim().is_empty()
    }

    /// Whether a task, once written, could go.
    fn takes_work(&self) -> bool {
        !self.sent && self.variant != Variant::Pending
    }

    /// The first button's label.
    pub fn give_label(&self) -> &'static str {
        match self.variant {
            Variant::Busy => "[ Send as message instead ]",
            Variant::RoleNoneFree { .. } => "[ Propose one ]",
            _ => "[ Give work ]",
        }
    }

    /// The keys beside the buttons.
    pub fn hint(&self) -> String {
        if !self.takes_work() {
            return if self.keeps() { HINT_KEEP } else { HINT_CLOSE }.to_owned();
        }
        let verb = match self.variant {
            Variant::Busy => "send as message",
            Variant::RoleNoneFree { .. } => "propose one",
            _ => "give",
        };
        let enter = if self.focus == GiveFocus::Task {
            "enter new line · "
        } else {
            ""
        };
        format!("{enter}tab next field · ctrl+s {verb}")
    }

    /// The footer: the question, or the hint and `esc`.
    pub fn footer(&self) -> String {
        if self.asking {
            DISCARD_QUESTION.to_owned()
        } else if self.takes_work() {
            let esc = if self.keeps() {
                HINT_KEEP
            } else {
                "esc cancel"
            };
            format!("{} · {esc}", self.hint())
        } else {
            self.hint()
        }
    }

    /// Applies a key.
    pub fn handle(&mut self, a: Action) -> GiveOutcome {
        if self.asking {
            match a {
                Action::Char('y') => return GiveOutcome::Close,
                Action::Char('n') | Action::Esc => self.asking = false,
                _ => {}
            }
            return GiveOutcome::Continue;
        }
        match (a, self.focus) {
            (Action::Esc, _) if self.keeps() => return GiveOutcome::Keep,
            (Action::Esc, _) | (Action::DialogEnter, GiveFocus::Cancel) => return self.leave(),
            (Action::Save, _) | (Action::DialogEnter, GiveFocus::Give) => return self.give(),
            (Action::Tab, _) => self.step_focus(true),
            (Action::BackTab, _) => self.step_focus(false),
            (_, GiveFocus::Task) => self.task_key(a),
            (Action::Up | Action::Down, GiveFocus::Pick) => self.step_pick(a == Action::Down),
            (Action::Up, _) => self.step_focus(false),
            (Action::Down | Action::DialogEnter, _) => self.step_focus(true),
            (_, GiveFocus::Run) => self.run_key(a),
            (Action::Left | Action::Right, GiveFocus::Give) => self.focus = GiveFocus::Cancel,
            (Action::Left | Action::Right, GiveFocus::Cancel) => self.focus = GiveFocus::Give,
            _ => {}
        }
        GiveOutcome::Continue
    }

    /// Whether `esc` puts the task back instead of asking to drop it.
    fn keeps(&self) -> bool {
        self.held.is_some() && !self.task.text().trim().is_empty()
    }

    /// `esc` and Cancel: a written task asks first, unless it is already with the engine.
    fn leave(&mut self) -> GiveOutcome {
        if self.sent || self.task.text().trim().is_empty() {
            return GiveOutcome::Close;
        }
        self.asking = true;
        GiveOutcome::Continue
    }

    /// How many `tab` presses take focus to `to`; none when it isn't a stop.
    pub fn tabs_to(&self, to: GiveFocus) -> usize {
        let stops = self.stops();
        let at = |f| stops.iter().position(|s| *s == f);
        match (at(self.focus), at(to)) {
            (Some(from), Some(to)) => (to + stops.len() - from) % stops.len(),
            _ => 0,
        }
    }

    /// Pastes into the task box.
    pub fn paste(&mut self, text: &str) {
        if self.focus == GiveFocus::Task && !self.asking {
            self.task.paste(text, task_area(self.screen, self));
        }
    }

    /// A press in the task focuses it and moves the cursor there; `false` anywhere else.
    pub fn click(&mut self, at: Position) -> bool {
        let area = task_area(self.screen, self);
        if self.asking || !area.contains(at) {
            return false;
        }
        if self.focus == GiveFocus::Task {
            self.task.click(at, area);
        } else {
            self.task.click_at_rest(at, area);
            self.focus = GiveFocus::Task;
        }
        true
    }

    /// Scrolls the task while the cursor is in it.
    pub fn wheel(&mut self, up: bool, lines: usize) {
        if !self.asking && self.focus == GiveFocus::Task {
            let area = task_area(self.screen, self);
            self.task.wheel(up, lines, area);
        }
    }

    fn give(&mut self) -> GiveOutcome {
        if !self.can_give() {
            return GiveOutcome::Continue;
        }
        let task = self.task.text().trim().to_owned();
        let cmd = match &self.variant {
            Variant::Fresh | Variant::NextTurn { .. } => {
                let run = match self.variant {
                    Variant::Fresh => self.run,
                    _ => RunIn::Directory,
                };
                return GiveOutcome::Send(Box::new(Command::GiveWork {
                    agent: self.agent.clone(),
                    task,
                    run,
                }));
            }
            Variant::Busy => {
                return GiveOutcome::Send(Box::new(Command::SendMessage {
                    to: self.agent.clone(),
                    text: task,
                }));
            }
            Variant::Pending => return GiveOutcome::Continue,
            Variant::Role {
                role, free, pick, ..
            } => Command::AssignToRole {
                role: role.clone(),
                task,
                pick: free.get(*pick).cloned(),
                run: self.has_run_choice().then_some(self.run),
            },
            Variant::RoleNoneFree { role, .. } => Command::AssignToRole {
                role: role.clone(),
                task,
                pick: None,
                run: None,
            },
        };
        self.sent = true;
        GiveOutcome::Wait(Box::new(cmd))
    }

    /// The focus stops, in `tab` order.
    fn stops(&self) -> Vec<GiveFocus> {
        let mut out = vec![GiveFocus::Task];
        if matches!(self.variant, Variant::Role { .. }) {
            out.push(GiveFocus::Pick);
        }
        if self.has_run_choice() {
            out.push(GiveFocus::Run);
        }
        out.extend([GiveFocus::Give, GiveFocus::Cancel]);
        out
    }

    fn step_focus(&mut self, forward: bool) {
        let stops = self.stops();
        let at = stops.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if forward {
            (at + 1) % stops.len()
        } else {
            (at + stops.len() - 1) % stops.len()
        };
        self.focus = stops.get(next).copied().unwrap_or(GiveFocus::Task);
    }

    /// A focus whose stop has gone moves to `Goes to` in a role's dialog, else the task.
    fn keep_focus_valid(&mut self) {
        let stops = self.stops();
        if !stops.contains(&self.focus) {
            self.focus = if stops.contains(&GiveFocus::Pick) {
                GiveFocus::Pick
            } else {
                GiveFocus::Task
            };
        }
    }

    /// `↓` the next free agent, `↑` the one before; both wrap.
    fn step_pick(&mut self, down: bool) {
        let Variant::Role { free, pick, .. } = &self.variant else {
            return;
        };
        let n = free.len();
        if n == 0 {
            return;
        }
        let next = if down {
            (pick + 1) % n
        } else {
            (pick + n - 1) % n
        };
        self.select(next);
        self.keep_focus_valid();
    }

    /// Points `Goes to` at the role's `i`th free agent; its Run row follows (P3-D29).
    fn select(&mut self, i: usize) {
        let Some(t) = self.targets.get(i).cloned() else {
            return;
        };
        if let Variant::Role { pick, .. } = &mut self.variant {
            *pick = i;
        }
        self.agent = t.agent.clone();
        self.state = t.state;
        self.since = t.since;
        self.run = t.preset();
        self.dir = t.dir;
        self.default_worktree = t.default_worktree;
        self.worktree_blocked = t.worktree_blocked;
    }

    /// A key in the task: `↓` on its last row moves on. Changing it drops the note about the
    /// last try.
    fn task_key(&mut self, a: Action) {
        let area = task_area(self.screen, self);
        if a == Action::Down && self.task.on_last_row(usize::from(area.width)) {
            self.step_focus(true);
            return;
        }
        let a = if a == Action::DialogEnter {
            Action::NewLine
        } else {
            a
        };
        let was = self.task.text().to_owned();
        self.task.handle(a, area);
        if self.task.text() != was {
            self.note = None;
        }
    }

    /// `space`, `←` and `→` switch the choice; `new worktree` only where there is a repo.
    fn run_key(&mut self, a: Action) {
        let to = match a {
            Action::Char(' ') => match self.run {
                RunIn::Directory => RunIn::NewWorktree,
                RunIn::NewWorktree => RunIn::Directory,
            },
            Action::Left => RunIn::NewWorktree,
            Action::Right => RunIn::Directory,
            _ => return,
        };
        if to == RunIn::Directory || self.worktree_blocked.is_none() {
            self.run = to;
        }
    }
}

/// Free for a task to a role (TD §5.4): stopped, finished or idle, not still taking a task.
/// A worktree being made is invisible here; the engine refuses then (P3-D28).
fn is_free(view: &AgentView) -> bool {
    matches!(
        view.status.state,
        AgentState::Stopped | AgentState::Finished | AgentState::Idle
    ) && !view.delivery_pending
}

fn variant_of(view: &AgentView) -> Variant {
    match view.status.state {
        AgentState::Stopped | AgentState::Errored => Variant::Fresh,
        AgentState::Finished | AgentState::Idle if view.delivery_pending => Variant::Pending,
        AgentState::Finished | AgentState::Idle => Variant::NextTurn {
            worktree: view.worktree.clone(),
        },
        AgentState::Starting | AgentState::Working | AgentState::Waiting => Variant::Busy,
    }
}
