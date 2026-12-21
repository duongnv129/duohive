//! The resume picker's keys and the engine's two answers (UI §4.13).

use crossterm::event::{KeyCode, KeyEvent};
use duohive_core::command::Command;
use duohive_core::inherit::resolve;
use duohive_core::names::AgentName;
use duohive_core::session_catalog::SessionInfo;
use duohive_core::status::AgentState;
use duohive_core::usage::Feature;

use super::{Action, UiEffect, confirm};
use crate::forms::{ResumePicker, age_text, clean};
use crate::keymap::ActionId;
use crate::model::{Dialog, UiModel};

/// What a session with no title is called.
pub(crate) const UNTITLED: &str = "(untitled)";
/// Shown where an agent has no directory of its own.
const NO_DIR: &str = "its directory";

/// The title as the screen shows it.
pub(crate) fn title_of(s: &SessionInfo) -> String {
    let t = clean(&s.title);
    if t.is_empty() { UNTITLED.to_owned() } else { t }
}

/// The note on `s` for a stopped agent: how to bring it up, with Give work's key when it is bound.
pub(super) fn stopped_note(m: &UiModel) -> String {
    match m.keymap.key(ActionId::GiveWork).label() {
        key if key.is_empty() => "already stopped · enter start".to_owned(),
        key => format!("already stopped · enter start · {key} give work"),
    }
}

/// Whether `enter` on the selected row brings an agent up: a stopped or errored agent, or Duo.
pub(super) fn brings_up(m: &UiModel) -> bool {
    super::agent_of(m, &m.selected).is_some_and(|a| !m.view(&a).status.state.is_running())
}

/// `enter` or `r` on a stopped or errored agent (UI §4.13): list its past sessions, and the
/// answer opens the picker (or starts a new session at once when there are none); Duo has no
/// sessions to pick from and starts at once. A running agent says to stop it first; a team
/// and a role do nothing.
pub(super) fn start_or_resume(m: &mut UiModel) -> Vec<UiEffect> {
    let Some(agent) = super::agent_of(m, &m.selected) else {
        return Vec::new();
    };
    if m.view(&agent).status.state.is_running() {
        // The hint is the live Stop key; unbound, there is none to show.
        m.footer_note = Some(match m.keymap.key(ActionId::StartStop).label() {
            key if key.is_empty() => format!("{agent} is running · stop it first"),
            key => format!("{agent} is running · stop it first ({key})"),
        });
        return Vec::new();
    }
    if m.org.is_duo(&agent) {
        return vec![UiEffect::Send(Command::StartAgent { agent })];
    }
    // No in-flight flag: a rejected command gets no answer, and the key must never lock out.
    m.footer_note = Some(m.reading_note(&agent));
    vec![UiEffect::Send(Command::ListSessions { agent })]
}

/// A key in the picker: everything printable goes to the search box.
pub(super) fn map_key(k: KeyEvent) -> Option<Action> {
    Some(match k.code {
        KeyCode::Esc => Action::Esc,
        KeyCode::Enter => Action::DialogEnter,
        KeyCode::Up => Action::Up,
        KeyCode::Down => Action::Down,
        KeyCode::PageUp => Action::PageUp,
        KeyCode::PageDown => Action::PageDown,
        KeyCode::Backspace => Action::Backspace,
        KeyCode::Char(c) => Action::Char(c),
        _ => return None,
    })
}

/// An action in the open picker.
pub(super) fn action(m: &mut UiModel, mut p: Box<ResumePicker>, a: Action) -> Vec<UiEffect> {
    match a {
        Action::Esc if !p.search.is_empty() => p.clear_search(),
        Action::Esc => return Vec::new(),
        Action::Up => p.step(false),
        Action::Down => p.step(true),
        Action::PageUp => p.page(false),
        Action::PageDown => p.page(true),
        Action::Char(c) => p.type_char(c),
        Action::Backspace => p.backspace(),
        Action::DialogEnter => return enter(m, p),
        _ => {}
    }
    m.dialog = Some(Dialog::Resume(p));
    Vec::new()
}

