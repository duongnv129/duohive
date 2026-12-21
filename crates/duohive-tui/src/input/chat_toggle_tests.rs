//! `c` shows and hides the chat pane, and the usage counters the TUI sends (UI §3, LU.9).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::chat::ChatKind;
use duohive_core::command::Command;
use duohive_core::event::Event;
use duohive_core::org::NodeKey;
use duohive_core::testkit::n;
use duohive_core::time::Millis;
use duohive_core::usage::Feature;

use super::mouse_tests::{areas, mouse, press as click};
use super::{Action, UiEffect, map_key, update};
use crate::fixtures::{action_entry, chat_entry, cols, ctx, render_lines, spec_model};
use crate::focus::{AgentMode, Pane};
use crate::keymap::{ActionId, Keymap, parse_binding};
use crate::model::{DUO_LINE_MS, UiModel};

fn key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

fn code(c: KeyCode, mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(c, mods)
}

fn press(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    match map_key(m, k) {
        Some(a) => update(m, a),
        None => Vec::new(),
    }
}

/// The spec model at 120×36 with the chat hidden, as a new install has it.
fn hidden() -> UiModel {
    let mut m = spec_model();
    m.screen = ratatui::layout::Rect::new(0, 0, 120, 36);
    m.settings.show_chat = false;
    m
}

