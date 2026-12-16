//! `enter` brings a stopped or errored agent up and `s` only stops it (UI §4.1, §4.11, §4.13).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::command::Command;
use duohive_core::event::Event;
use duohive_core::names::AgentName;
use duohive_core::names::NodeName;
use duohive_core::org::NodeKey;
use duohive_core::status::AgentState;
use duohive_core::testkit::n;
use duohive_core::view::{PaneInput, PaneKey};

use super::{UiEffect, map_key, update};
use crate::fixtures::{mins, spec_model, status, view};
use crate::focus::{AgentMode, Pane};
use crate::keymap::{ActionId, parse_binding};
use crate::model::{Dialog, UiModel};

fn press(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    match map_key(m, k) {
        Some(a) => update(m, a),
        None => Vec::new(),
    }
}

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}

fn nn(s: &str) -> NodeName {
    NodeName::parse(s).unwrap()
}

/// pay-qa selected in the org pane, in `state`.
fn model(state: AgentState) -> (UiModel, AgentName) {
    let mut m = spec_model();
    let agent = n("pay-qa");
    m.agents
        .insert(agent.clone(), view(status(state, mins(30))));
    m.selected = NodeKey::Agent(agent.clone());
    m.focus.pane = Pane::Org;
    (m, agent)
}

fn list(agent: &AgentName) -> Vec<UiEffect> {
    vec![UiEffect::Send(Command::ListSessions {
        agent: agent.clone(),
    })]
}

fn duo_in(state: AgentState) -> UiModel {
    let mut m = spec_model();
    m.agents.insert(n("Duo"), view(status(state, mins(30))));
    m.selected = NodeKey::Duo;
    m.focus.pane = Pane::Org;
    m
}

#[test]
fn enter_on_a_stopped_agent_lists_sessions_and_keeps_focus() {
    let (mut m, agent) = model(AgentState::Stopped);
    assert_eq!(press(&mut m, key(KeyCode::Enter)), list(&agent));
    assert_eq!(m.focus.pane, Pane::Org);
    assert_eq!(
        m.footer_note.as_deref(),
        Some("reading Claude Code's sessions…")
    );
}

#[test]
fn enter_on_an_errored_agent_lists_sessions_and_does_not_stop_it() {
    let (mut m, agent) = model(AgentState::Errored);
    assert_eq!(press(&mut m, key(KeyCode::Enter)), list(&agent));
    assert_eq!(m.focus.pane, Pane::Org);
}

#[test]
fn enter_in_needs_you_on_an_errored_agent_lists_sessions_and_keeps_focus() {
    let (mut m, agent) = model(AgentState::Errored);
    m.needs_you = vec![duohive_core::event::NeedsYouItem {
        agent: agent.clone(),
        state: AgentState::Errored,
        quiet: false,
        since: m.now,
        excerpt: None,
        card: None,
    }];
    m.selected = NodeKey::Agent(n("auth-service"));
    m.focus.pane = Pane::NeedsYou;
    m.focus.needs_you_cursor = 0;
    assert_eq!(press(&mut m, key(KeyCode::Enter)), list(&agent));
    assert_eq!(m.focus.pane, Pane::NeedsYou);
    assert_eq!(m.selected, NodeKey::Agent(agent));
}

#[test]
fn enter_in_the_agent_pane_on_a_stopped_agent_lists_sessions() {
    let (mut m, agent) = model(AgentState::Stopped);
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Selected;
    assert_eq!(press(&mut m, key(KeyCode::Enter)), list(&agent));
    assert_eq!(m.focus.pane, Pane::Agent);
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
}

#[test]
fn enter_on_a_stopped_or_errored_duo_starts_without_listing() {
    for state in [AgentState::Stopped, AgentState::Errored] {
        let mut m = duo_in(state);
        assert_eq!(
            press(&mut m, key(KeyCode::Enter)),
            vec![UiEffect::Send(Command::StartAgent { agent: n("Duo") })]
        );
        assert_eq!(m.footer_note, None);
    }
}

#[test]
fn enter_on_a_running_duo_still_types() {
    let mut m = duo_in(AgentState::Idle);
    m.live_agent = Some(n("Duo"));
    assert_eq!(press(&mut m, key(KeyCode::Enter)), []);
    assert_eq!(m.focus.agent_mode, AgentMode::Typing);
}

