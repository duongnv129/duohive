//! The agent pane's keys: Selected and Typing modes, and scrolling back (UI §4.1.2,
//! P2-D9, P2-D12, P2-D25).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::command::Command;
use duohive_core::status::AgentState;

use super::{Action, UiEffect, agent_of};
use crate::focus::{AgentMode, Pane};
use crate::keys_out::key_to_input;
use crate::model::UiModel;

/// In Typing mode every key goes to the agent, except `ctrl+q`, which leaves.
pub(super) fn typing_key(k: KeyEvent) -> Action {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl && matches!(k.code, KeyCode::Char('q' | 'Q')) {
        Action::StopTyping
    } else {
        Action::Type(k)
    }
}

/// An action while the agent pane has focus.
pub(super) fn agent_action(m: &mut UiModel, a: Action) -> Vec<UiEffect> {
    match a {
        Action::Type(k) => typed(m, k),
        Action::StopTyping => {
            m.focus.agent_mode = AgentMode::Selected;
            // The org pane takes focus with the agent still selected, so `↑` `↓` pick another;
            // zoomed, the org pane is not on screen and the agent pane keeps focus.
            if !m.zoomed {
                m.focus.pane = Pane::Org;
            }
            Vec::new()
        }
        Action::Enter if super::resume::brings_up(m) => super::resume::start_or_resume(m),
        Action::Enter => {
            start_typing(m);
            Vec::new()
        }
        Action::GiveWork => super::give_work::open(m),
        Action::Resume => super::resume::start_or_resume(m),
        Action::PageUp => vec![UiEffect::Scroll { up: true }],
        Action::PageDown => vec![UiEffect::Scroll { up: false }],
        _ => Vec::new(),
    }
}

/// A key while typing. Scrolled back in DuoHive's snapshot (P2-D25), `PgUp` / `PgDn`
/// page it, and any other key returns to live and goes to the agent; `ctrl+q` never gets
/// here, so leaving Typing keeps the snapshot.
fn typed(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    if m.scrolled {
        match k.code {
            KeyCode::PageUp => return vec![UiEffect::Scroll { up: true }],
            KeyCode::PageDown => return vec![UiEffect::Scroll { up: false }],
            _ => m.scrolled = false,
        }
    }
    key_to_input(k).map(UiEffect::Pane).into_iter().collect()
}

/// `enter`: Typing mode, back on the live terminal (P2-D12), once the agent's live
/// terminal shows; a running agent whose stream hasn't delivered a `Reset` yet gets a
/// note instead, and a stopped one nothing.
fn start_typing(m: &mut UiModel) {
    let Some(agent) = agent_of(m, &m.selected) else {
        return;
    };
    if m.live_agent.as_ref() == Some(&agent) {
        m.focus.agent_mode = AgentMode::Typing;
        m.scrolled = false;
    } else if m.view(&agent).status.state.is_running() {
        m.footer_note = Some(format!("{agent} isn't ready yet"));
    }
}

/// `enter` on an agent row, or a click in the agent pane, asks to type into the selected agent (CT-D3, CT-D4):
/// Typing starts now when its live terminal shows, and once it does when it doesn't yet.
/// A stopped or errored agent, a team and a role leave the mode as it is. `enter` returns
/// a scrolled-back pane to live; a click keeps the snapshot (`keep_scroll`).
pub(super) fn request_typing(m: &mut UiModel, keep_scroll: bool) {
    m.drop_typing_wanted();
    let Some(agent) = agent_of(m, &m.selected) else {
        return;
    };
    if !m.view(&agent).status.state.is_running() {
        return;
    }
    if m.live_agent.as_ref() == Some(&agent) {
        m.focus.agent_mode = AgentMode::Typing;
        m.scrolled &= keep_scroll;
    } else {
        m.footer_note = Some(UiModel::opening_note(&agent));
        m.typing_wanted = Some(agent);
    }
}

/// Focusing the agent pane on a finished agent marks it seen (UI §2.1).
pub(super) fn view_if_finished(m: &UiModel) -> Vec<UiEffect> {
    if m.focus.pane != Pane::Agent {
        return Vec::new();
    }
    match agent_of(m, &m.selected) {
        Some(agent) if m.view(&agent).status.state == AgentState::Finished => {
            vec![UiEffect::Send(Command::ViewAgent { agent })]
        }
        _ => Vec::new(),
    }
}
