//! Keys for the main screen's panes: focus, folding and Needs you (UI §4.11, P2-D9).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::command::Command;
use duohive_core::names::AgentName;
use duohive_core::org::{NodeKey, RoleKey};
use duohive_core::usage::Feature;

use super::{Action, UiEffect, bind_action};
use crate::focus::{AgentMode, Pane};
use crate::keymap::{Context, Keymap};
use crate::model::UiModel;
use crate::render::chat_extra_limit;
use crate::tree::tree_rows;

/// The action for a key in a pane other than the chat (which types).
pub(super) fn pane_key(km: &Keymap, pane: Pane, k: &KeyEvent) -> Option<Action> {
    let context = match pane {
        Pane::Org => Context::OrgPane,
        Pane::NeedsYou => Context::NeedsYou,
        Pane::Agent => Context::AgentPane,
        Pane::Chat => return None,
    };
    // Fixed navigation is the plain keys; `alt+up` is a binding or nothing.
    let plain = !k
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    let fixed = match (pane, k.code) {
        _ if !plain => None,
        (Pane::Org, KeyCode::Left) => Some(Action::Left),
        (Pane::Org, KeyCode::Right) => Some(Action::Right),
        (Pane::Org | Pane::NeedsYou | Pane::Agent, KeyCode::Up) => Some(Action::Up),
        (Pane::Org | Pane::NeedsYou | Pane::Agent, KeyCode::Down) => Some(Action::Down),
        (Pane::Org | Pane::NeedsYou | Pane::Agent, KeyCode::Enter) => Some(Action::Enter),
        // Typing mode is mapped before this (it takes every key).
        (Pane::Agent, KeyCode::PageUp) => Some(Action::PageUp),
        (Pane::Agent, KeyCode::PageDown) => Some(Action::PageDown),
        _ => None,
    };
    fixed.or_else(|| bind_action(km, context, *k))
}

/// `tab` and `shift+tab` between panes; the agent pane always starts in Selected mode.
pub(super) fn move_focus(m: &mut UiModel, forward: bool) {
    m.focus.pane = if forward {
        m.focus.next(m.settings.show_chat)
    } else {
        m.focus.prev(m.settings.show_chat)
    };
    m.focus.agent_mode = AgentMode::Selected;
}

/// `z`: zoom the selected agent, focusing its pane in Selected mode, or restore; a team
/// or role says what `z` does instead (P2-D15).
pub(super) fn toggle_zoom(m: &mut UiModel) {
    if m.zoomed_agent().is_some() {
        restore_zoom(m);
    } else if m.selected_agent().is_some() {
        m.zoomed = true;
        m.zoom_from = m.focus.pane;
        m.focus.pane = Pane::Agent;
        m.focus.agent_mode = AgentMode::Selected;
    } else {
        m.footer_note = Some("z zooms an agent".to_owned());
    }
}

/// `z` or `esc` while zoomed: the panes come back, focus on the pane zoom started from.
pub(super) fn restore_zoom(m: &mut UiModel) {
    m.zoomed = false;
    m.focus.pane = m.zoom_from;
    m.focus.agent_mode = AgentMode::Selected;
}

/// `esc` in a main pane goes back one level: to the org pane, the chat keeping its draft
/// (UI §4.11). In the org pane it does nothing; it never quits.
pub(super) fn back_to_org(m: &mut UiModel) {
    m.focus.pane = Pane::Org;
    m.focus.agent_mode = AgentMode::Selected;
}

/// `c`: shows or hides the chat and saves the choice. Hiding it from the chat moves focus
/// to the org pane; showing it again brings back its history and draft (UI §3).
pub(super) fn toggle_chat(m: &mut UiModel) -> Vec<UiEffect> {
    m.settings.show_chat = !m.settings.show_chat;
    let feature = if m.settings.show_chat {
        Feature::PaneChatShown
    } else {
        Feature::PaneChatHidden
    };
    if !m.settings.show_chat && m.focus.pane == Pane::Chat {
        back_to_org(m);
    }
    vec![
        UiEffect::Send(Command::UpdateSettings(m.settings.clone())),
        UiEffect::Send(Command::Count(feature)),
    ]
}

/// `ctrl+↑` / `ctrl+↓`: between UI §3's size and the size that leaves the agent pane 6
/// rows (P2-D3).
pub(super) fn resize_chat(m: &mut UiModel, grow: bool) {
    let step = if grow { 1 } else { -1 };
    let max = chat_extra_limit(m);
    m.chat_rows_extra = m.chat_rows_extra.saturating_add(step).clamp(0, max.max(0));
}

/// `←` folds an unfolded team or role; from a folded one or from an agent it moves to the
/// parent (UI §4.1.5).
pub(super) fn fold(m: &mut UiModel) {
    match &m.selected {
        NodeKey::Team(_) | NodeKey::Role(_) if !m.folded.contains(&m.selected) => {
            m.folded.insert(m.selected.clone());
        }
        NodeKey::Duo => {}
        key => {
            if let Some(parent) = parent_of(m, key) {
                m.selected = parent;
            }
        }
    }
}

