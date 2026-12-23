//! The keymap through input: rebinding, capture and `?` (UI §4.10, §4.11).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::command::Command;
use duohive_core::view::{PaneInput, PaneKey};

use super::{Action, UiEffect, map_key, update};
use crate::fixtures::spec_model;
use crate::focus::{AgentMode, Pane};
use crate::forms::{LineEdit, SettingsRow, SettingsState};
use crate::keymap::{ActionId, KeysState, parse_binding};
use crate::model::{Dialog, UiModel, WorktreeList};

fn key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

fn press(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    match map_key(m, k) {
        Some(a) => update(m, a),
        None => Vec::new(),
    }
}

fn editor(m: &mut UiModel, cursor: usize) {
    m.dialog = Some(Dialog::Keys(KeysState {
        cursor,
        ..KeysState::default()
    }));
}

fn keys_state(m: &UiModel) -> &KeysState {
    match &m.dialog {
        Some(Dialog::Keys(s)) => s,
        other => panic!("not the editor: {other:?}"),
    }
}

#[test]
fn rebind_applies_to_map_key() {
    let mut m = spec_model();
    m.focus.pane = Pane::Org;
    let binding = parse_binding("x").expect("x is a key");
    assert_eq!(m.keymap.rebind(ActionId::StartStop, binding), Ok(()));
    assert_eq!(map_key(&m, key('x')), Some(Action::StartStop));
    assert_eq!(map_key(&m, key('s')), None);
}

#[test]
fn typing_and_forms_unaffected() {
    let mut m = spec_model();
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Typing;
    assert!(matches!(map_key(&m, key('?')), Some(Action::Type(_))));

    let mut m = spec_model();
    m.dialog = Some(Dialog::Settings(SettingsState {
        row: SettingsRow::Name,
        editing: Some(LineEdit::new("")),
    }));
    assert_eq!(map_key(&m, key('?')), Some(Action::Char('?')));

    let mut m = spec_model();
    m.focus.pane = Pane::Chat;
    assert_eq!(map_key(&m, key('?')), Some(Action::Char('?')));
}

