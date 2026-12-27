//! Keys and pastes for the select control (UI §4.4.1): every form setting picked from a list
//! takes the same ones. `←→` change its value, `enter` opens its list, and in the list `↑↓`
//! move, `enter` chooses and `esc` closes. Model and Effort also take typed text.

use duohive_core::org::Org;

use super::{Field, FieldId, FieldKind, Form, FormOutcome, LineEdit};
use crate::input::Action;

/// What a key did to a select.
enum Did {
    /// The key is the form's; the list, if it was open, is closed.
    Left,
    /// Nothing the form has to check.
    Nothing,
    /// The text being typed changed; the value isn't chosen yet.
    Typed,
    /// It has another value.
    Changed,
}

impl Form {
    /// Keys for a focused select; `None` leaves the key to the form.
    pub(super) fn select_key(&mut self, a: Action, org: &Org) -> Option<FormOutcome> {
        let f = self.fields.get_mut(self.focus).filter(|f| f.is_select())?;
        let model = f.id == FieldId::Model;
        let typing = f.drop.open && f.edit.text() != f.drop.before;
        let did = if f.drop.open {
            f.list_key(a)
        } else {
            f.closed_key(a)
        };
        match did {
            Did::Left => {
                // Text typed in the list is the value once the field is left.
                if typing {
                    self.refresh_lists(model);
                }
                return None;
            }
            Did::Nothing => {}
            Did::Typed => {
                self.revalidate(org);
                self.refresh_lists(false);
            }
            Did::Changed => {
                self.revalidate(org);
                self.refresh_lists(model);
            }
        }
        Some(FormOutcome::Continue)
    }

    /// The focused select's list is showing.
    pub(crate) fn list_open(&self) -> bool {
        self.fields.get(self.focus).is_some_and(|f| f.drop.open)
    }

    /// The focused field is a select.
    pub(crate) fn on_select(&self) -> bool {
        self.fields.get(self.focus).is_some_and(Field::is_select)
    }
}

impl Field {
    /// Whether it is picked from a list, now.
    pub fn is_select(&self) -> bool {
        !self.locked && matches!(self.kind, FieldKind::Choice(_) | FieldKind::Dropdown)
    }

    fn closed_key(&mut self, a: Action) -> Did {
        match a {
            Action::Left | Action::Right => {
                if self.drop_step(a == Action::Right) {
                    Did::Changed
                } else {
                    Did::Nothing
                }
            }
            Action::DialogEnter => {
                self.drop_open();
                Did::Nothing
            }
            Action::Char(_) | Action::Backspace | Action::DeleteForward
                if self.kind == FieldKind::Dropdown =>
            {
                self.drop_open();
                self.type_in_list(a)
            }
            _ => Did::Left,
        }
    }

    fn list_key(&mut self, a: Action) -> Did {
        match a {
            Action::Esc => {
                let changed = self.edit.text() != self.drop.before;
                self.drop_close(true);
                if changed { Did::Typed } else { Did::Nothing }
            }
            Action::Up | Action::Down => {
                self.drop_move(a == Action::Down);
                Did::Nothing
            }
            Action::DialogEnter if self.drop_choose() => Did::Changed,
            Action::DialogEnter => Did::Nothing,
            Action::Char(_)
            | Action::Backspace
            | Action::DeleteForward
            | Action::Left
            | Action::Right
            | Action::Home
            | Action::End => self.type_in_list(a),
            _ => {
                self.drop_close(false);
                Did::Left
            }
        }
    }

    /// An editing key with the list open. The first character starts a new name; any other
    /// key edits the one that is there.
    fn type_in_list(&mut self, a: Action) -> Did {
        if self.kind != FieldKind::Dropdown {
            return Did::Nothing;
        }
        if let Action::Char(c) = a
            && self.drop.whole
        {
            if c.is_whitespace() {
                return Did::Nothing;
            }
            self.edit = LineEdit::default();
        }
        let changed = self.apply(a);
        self.drop_filter();
        if changed { Did::Typed } else { Did::Nothing }
    }

    /// Pastes a name into a Model or Effort, in place of the one it has; into the text being
    /// typed, it goes at the cursor. `true` when the text changed.
    pub(super) fn paste_name(&mut self, text: &str) -> bool {
        if text.chars().all(|c| c.is_whitespace() || c.is_control()) {
            return false;
        }
        if !self.drop.open {
            self.drop_open();
        }
        if self.drop.whole {
            self.edit = LineEdit::default();
        }
        let changed = self.paste(text.trim());
        self.drop_filter();
        changed
    }
}
