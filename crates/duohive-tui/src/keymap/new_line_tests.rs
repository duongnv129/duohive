//! The new-line key: its default, what it may be bound to, and `alt+enter` (UI §4.10).

use std::collections::BTreeMap;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::*;

fn bind(s: &str) -> Binding {
    parse_binding(s).unwrap_or_else(|| panic!("{s} should parse"))
}

fn enter(mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(KeyCode::Enter, mods)
}

#[test]
fn shift_enter_and_alt_enter_are_new_line_and_enter_is_not() {
    let k = Keymap::default();
    assert!(k.is_new_line(&enter(KeyModifiers::SHIFT)));
    assert!(k.is_new_line(&enter(KeyModifiers::ALT)));
    assert!(!k.is_new_line(&enter(KeyModifiers::NONE)));
}

#[test]
fn a_rebound_new_line_frees_shift_enter_and_keeps_alt_enter() {
    let mut k = Keymap::default();
    k.rebind(ActionId::NewLine, bind("ctrl+j")).unwrap();
    let ctrl_j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);
    assert!(k.is_new_line(&ctrl_j));
    assert!(!k.is_new_line(&enter(KeyModifiers::SHIFT)));
    assert!(k.is_new_line(&enter(KeyModifiers::ALT)));
    assert_eq!(
        k.overrides(),
        BTreeMap::from([("new_line".into(), "ctrl+j".into())])
    );
}

#[test]
fn new_line_refuses_keys_that_type_or_that_the_editor_uses() {
    for key in [
        "enter",
        "n",
        "shift+n",
        "space",
        "tab",
        "esc",
        "up",
        "home",
        "pgup",
        "backspace",
        "ctrl+s",
        "ctrl+c",
        "ctrl+q",
        "alt+left",
        "ctrl+right",
        "alt+b",
        "alt+f",
    ] {
        let r = Keymap::default().rebind(ActionId::NewLine, bind(key));
        assert!(matches!(r, Err(RebindError::Reserved(_))), "{key}");
    }
    for key in [
        "shift+enter",
        "ctrl+enter",
        "alt+enter",
        "f2",
        "ctrl+j",
        "alt+n",
    ] {
        let r = Keymap::default().rebind(ActionId::NewLine, bind(key));
        assert!(r.is_ok(), "{key}");
    }
}

#[test]
fn other_actions_still_cannot_take_enter() {
    let r = Keymap::default().rebind(ActionId::New, bind("shift+enter"));
    assert!(matches!(r, Err(RebindError::Reserved(_))));
}

#[test]
fn a_key_used_everywhere_can_still_be_new_line() {
    // Where text is typed, an Everywhere key is not read (UI §4.10).
    let mut k = Keymap::default();
    k.rebind(ActionId::Filter, bind("ctrl+j")).unwrap();
    assert_eq!(k.rebind(ActionId::NewLine, bind("ctrl+j")), Ok(()));
}

#[test]
fn a_saved_new_line_that_types_falls_back_with_a_notice() {
    for key in ["n", "enter", "ctrl+s"] {
        let saved = BTreeMap::from([("new_line".to_owned(), key.to_owned())]);
        let (k, notices) = Keymap::from_settings(&saved);
        assert_eq!(k.key(ActionId::NewLine).label(), "shift+enter", "{key}");
        assert_eq!(
            notices,
            ["ignored in settings.toml: new_line · using the default"],
            "{key}"
        );
    }
}

#[test]
fn new_line_label_names_a_key_that_works() {
    let mut k = Keymap::default();
    assert_eq!(k.new_line_label(false), "alt+enter");
    assert_eq!(k.new_line_label(true), "shift+enter");
    k.rebind(ActionId::NewLine, bind("ctrl+enter")).unwrap();
    assert_eq!(k.new_line_label(false), "alt+enter");
    k.rebind(ActionId::NewLine, bind("f2")).unwrap();
    assert_eq!(k.new_line_label(false), "f2");
    assert_eq!(k.new_line_label(true), "f2");
}

#[test]
fn control_keys_old_terminals_send_as_others_are_not_advertised() {
    for (key, sent) in [
        ("shift+enter", "enter"),
        ("ctrl+m", "enter"),
        ("ctrl+i", "tab"),
        ("ctrl+[", "esc"),
        ("ctrl+shift+n", "ctrl+n"),
    ] {
        let mut k = Keymap::default();
        k.rebind(ActionId::NewLine, bind(key)).unwrap();
        assert_eq!(k.new_line_sent_as().as_deref(), Some(sent), "{key}");
        assert_eq!(k.new_line_label(false), "alt+enter", "{key}");
        assert_eq!(k.new_line_label(true), bind(key).label(), "{key}");
    }
    for key in ["ctrl+j", "alt+n", "f2"] {
        let mut k = Keymap::default();
        k.rebind(ActionId::NewLine, bind(key)).unwrap();
        assert_eq!(k.new_line_label(false), key);
    }
}

#[test]
fn a_function_key_with_shift_is_another_key() {
    let f2 = |mods| KeyEvent::new(KeyCode::F(2), mods);
    let (plain, shift) = (f2(KeyModifiers::NONE), f2(KeyModifiers::SHIFT));
    for (key, wants_shift) in [("f2", false), ("shift+f2", true)] {
        let mut k = Keymap::default();
        k.rebind(ActionId::NewLine, bind(key)).unwrap();
        assert_eq!(k.is_new_line(&shift), wants_shift, "{key}");
        assert_eq!(k.is_new_line(&plain), !wants_shift, "{key}");
    }
}
