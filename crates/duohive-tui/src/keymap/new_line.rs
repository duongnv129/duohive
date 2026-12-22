//! The new-line key: what it may be bound to, and which keys press it (UI §4.10).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{ActionId, Binding, Keymap};

/// The text editor's own letters with `ctrl` (UI §4.4.3): save, quit and leave typing.
const EDITOR_CTRL: [char; 3] = ['s', 'c', 'q'];
/// The text editor's own letters with `alt`: a word left and right.
const EDITOR_ALT: [char; 2] = ['b', 'f'];

/// `alt+enter` adds a line whatever the new-line key is bound to.
const ALWAYS: Binding = Binding {
    code: KeyCode::Enter,
    mods: KeyModifiers::ALT,
};

impl Binding {
    /// Whether `action` may not take this key. New line works while text is typed, so its key
    /// must type nothing and must not be one the text editor uses; unlike the other actions
    /// it may be `enter` with a modifier.
    pub fn reserved_for(&self, action: ActionId) -> bool {
        if action != ActionId::NewLine {
            return self.is_reserved();
        }
        match self.code {
            KeyCode::Enter => self.mods.is_empty(),
            KeyCode::F(_) => false,
            KeyCode::Char(c) => self.is_reserved() || self.types_or_edits(c),
            _ => true,
        }
    }

    /// Whether this character key types `c` or is one of the text editor's keys.
    fn types_or_edits(&self, c: char) -> bool {
        let c = c.to_ascii_lowercase();
        let ctrl = self.mods.contains(KeyModifiers::CONTROL);
        let alt = self.mods.contains(KeyModifiers::ALT);
        (!ctrl && !alt) || (ctrl && EDITOR_CTRL.contains(&c)) || (alt && EDITOR_ALT.contains(&c))
    }
}

impl Keymap {
    /// Whether `k` adds a line where text is typed: the bound key, or `alt+enter`.
    pub fn is_new_line(&self, k: &KeyEvent) -> bool {
        self.key(ActionId::NewLine).matches(k) || ALWAYS.matches(k)
    }

    /// Whether the bound key reaches us as itself. A terminal that doesn't report its keys
    /// sends `shift+enter` and `ctrl+enter` as a plain `enter`.
    pub fn new_line_works(&self, keys_reported: bool) -> bool {
        let key = self.key(ActionId::NewLine);
        keys_reported
            || key.code != KeyCode::Enter
            || !key
                .mods
                .intersects(KeyModifiers::SHIFT | KeyModifiers::CONTROL)
    }

    /// The new-line key the hints name: the bound one, or `alt+enter` where that can't work.
    pub fn new_line_label(&self, keys_reported: bool) -> String {
        if self.new_line_works(keys_reported) {
            self.key(ActionId::NewLine).label()
        } else {
            ALWAYS.label()
        }
    }
}

#[cfg(test)]
#[path = "new_line_tests.rs"]
mod tests;