#[test]
fn esc_cancels_capture() {
    let mut m = spec_model();
    editor(&mut m, 0);
    press(&mut m, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(keys_state(&m).capturing);
    press(&mut m, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(!keys_state(&m).capturing);
    assert_eq!(m.keymap.key(ActionId::GiveWork).label(), "space");
}

#[test]
fn enter_captures_next_key_and_sends_update_settings() {
    let mut m = spec_model();
    editor(&mut m, 0);
    press(&mut m, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let out = press(&mut m, key('x'));
    assert_eq!(m.keymap.key(ActionId::GiveWork).label(), "x");
    assert!(!keys_state(&m).capturing);
    let sent = out
        .into_iter()
        .find_map(|e| match e {
            UiEffect::Send(Command::UpdateSettings(s)) => Some(s),
            _ => None,
        })
        .expect("UpdateSettings");
    assert_eq!(sent.keys.get("give_work").map(String::as_str), Some("x"));
    assert_eq!(
        m.settings.keys.get("give_work").map(String::as_str),
        Some("x")
    );
}

#[test]
fn reserved_key_refused_with_message() {
    let mut m = spec_model();
    editor(&mut m, 0);
    press(&mut m, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(press(&mut m, key('q')), []);
    assert_eq!(keys_state(&m).notice.as_deref(), Some("q is reserved"));
    assert_eq!(m.keymap.key(ActionId::GiveWork).label(), "space");
}

#[test]
fn conflict_message_names_the_action() {
    let mut m = spec_model();
    editor(&mut m, 0);
    press(&mut m, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(press(&mut m, key('s')), []);
    assert_eq!(
        keys_state(&m).notice.as_deref(),
        Some("s is already Stop · rebind that first")
    );
}

#[test]
fn question_mark_opens_the_key_map_selected_mode_only() {
    let mut m = spec_model();
    m.focus.pane = Pane::Org;
    press(&mut m, key('?'));
    assert!(matches!(m.dialog, Some(Dialog::KeyMap(_))));

    // `?` closes it, as `esc` does.
    press(&mut m, key('?'));
    assert!(m.dialog.is_none());

    let mut m = spec_model();
    m.focus.pane = Pane::Chat;
    assert_eq!(map_key(&m, key('?')), Some(Action::Char('?')));
}

#[test]
fn help_key_works_zoomed() {
    let mut m = spec_model();
    m.zoomed = true;
    press(&mut m, key('?'));
    assert!(matches!(m.dialog, Some(Dialog::KeyMap(_))));
}

#[test]
fn question_mark_ignored_in_dialogs() {
    let mut m = spec_model();
    m.dialog = Some(Dialog::Worktrees(WorktreeList::default()));
    assert_eq!(map_key(&m, key('?')), None);
}

fn enter(mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(KeyCode::Enter, mods)
}

fn new_line_on_f2(m: &mut UiModel) {
    let f2 = parse_binding("f2").expect("f2 is a key");
    assert_eq!(m.keymap.rebind(ActionId::NewLine, f2), Ok(()));
}

#[test]
fn new_line_key_maps_in_the_chat_and_give_work() {
    let mut chat = spec_model();
    chat.focus.pane = Pane::Chat;
    let mut give = spec_model();
    give.focus.pane = Pane::Org;
    give.selected = duohive_core::org::NodeKey::Agent(duohive_core::testkit::n("pay-qa"));
    press(&mut give, key(' '));
    assert!(matches!(give.dialog, Some(Dialog::GiveWork(_))));
    let f2 = KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE);
    for (m, plain) in [(&mut chat, Action::Enter), (&mut give, Action::DialogEnter)] {
        assert_eq!(
            map_key(m, enter(KeyModifiers::SHIFT)),
            Some(Action::NewLine)
        );
        assert_eq!(map_key(m, enter(KeyModifiers::ALT)), Some(Action::NewLine));
        assert_eq!(map_key(m, enter(KeyModifiers::NONE)), Some(plain));
        new_line_on_f2(m);
        assert_eq!(map_key(m, f2), Some(Action::NewLine));
        assert_eq!(map_key(m, enter(KeyModifiers::ALT)), Some(Action::NewLine));
        assert_eq!(map_key(m, enter(KeyModifiers::SHIFT)), Some(plain));
    }
}

#[test]
fn typing_mode_sends_the_new_line_key_as_ctrl_j() {
    let mut m = spec_model();
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Typing;
    let sent = |k| vec![UiEffect::Pane(PaneInput::Key(k))];
    let ctrl_j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);
    let f2 = KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE);
    for k in [enter(KeyModifiers::SHIFT), enter(KeyModifiers::ALT), ctrl_j] {
        assert_eq!(press(&mut m, k), sent(PaneKey::Ctrl('j')), "{k:?}");
    }
    assert_eq!(
        press(&mut m, enter(KeyModifiers::NONE)),
        sent(PaneKey::Enter)
    );
    new_line_on_f2(&mut m);
    for k in [f2, ctrl_j] {
        assert_eq!(press(&mut m, k), sent(PaneKey::Ctrl('j')), "{k:?}");
    }
    assert_eq!(
        press(&mut m, enter(KeyModifiers::SHIFT)),
        sent(PaneKey::Enter)
    );
}

#[test]
fn control_forms_of_esc_enter_and_tab_still_work_outside_an_agent() {
    let ctrl = |code| KeyEvent::new(code, KeyModifiers::CONTROL);
    let mut m = spec_model();
    m.focus.pane = Pane::Chat;
    assert_eq!(map_key(&m, ctrl(KeyCode::Char('['))), Some(Action::Esc));
    assert_eq!(map_key(&m, ctrl(KeyCode::Char('i'))), Some(Action::Tab));
    let enter = map_key(&m, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(enter.is_some());
    assert_eq!(map_key(&m, ctrl(KeyCode::Char('m'))), enter);
    assert_eq!(map_key(&m, ctrl(KeyCode::Enter)), enter);
    // A key bound to something stays that.
    m.keymap
        .rebind(ActionId::NewLine, parse_binding("ctrl+m").unwrap())
        .unwrap();
    assert_eq!(map_key(&m, ctrl(KeyCode::Char('m'))), Some(Action::NewLine));
    // While a key is being captured, it is the key itself.
    editor(&mut m, 0);
    if let Some(Dialog::Keys(s)) = &mut m.dialog {
        s.capturing = true;
    }
    let k = ctrl(KeyCode::Char('['));
    assert_eq!(map_key(&m, k), Some(Action::Capture(k)));
}