#[test]
fn r_is_enter_on_a_stopped_agent_and_a_stopped_duo() {
    let (mut m, agent) = model(AgentState::Stopped);
    assert_eq!(press(&mut m, key(KeyCode::Char('r'))), list(&agent));
    let mut m = duo_in(AgentState::Stopped);
    assert_eq!(
        press(&mut m, key(KeyCode::Char('r'))),
        vec![UiEffect::Send(Command::StartAgent { agent: n("Duo") })]
    );
}

#[test]
fn enter_on_a_team_still_folds_it() {
    let mut m = spec_model();
    m.selected = NodeKey::Team(nn("Payments"));
    let folded = m.folded.contains(&m.selected);
    assert_eq!(press(&mut m, key(KeyCode::Enter)), []);
    assert_ne!(m.folded.contains(&m.selected), folded);
}

#[test]
fn typing_sends_enter_and_s_to_the_agent() {
    let mut m = spec_model();
    m.live_agent = Some(n("auth-service"));
    m.focus.pane = Pane::Agent;
    press(&mut m, key(KeyCode::Enter));
    assert_eq!(m.focus.agent_mode, AgentMode::Typing);
    assert_eq!(
        press(&mut m, key(KeyCode::Char('s'))),
        vec![UiEffect::Pane(PaneInput::Text("s".to_owned()))]
    );
    assert_eq!(
        press(&mut m, key(KeyCode::Enter)),
        vec![UiEffect::Pane(PaneInput::Key(PaneKey::Enter))]
    );
}

#[test]
fn s_on_a_stopped_agent_only_notes() {
    let (mut m, _) = model(AgentState::Stopped);
    assert_eq!(press(&mut m, key(KeyCode::Char('s'))), []);
    assert_eq!(
        m.footer_note.as_deref(),
        Some("already stopped · enter start · space give work")
    );
    assert_eq!(m.dialog, None);
}

#[test]
fn the_stopped_note_shows_give_work_as_bound() {
    let (mut m, _) = model(AgentState::Stopped);
    assert_eq!(
        m.keymap
            .rebind(ActionId::GiveWork, parse_binding("x").unwrap()),
        Ok(())
    );
    press(&mut m, key(KeyCode::Char('s')));
    assert_eq!(
        m.footer_note.as_deref(),
        Some("already stopped · enter start · x give work")
    );
}

#[test]
fn the_stopped_note_without_a_give_work_key_names_no_key() {
    let (mut m, _) = model(AgentState::Stopped);
    let moved = parse_binding("x").unwrap();
    assert_eq!(m.keymap.rebind(ActionId::GiveWork, moved), Ok(()));
    // Resume takes `space`, so resetting Give work leaves it unbound.
    let space = parse_binding("space").unwrap();
    assert_eq!(m.keymap.rebind(ActionId::Resume, space), Ok(()));
    m.keymap.reset(ActionId::GiveWork);
    assert_eq!(m.keymap.key(ActionId::GiveWork).label(), "");
    press(&mut m, key(KeyCode::Char('s')));
    assert_eq!(
        m.footer_note.as_deref(),
        Some("already stopped · enter start")
    );
}

#[test]
fn s_on_an_errored_agent_still_stops_and_on_a_running_one_still_asks() {
    let (mut m, agent) = model(AgentState::Errored);
    assert_eq!(
        press(&mut m, key(KeyCode::Char('s'))),
        vec![UiEffect::Send(Command::StopAgent { agent })]
    );
    let (mut m, _) = model(AgentState::Working);
    assert_eq!(press(&mut m, key(KeyCode::Char('s'))), []);
    assert!(matches!(m.dialog, Some(Dialog::Confirm(_))));
}

#[test]
fn s_on_a_team_says_s_stops_an_agent() {
    let mut m = spec_model();
    m.selected = NodeKey::Team(nn("Payments"));
    assert_eq!(press(&mut m, key(KeyCode::Char('s'))), []);
    assert_eq!(m.footer_note.as_deref(), Some("s stops an agent"));
}

#[test]
fn a_refused_listing_shows_its_reason_and_opens_nothing() {
    let (mut m, agent) = model(AgentState::Stopped);
    assert_eq!(press(&mut m, key(KeyCode::Enter)), list(&agent));
    m.apply(Event::CommandRejected {
        reason: "pay-qa is getting a worktree ready".to_owned(),
    });
    assert_eq!(
        m.footer_note.as_deref(),
        Some("pay-qa is getting a worktree ready")
    );
    assert_eq!(m.dialog, None);
    // Only the usage counter for the `enter` itself.
    assert_eq!(
        m.take_commands(),
        [Command::Count(duohive_core::usage::Feature::ActionRestart)]
    );
}
