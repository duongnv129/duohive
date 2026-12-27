//! The shared text editor (UI §4.4.3): text that wraps at its box's width, moves by line and
//! word, and scrolls to keep the cursor in view. Prompts and Give work's task use it; `enter`,
//! `esc`, `tab` and `ctrl+s` belong to whatever holds it.
//!
//! It keeps no size: every call takes the cells the text is drawn in, so a resize only wraps
//! the text again.

use ratatui::layout::{Position, Rect};

use crate::forms::{LineEdit, clean_prompt};
use crate::input::Action;

/// Asked before written text is dropped.
pub(crate) const DISCARD_QUESTION: &str = "Discard your changes?  y discard · n keep editing";

/// Text being edited, and how far it is scrolled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEditor {
    edit: LineEdit,
    /// The first row in view.
    top: usize,
}

/// What a [`TextEditor`] shows in a box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The rows in view.
    pub rows: Vec<String>,
    /// The cursor's row in view and its display column.
    pub cursor: (usize, usize),
    /// The cursor's row in the whole text, from 1.
    pub line: usize,
    /// Rows in the whole text, wrapped ones counted.
    pub total: usize,
}

/// The box's cells and rows; an empty box counts as one cell.
fn size(area: Rect) -> (usize, usize) {
    (
        usize::from(area.width).max(1),
        usize::from(area.height).max(1),
    )
}

impl TextEditor {
    /// `text` with the cursor at its end.
    pub fn new(text: &str) -> Self {
        Self {
            edit: LineEdit::new(text),
            top: 0,
        }
    }

    /// The text.
    pub fn text(&self) -> &str {
        self.edit.text()
    }

    /// Rows the text takes in a box `cells` wide.
    pub fn total_rows(&self, cells: usize) -> usize {
        self.edit.wrap(cells.max(1)).len()
    }

    /// Types, deletes or moves; other actions do nothing.
    pub fn handle(&mut self, a: Action, area: Rect) {
        let (cells, rows) = size(area);
        match a {
            Action::Char(c) if !c.is_control() => self.edit.insert(c),
            Action::NewLine => self.edit.insert('\n'),
            Action::Backspace => self.edit.backspace(),
            Action::DeleteForward => self.edit.delete(),
            Action::Left => self.edit.left(),
            Action::Right => self.edit.right(),
            Action::WordLeft => self.edit.word_left(),
            Action::WordRight => self.edit.word_right(),
            Action::Home => self.edit.row_start(cells),
            Action::End => self.edit.row_end(cells),
            Action::Up => {
                self.edit.line_up(cells);
            }
            Action::Down => {
                self.edit.line_down(cells);
            }
            Action::PageUp => {
                for _ in 0..rows {
                    self.edit.line_up(cells);
                }
            }
            Action::PageDown => {
                for _ in 0..rows {
                    self.edit.line_down(cells);
                }
            }
            _ => return,
        }
        self.top = self.view_top(area);
    }

    /// Pastes `s` at the cursor: line breaks stay, a tab becomes a space.
    pub fn paste(&mut self, s: &str, area: Rect) {
        self.edit.insert_str(&clean_prompt(s));
        self.top = self.view_top(area);
    }

    /// Puts the cursor where `at` is; a click outside `area` does nothing.
    pub fn click(&mut self, at: Position, area: Rect) {
        if !area.contains(at) {
            return;
        }
        let row = self.view_top(area) + usize::from(at.y - area.y);
        self.edit
            .place(size(area).0, row, usize::from(at.x - area.x));
        self.top = self.view_top(area);
    }

    /// Scrolls `lines` rows; the cursor moves only as far as it must to stay in view.
    pub fn wheel(&mut self, up: bool, lines: usize, area: Rect) {
        let (cells, rows) = size(area);
        let from = self.view_top(area);
        self.top = if up {
            from.saturating_sub(lines)
        } else {
            (from + lines).min(self.total_rows(cells).saturating_sub(rows))
        };
        let (row, col) = self.edit.cursor_at(cells);
        let seen = row.clamp(self.top, self.top + rows - 1);
        if seen != row {
            self.edit.place(cells, seen, col);
        }
    }

    /// Words in the whole text: runs of anything but spaces and line breaks, as `wc -w` counts.
    pub fn words(&self) -> usize {
        self.text().split_whitespace().count()
    }

    /// What to draw in `area`.
    pub fn shown(&self, area: Rect) -> Shown {
        let (cells, rows) = size(area);
        let top = self.view_top(area);
        let (row, col) = self.edit.cursor_at(cells);
        Shown {
            rows: self.edit.rows_from(cells, top, rows),
            cursor: (row - top, col),
            line: row + 1,
            total: self.total_rows(cells),
        }
    }

    /// What to draw in `area` while the cursor is elsewhere: the text from its start.
    pub fn at_rest(&self, area: Rect) -> Shown {
        let (cells, rows) = size(area);
        Shown {
            rows: self.edit.rows_from(cells, 0, rows),
            ..self.shown(area)
        }
    }

    /// As [`Self::click`], on the text as [`Self::at_rest`] shows it.
    pub fn click_at_rest(&mut self, at: Position, area: Rect) {
        if !area.contains(at) {
            return;
        }
        let row = usize::from(at.y - area.y);
        self.edit
            .place(size(area).0, row, usize::from(at.x - area.x));
        self.top = 0;
    }

    /// The cursor is on the first row of the text, wrapped at `cells`.
    pub fn on_first_row(&self, cells: usize) -> bool {
        self.edit.cursor_at(cells.max(1)).0 == 0
    }

    /// The cursor is on the last row of the text, wrapped at `cells`.
    pub fn on_last_row(&self, cells: usize) -> bool {
        self.edit.cursor_at(cells.max(1)).0 + 1 >= self.total_rows(cells)
    }

    /// The first row in view for a box of this size: the kept one, moved as little as shows
    /// the cursor and leaves no gap under the text.
    fn view_top(&self, area: Rect) -> usize {
        let (cells, rows) = size(area);
        let row = self.edit.cursor_at(cells).0;
        self.top
            .min(self.total_rows(cells).saturating_sub(rows))
            .clamp((row + 1).saturating_sub(rows), row)
    }
}

#[cfg(test)]
mod tests;