/// `enter` on the highlighted row: start a new session on `＋ New session`; on a session,
/// resume it, ask first, or say who has it.
fn enter(m: &mut UiModel, mut p: Box<ResumePicker>) -> Vec<UiEffect> {
    if p.on_new() {
        return vec![UiEffect::Send(Command::StartAgent { agent: p.agent })];
    }
    let Some(s) = p.selected().cloned() else {
        m.dialog = Some(Dialog::Resume(p));
        return Vec::new();
    };
    let on_yes = Command::ResumeSession {
        agent: p.agent.clone(),
        session_id: s.id.clone(),
    };
    if let Some(holder) = &s.in_use_by {
        m.footer_note = Some(format!("{holder} is using this session"));
        m.dialog = Some(Dialog::Resume(p));
        return Vec::new();
    }
    if !p.needs_confirm(&s, m.now.0) {
        return vec![UiEffect::Send(on_yes)];
    }
    let ago = age_text(m.now.0.saturating_sub(s.updated_ms));
    let line = format!(
        "Resume \"{}\"? It was active {ago} and may still be open in another terminal.",
        title_of(&s)
    );
    p.confirm = Some(p.cursor);
    let Dialog::Confirm(mut c) = confirm("Resume session?", vec![line], "Resume", on_yes) else {
        return Vec::new();
    };
    c.back_resume = Some(p);
    m.dialog = Some(Dialog::Confirm(c));
    Vec::new()
}

impl UiModel {
    /// The engine listed `agent`'s sessions: open the picker, unless a dialog or a menu is
    /// up (the answer is dropped; focus is never stolen) or the agent is gone.
    pub(crate) fn sessions_listed(&mut self, agent: &AgentName, sessions: Vec<SessionInfo>) {
        // The answer is in: "reading…" has done its job, whether or not the picker opens.
        if self.footer_note.as_deref() == Some(self.reading_note(agent).as_str()) {
            self.footer_note = None;
        }
        if !self.can_answer(agent) {
            return;
        }
        // Nothing to pick from: the agent starts a new session at once.
        if sessions.is_empty() {
            self.start_queued.insert(agent.clone());
            self.outbox.push(Command::StartAgent {
                agent: agent.clone(),
            });
            return;
        }
        self.open_picker(agent, sessions);
    }

    /// Whether an engine answer about `agent`'s sessions may act: the agent exists and is
    /// stopped or errored with no start already queued, and no dialog, menu or wizard is
    /// up and you are not typing into an agent (a late answer never steals focus or starts an agent behind your back).
    fn can_answer(&self, agent: &AgentName) -> bool {
        let known = self.org.is_duo(agent) || self.org.find_agent(agent).is_some();
        known
            && self.dialog.is_none()
            && self.wizard.is_none()
            && self.menu.is_none()
            && !self.typing()
            && !self.start_queued.contains(agent)
            && matches!(
                self.view(agent).status.state,
                AgentState::Stopped | AgentState::Errored
            )
    }

    /// Opens the picker for `agent` over `sessions`, on `＋ New session`.
    fn open_picker(&mut self, agent: &AgentName, sessions: Vec<SessionInfo>) {
        let resolved = resolve(&self.org, agent).ok();
        let cli = resolved.as_ref().map_or(self.org.defaults.cli, |r| r.cli);
        let dir = resolved
            .and_then(|r| r.directory)
            .map_or_else(|| NO_DIR.to_owned(), |d| clean(&d));
        let picker = ResumePicker::new(agent.clone(), cli.display().to_owned(), dir, sessions);
        self.dialog = Some(Dialog::Resume(Box::new(picker)));
        self.outbox
            .push(Command::Count(Feature::ScreenResumePicker));
    }

    /// The footer note while `agent`'s CLI is read: `reading Claude Code's sessions…`.
    pub(crate) fn reading_note(&self, agent: &AgentName) -> String {
        let cli = resolve(&self.org, agent)
            .map_or(self.org.defaults.cli, |r| r.cli)
            .display();
        format!("reading {cli}'s sessions…")
    }

    /// The sessions couldn't be listed: a note in `status.error`, the agent unchanged.
    pub(crate) fn sessions_failed(&mut self, agent: &AgentName, reason: &str) {
        let cli = resolve(&self.org, agent)
            .map_or(self.org.defaults.cli, |r| r.cli)
            .display();
        let note = format!("Couldn't read {cli}'s sessions: {}", clean(reason));
        self.footer_note = Some(note.clone());
        self.error_note = Some(note);
        // A broken session store must not stop you starting the agent: the picker still
        // opens, with `＋ New session` only.
        if self.can_answer(agent) {
            self.open_picker(agent, Vec::new());
        }
    }
}