/// `→` unfolds a folded team or role; on an unfolded one it moves to the first child.
pub(super) fn unfold(m: &mut UiModel) {
    if !matches!(m.selected, NodeKey::Team(_) | NodeKey::Role(_)) {
        return;
    }
    if m.folded.remove(&m.selected) {
        return;
    }
    let rows = tree_rows(m, false, false, m.now);
    let at = rows
        .iter()
        .position(|r| r.key.as_ref() == Some(&m.selected));
    let next = at.and_then(|i| rows[i + 1..].iter().find_map(|r| r.key.clone()));
    let child = match (&m.selected, next) {
        (NodeKey::Team(team), Some(NodeKey::Role(role))) if role.team.as_ref() == Some(team) => {
            Some(NodeKey::Role(role))
        }
        (NodeKey::Role(_), Some(agent @ NodeKey::Agent(_))) => Some(agent),
        _ => None,
    };
    if let Some(child) = child {
        m.selected = child;
    }
}

/// The node above `key` in the tree: an agent's role, a role's team, and Duo for a team or a
/// role directly under Duo.
fn parent_of(m: &UiModel, key: &NodeKey) -> Option<NodeKey> {
    match key {
        NodeKey::Agent(a) => m.org.find_agent(a).map(|loc| {
            NodeKey::Role(RoleKey {
                team: loc.team.map(|t| t.name.clone()),
                role: loc.role.name.clone(),
            })
        }),
        NodeKey::Role(RoleKey {
            team: Some(team), ..
        }) => Some(NodeKey::Team(team.clone())),
        NodeKey::Role(_) | NodeKey::Team(_) => Some(NodeKey::Duo),
        NodeKey::Duo => None,
    }
}

/// Folds `key` if it is unfolded, else unfolds it.
pub(super) fn toggle_fold(m: &mut UiModel, key: &NodeKey) {
    if !m.folded.remove(key) {
        m.folded.insert(key.clone());
    }
}

/// `enter` in the org pane: on an agent or Duo it focuses the agent pane and starts
/// Typing when the agent takes input (CT-D1, CT-D3); on a team or role it folds or
/// unfolds (P2-D9).
pub(super) fn enter(m: &mut UiModel) {
    match &m.selected {
        NodeKey::Team(_) | NodeKey::Role(_) => toggle_fold(m, &m.selected.clone()),
        NodeKey::Agent(_) | NodeKey::Duo => {
            m.focus.pane = Pane::Agent;
            m.focus.agent_mode = AgentMode::Selected;
            super::agent::request_typing(m, false);
        }
    }
}

/// `↑↓` in Needs you move its cursor within the list.
pub(super) fn needs_you_move(m: &mut UiModel, down: bool) {
    let last = m.needs_you.len().saturating_sub(1);
    let at = m.focus.needs_you_cursor;
    m.focus.needs_you_cursor = if down {
        (at + 1).min(last)
    } else {
        at.saturating_sub(1)
    };
}

/// An action in the Needs you list: `↑↓` move, `enter` goes to the agent and starts
/// Typing when it takes input (CT-D1), or focuses the card.
pub(super) fn needs_you_action(m: &mut UiModel, a: Action) -> Vec<UiEffect> {
    match a {
        Action::Up | Action::Down => needs_you_move(m, a == Action::Down),
        Action::Enter => {
            let on_card = m
                .needs_you
                .get(m.focus.needs_you_cursor)
                .is_some_and(|i| i.card.is_some());
            let Some(agent) = needs_you_enter(m) else {
                return Vec::new();
            };
            // A stopped or errored agent is brought up from where `enter` was pressed.
            if !on_card && super::resume::brings_up(m) {
                m.focus.pane = Pane::NeedsYou;
                return super::resume::start_or_resume(m);
            }
            // A card's row goes to the card; it never starts Typing.
            if !on_card {
                super::agent::request_typing(m, false);
            }
            return vec![UiEffect::Send(Command::ViewAgent { agent })];
        }
        _ => {}
    }
    Vec::new()
}

/// `enter` in Needs you: selects the agent under the cursor, unfolds its team and role,
/// and focuses the agent pane in Selected mode; on a card row, opens that card's dialog
/// and changes nothing else (UI §4.1.3, §4.6).
pub(super) fn needs_you_enter(m: &mut UiModel) -> Option<AgentName> {
    let item = m.needs_you.get(m.focus.needs_you_cursor)?;
    if let Some(card) = item.card {
        crate::card_dialog::open(m, card);
        return None;
    }
    let agent = item.agent.clone();
    m.reveal_agent(&agent).then_some(agent)
}
