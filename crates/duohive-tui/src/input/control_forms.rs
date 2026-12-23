//! `ctrl+[`, `ctrl+m` and `ctrl+i` are `esc`, `enter` and `tab` to a terminal that doesn't
//! report its keys. DuoHive asks for that report, so it gives them their old meaning itself.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::model::{Dialog, UiModel};

/// `k` as DuoHive's own screens read it. A bound key, a key being captured for a binding and
/// anything typed to an agent stay as they are.
pub(super) fn plain(m: &UiModel, k: KeyEvent) -> KeyEvent {
    let capturing = matches!(&m.dialog, Some(Dialog::Keys(s)) if s.capturing);
    if k.modifiers != KeyModifiers::CONTROL || capturing || m.typing() || m.keymap.is_bound(&k) {
        return k;
    }
    let code = match k.code {
        KeyCode::Char('[') => KeyCode::Esc,
        KeyCode::Char('m') | KeyCode::Enter => KeyCode::Enter,
        KeyCode::Char('i') => KeyCode::Tab,
        _ => return k,
    };
    KeyEvent::new(code, KeyModifiers::NONE)
}