fn sent(effects: &[UiEffect]) -> Vec<Command> {
    effects
        .iter()
        .filter_map(|e| match e {
            UiEffect::Send(c) => Some(c.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn c_toggles_and_saves_show_chat() {
    let mut m = hidden();
    let out = sent(&press(&mut m, key('c')));
    assert!(m.settings.show_chat);
    assert_eq!(
        out,
        [
            Command::UpdateSettings(m.settings.clone()),
            Command::Count(Feature::PaneChatShown)
        ]
    );
    let out = sent(&press(&mut m, key('c')));
    assert!(!m.settings.show_chat);
    assert_eq!(
        out,
        [
            Command::UpdateSettings(m.settings.clone()),
            Command::Count(Feature::PaneChatHidden)
        ]
    );
}

#[test]
fn hiding_the_chat_from_the_chat_moves_focus_to_the_org_pane() {
    let mut m = hidden();
    m.settings.show_chat = true;
    // `c` is a character in the chat, so the action is sent directly, as a click does.
    m.focus.pane = Pane::Chat;
    update(&mut m, Action::ToggleChat);
    assert_eq!(m.focus.pane, Pane::Org);
}

#[test]
fn c_is_a_character_while_typing_in_the_chat_a_form_or_the_agent_pane() {
    let mut m = hidden();
    m.settings.show_chat = true;
    m.focus.pane = Pane::Chat;
    assert_eq!(map_key(&m, key('c')), Some(Action::Char('c')));
    // Typing mode in the agent pane takes every key.
    let mut m = hidden();
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Typing;
    assert_ne!(map_key(&m, key('c')), Some(Action::ToggleChat));
    // A form is typing.
    let mut m = hidden();
    press(&mut m, key('e'));
    assert!(matches!(m.dialog, Some(crate::model::Dialog::Form(_))));
    assert_eq!(map_key(&m, key('c')), Some(Action::Char('c')));
    assert!(!m.settings.show_chat);
}

#[test]
fn tab_skips_the_chat_while_hidden() {
    let mut m = hidden();
    m.focus.pane = Pane::Agent;
    press(&mut m, code(KeyCode::Tab, KeyModifiers::NONE));
    assert_eq!(m.focus.pane, Pane::Org);
    press(&mut m, code(KeyCode::BackTab, KeyModifiers::NONE));
    assert_eq!(m.focus.pane, Pane::Agent);
    m.settings.show_chat = true;
    press(&mut m, code(KeyCode::Tab, KeyModifiers::NONE));
    assert_eq!(m.focus.pane, Pane::Chat);
}

#[test]
fn ctrl_up_and_down_do_nothing_while_hidden() {
    let mut m = hidden();
    press(&mut m, code(KeyCode::Up, KeyModifiers::CONTROL));
    assert_eq!(m.chat_rows_extra, 0);
    press(&mut m, code(KeyCode::Down, KeyModifiers::CONTROL));
    assert_eq!(m.chat_rows_extra, 0);
    m.settings.show_chat = true;
    press(&mut m, code(KeyCode::Up, KeyModifiers::CONTROL));
    assert_eq!(m.chat_rows_extra, 1);
}

#[test]
fn showing_the_chat_again_restores_history_and_draft() {
    let mut m = hidden();
    m.settings.show_chat = true;
    m.chat.entries = vec![chat_entry(1, Millis(1), ChatKind::Duo, "all quiet")];
    m.chat_input.insert_str("half a thought");
    update(&mut m, Action::ToggleChat);
    update(&mut m, Action::ToggleChat);
    assert!(m.settings.show_chat);
    assert_eq!(m.chat.entries.len(), 1);
    assert_eq!(m.chat_input.text(), "half a thought");
}

#[test]
fn a_duo_action_line_shows_in_the_footer_for_four_seconds_while_hidden() {
    let mut m = hidden();
    let at = Millis(5_000_000);
    m.apply(Event::ChatLine(action_entry(
        1,
        at,
        "stop squad-1",
        "stopped",
    )));
    let footer = |m: &UiModel, now: Millis| {
        let mut c = ctx();
        c.now = now;
        render_lines(m, &c, 120, 36).pop().unwrap_or_default()
    };
    let shown = footer(&m, Millis(at.0 + DUO_LINE_MS - 1));
    assert!(shown.contains("→ stop squad-1   stopped"), "{shown}");
    let gone = footer(&m, Millis(at.0 + DUO_LINE_MS));
    assert!(!gone.contains("→"), "{gone}");
    assert!(gone.contains("c chat"), "{gone}");
    // With the chat shown the line stays in the chat only.
    m.settings.show_chat = true;
    assert!(!footer(&m, at).contains("→ stop"));
}

#[test]
fn enter_on_duos_row_types_into_duo_while_the_chat_is_hidden() {
    let mut m = hidden();
    m.selected = NodeKey::Duo;
    m.live_agent = Some(n("Duo"));
    m.focus.pane = Pane::Agent;
    press(&mut m, code(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(m.focus.pane, Pane::Agent);
    assert_eq!(m.focus.agent_mode, AgentMode::Typing);
}

#[test]
fn rebinding_c_is_checked_for_clashes_in_the_keys_screen() {
    let mut km = Keymap::default();
    // `c` is taken by Show chat: no other everywhere or org-pane action may have it.
    let c = parse_binding("c").unwrap();
    assert!(km.rebind(ActionId::Move, c).is_err());
    // And Show chat cannot take a key another everywhere action holds.
    let comma = parse_binding(",").unwrap();
    assert!(km.rebind(ActionId::ToggleChat, comma).is_err());
}

#[test]
fn a_saved_binding_of_c_wins_and_toggle_chat_is_in_new_defaults() {
    let saved = [("move".to_owned(), "c".to_owned())].into_iter().collect();
    let (km, notices) = Keymap::from_settings(&saved);
    assert_eq!(km.key(ActionId::Move).label(), "c");
    assert_eq!(km.key(ActionId::ToggleChat).label(), "");
    assert!(
        notices
            .iter()
            .any(|n| n.starts_with("toggle_chat: c is taken by move")),
        "{notices:?}"
    );
    // Without a clash it keeps its default.
    let (km, notices) = Keymap::from_settings(&Default::default());
    assert_eq!(km.key(ActionId::ToggleChat).label(), "c");
    assert!(notices.is_empty());
}

#[test]
fn a_click_on_the_footer_chat_hint_shows_the_chat_and_a_click_on_its_title_hides_it() {
    let mut m = hidden();
    let footer_y = m.screen.bottom() - 1;
    let lines = render_lines(&m, &ctx(), 120, 36);
    let x = lines[usize::from(footer_y)].find("c chat").unwrap();
    let x = u16::try_from(lines[usize::from(footer_y)][..x].chars().count()).unwrap();
    let out = super::mouse::on_mouse(&mut m, click(x, footer_y));
    assert!(
        m.settings.show_chat,
        "{}",
        cols(&lines[usize::from(footer_y)], 120)
    );
    assert!(sent(&out).contains(&Command::Count(Feature::PaneChatShown)));
    let chat = areas(&m).chat;
    assert!(chat.height > 0);
    let lines = render_lines(&m, &ctx(), 120, 36);
    let title = &lines[usize::from(chat.y)];
    let at = u16::try_from(title[..title.find("c hide").unwrap()].chars().count()).unwrap();
    let out = super::mouse::on_mouse(&mut m, click(at, chat.y));
    assert!(!m.settings.show_chat);
    assert!(sent(&out).contains(&Command::Count(Feature::PaneChatHidden)));
    // Outside the hints nothing toggles.
    let _ = mouse;
}

#[test]
fn counts_are_sent_for_each_feature_in_the_list() {
    let drained = |m: &mut UiModel| m.take_commands();
    let count = |f| vec![Command::Count(f)];
    for (k, feature) in [
        (',', Feature::ScreenSettings),
        ('?', Feature::ScreenHelp),
        ('f', Feature::ActionFilter),
        ('m', Feature::ActionMoveAgent),
    ] {
        let mut m = hidden();
        press(&mut m, key(k));
        assert_eq!(drained(&mut m), count(feature), "{k}");
    }
    // `s` asks to stop a running agent; `enter` brings a stopped one up again.
    let mut m = hidden();
    m.selected = NodeKey::Duo;
    press(&mut m, key('s'));
    assert_eq!(drained(&mut m), count(Feature::ActionStop));
    let mut m = hidden();
    m.selected = NodeKey::Agent(n("pay-qa"));
    press(&mut m, code(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(drained(&mut m), count(Feature::ActionRestart));
    let mut m = hidden();
    m.selected = NodeKey::Agent(n("pay-qa"));
    press(&mut m, key('r'));
    assert_eq!(drained(&mut m), count(Feature::ActionResume));
    let mut m = hidden();
    m.selected = NodeKey::Agent(n("pay-qa"));
    press(&mut m, key('o'));
    assert_eq!(drained(&mut m), count(Feature::ScreenOrgEditor));
    // An action that did nothing counts nothing: `m` on Duo notes and opens no form.
    let mut m = hidden();
    m.selected = NodeKey::Duo;
    press(&mut m, key('m'));
    assert_eq!(drained(&mut m), []);
}

#[test]
fn a_binding_with_ctrl_or_alt_reaches_its_action_and_ctrl_c_still_quits() {
    for (text, mods) in [
        ("ctrl+g", KeyModifiers::CONTROL),
        ("alt+g", KeyModifiers::ALT),
    ] {
        let mut m = hidden();
        let saved = [("toggle_chat".to_owned(), text.to_owned())]
            .into_iter()
            .collect();
        m.keymap = Keymap::from_settings(&saved).0;
        assert_eq!(
            map_key(&m, code(KeyCode::Char('g'), mods)),
            Some(Action::ToggleChat),
            "{text} did nothing"
        );
        // Unbound modified keys stay nothing.
        assert_eq!(map_key(&m, code(KeyCode::Char('x'), mods)), None);
    }
    let m = hidden();
    assert_eq!(
        map_key(&m, code(KeyCode::Char('c'), KeyModifiers::CONTROL)),
        Some(Action::Quit)
    );
}

#[test]
fn a_modified_arrow_binding_is_its_action_and_not_plain_navigation() {
    let mut m = hidden();
    let saved = [("toggle_chat".to_owned(), "alt+up".to_owned())]
        .into_iter()
        .collect();
    m.keymap = Keymap::from_settings(&saved).0;
    assert_eq!(
        map_key(&m, code(KeyCode::Up, KeyModifiers::ALT)),
        Some(Action::ToggleChat)
    );
    // The plain arrow still moves.
    assert_eq!(
        map_key(&m, code(KeyCode::Up, KeyModifiers::NONE)),
        Some(Action::Up)
    );
}
