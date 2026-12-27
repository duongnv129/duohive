//! A form's prompt, written in its box (UI §4.4.3), and the question before it is dropped.

use duohive_core::org::Org;
use ratatui::layout::Position;

use super::{Field, FieldId, FieldKind, Form, FormOutcome};
use crate::input::Action;
use crate::render::{prompt_area, prompt_shown};

impl Form {
    /// Keys for the focused prompt. `None` leaves the key to the form: `tab`, `ctrl+s`,
    /// `esc`, and an arrow that goes past the text's first or last row.
    pub(super) fn prompt_key(&mut self, a: Action, org: &Org) -> Option<FormOutcome> {
        let area = prompt_area(self.screen, self)?;
        let f = self.focused_prompt()?;
        let cells = usize::from(area.width);
        let a = match a {
            Action::Esc | Action::Save | Action::Tab | Action::BackTab => return None,
            Action::Up if f.editor.on_first_row(cells) => return None,
            Action::Down if f.editor.on_last_row(cells) => return None,
            Action::DialogEnter => Action::NewLine,
            a => a,
        };
        let before = f.editor.text().to_owned();
        f.editor.handle(a, area);
        self.prompt_edited(&before, org);
        Some(FormOutcome::Continue)
    }

    /// Pastes into the focused prompt; `false` when it is another field.
    pub(super) fn prompt_paste(&mut self, s: &str, org: &Org) -> bool {
        let Some(area) = prompt_area(self.screen, self) else {
            return false;
        };
        let Some(f) = self.focused_prompt() else {
            return false;
        };
        let before = f.editor.text().to_owned();
        f.editor.paste(s, area);
        self.prompt_edited(&before, org);
        true
    }

    /// A press in the prompt's text focuses it and moves the cursor there; `false` anywhere
    /// else, and while a popup is open, which may cover the text.
    pub fn prompt_click(&mut self, at: Position) -> bool {
        let popup = self.fields.get(self.focus).is_some_and(|f| f.drop.open);
        if self.asking || popup || self.dir_popup_open() {
            return false;
        }
        if !prompt_shown(self.screen, self).is_some_and(|r| r.contains(at)) {
            return false;
        }
        let Some(area) = prompt_area(self.screen, self) else {
            return false;
        };
        let Some(i) = self.fields.iter().position(is_prompt) else {
            return false;
        };
        let Some(f) = self.fields.get_mut(i) else {
            return false;
        };
        if self.focus == i {
            f.editor.click(at, area);
        } else {
            f.editor.click_at_rest(at, area);
            self.focus = i;
        }
        true
    }

    /// Scrolls the focused prompt.
    pub fn prompt_wheel(&mut self, up: bool, lines: usize) {
        if self.asking {
            return;
        }
        if let Some(area) = prompt_area(self.screen, self)
            && let Some(f) = self.focused_prompt()
        {
            f.editor.wheel(up, lines, area);
        }
    }

    /// Whether the focused field is a prompt.
    pub fn on_prompt(&self) -> bool {
        self.fields.get(self.focus).is_some_and(is_prompt)
    }

    /// `esc` and Cancel: a prompt whose text or use changed asks first.
    pub(super) fn leave(&mut self) -> FormOutcome {
        let changed = |f: &Field| match f.id {
            FieldId::Goal => f.selected != f.initial,
            _ => is_prompt(f) && f.editor.text() != f.opened,
        };
        if !self.saving && self.fields.iter().any(changed) {
            self.asking = true;
            return FormOutcome::Continue;
        }
        FormOutcome::Cancel
    }

    /// The answer to that question; nothing else does anything until it is given.
    pub(super) fn answer(&mut self, a: Action) -> FormOutcome {
        match a {
            Action::Char('y') => return FormOutcome::Cancel,
            Action::Char('n') | Action::Esc => self.asking = false,
            _ => {}
        }
        FormOutcome::Continue
    }

    fn focused_prompt(&mut self) -> Option<&mut Field> {
        self.fields.get_mut(self.focus).filter(|f| is_prompt(f))
    }

    /// Checks the form again if the prompt is no longer `before`.
    fn prompt_edited(&mut self, before: &str, org: &Org) {
        let Some(f) = self.focused_prompt() else {
            return;
        };
        if f.editor.text() != before {
            f.touched = true;
            self.revalidate(org);
        }
    }
}

fn is_prompt(f: &Field) -> bool {
    f.kind == FieldKind::Prompt
}
