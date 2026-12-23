//! Agent Squad's Role prompt, written in its box (UI §4.3, §4.4.3).

use ratatui::layout::{Position, Rect};

use super::{FirstRun, ROLE_PROMPT, Step, TemplateChoice};
use crate::input::Action;
use crate::render::role_prompt_area;

impl FirstRun {
    /// Whether the cursor is in the Role prompt.
    pub fn on_role_prompt(&self) -> bool {
        self.has_role_prompt() && self.focus == ROLE_PROMPT
    }

    fn has_role_prompt(&self) -> bool {
        self.step == Step::Form && self.template() == TemplateChoice::AgentSquad
    }

    fn role_area(&self) -> Rect {
        role_prompt_area(self.screen, self)
    }

    /// Keys for the focused Role prompt. `false` leaves the key to the step: `tab`, `ctrl+s`,
    /// `esc`, and an arrow that goes past the text's first or last row.
    pub(super) fn role_prompt_key(&mut self, a: Action) -> bool {
        if !self.on_role_prompt() {
            return false;
        }
        let area = self.role_area();
        let cells = usize::from(area.width);
        let e = &mut self.squad.prompt;
        let a = match a {
            Action::Esc | Action::Save | Action::Tab | Action::BackTab => return false,
            Action::Up if e.on_first_row(cells) => return false,
            Action::Down if e.on_last_row(cells) => return false,
            Action::DialogEnter => Action::NewLine,
            a => a,
        };
        e.handle(a, area);
        true
    }

    /// Pastes into the focused Role prompt; `false` when it is another field.
    pub(super) fn role_prompt_paste(&mut self, s: &str) -> bool {
        if !self.on_role_prompt() {
            return false;
        }
        let area = self.role_area();
        self.squad.prompt.paste(s, area);
        true
    }

    /// A press in the Role prompt's text focuses it and moves the cursor there; `false`
    /// anywhere else, and while the folder popup is open, which may cover the text.
    pub fn role_prompt_click(&mut self, at: Position) -> bool {
        if !self.has_role_prompt() || self.suggest.open {
            return false;
        }
        let area = self.role_area();
        if !area.contains(at) {
            return false;
        }
        if self.focus == ROLE_PROMPT {
            self.squad.prompt.click(at, area);
        } else {
            self.squad.prompt.click_at_rest(at, area);
            self.focus = ROLE_PROMPT;
            self.suggest.reset("");
        }
        true
    }

    /// Scrolls the Role prompt while the cursor is in it.
    pub fn role_prompt_wheel(&mut self, up: bool, lines: usize) {
        if self.on_role_prompt() {
            let area = self.role_area();
            self.squad.prompt.wheel(up, lines, area);
        }
    }
}
