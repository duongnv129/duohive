//! The prompt editor (UI §4.4.3): the shared text editor as tall as the screen, with Done,
//! Cancel and the question before changes are dropped.

use duohive_core::org::Org;
use ratatui::layout::{Position, Rect};

use super::{FieldId, FieldKind, Form, FormOutcome, LineEdit, Target};
use crate::input::Action;
use crate::text_editor::{Shown, TextEditor};

/// The widest the text wraps, on any screen.
pub const EDITOR_MAX_COLS: u16 = 80;
/// Asked before written text is dropped, here and in Give work.
pub(crate) const DISCARD_QUESTION: &str = "Discard your changes?  y discard · n keep editing";
/// Free cells around the frame.
const MARGIN: u16 = 1;
/// The border and one cell of padding, on each side of the text.
const SIDE: u16 = 2;
/// Border, counter, hint, border.
const FRAME_ROWS: u16 = 4;

/// Where the editor draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorLayout {
    /// The frame, borders included.
    pub frame: Rect,
    /// The text's cells.
    pub text: Rect,
}

/// The editor's place on `screen` under `stacked` read-only prompts, which take a row each
/// and one for the rule below them.
pub fn editor_layout(screen: Rect, stacked: usize) -> EditorLayout {
    let width = screen
        .width
        .saturating_sub(2 * MARGIN)
        .min(EDITOR_MAX_COLS + 2 * SIDE);
    let height = screen.height.saturating_sub(2 * MARGIN);
    let frame = Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 2,
        width,
        height,
    };
    let above = match u16::try_from(stacked).unwrap_or(u16::MAX) {
        0 => 0,
        n => n.saturating_add(1),
    };
    let text = Rect {
        x: frame.x.saturating_add(SIDE),
        y: frame.y.saturating_add(1).saturating_add(above),
        width: width.saturating_sub(2 * SIDE),
        height: height.saturating_sub(FRAME_ROWS).saturating_sub(above),
    };
    EditorLayout { frame, text }
}

/// What a key did to the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorOutcome {
    /// Still editing.
    Continue,
    /// Close it and take this text.
    Done(String),
    /// Close it and keep the text it opened with.
    Cancel,
}

/// A prompt being edited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptEditor {
    title: String,
    editor: TextEditor,
    original: String,
    /// Asking whether to drop the changes.
    asking: bool,
}

impl PromptEditor {
    /// An editor on `text`, the cursor at its end.
    pub fn new(title: String, text: &str) -> Self {
        Self {
            title,
            editor: TextEditor::new(text),
            original: text.to_owned(),
            asking: false,
        }
    }

    /// The frame's title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Whether it asks to drop the changes; only the answer does anything then.
    pub fn asking(&self) -> bool {
        self.asking
    }

    /// The text and its cursor, for drawing.
    pub fn text_editor(&self) -> &TextEditor {
        &self.editor
    }

    /// Applies a key; `text` is where the text is drawn.
    pub fn handle(&mut self, a: Action, text: Rect) -> EditorOutcome {
        if self.asking {
            match a {
                Action::Char('y') => return EditorOutcome::Cancel,
                Action::Char('n') | Action::Esc => self.asking = false,
                _ => {}
            }
            return EditorOutcome::Continue;
        }
        match a {
            Action::Save => return EditorOutcome::Done(self.editor.text().to_owned()),
            Action::Esc if self.editor.text() == self.original => return EditorOutcome::Cancel,
            Action::Esc => self.asking = true,
            Action::DialogEnter => self.editor.handle(Action::NewLine, text),
            a => self.editor.handle(a, text),
        }
        EditorOutcome::Continue
    }

    /// Pastes `s` at the cursor.
    pub fn paste(&mut self, s: &str, text: Rect) {
        if !self.asking {
            self.editor.paste(s, text);
        }
    }

    /// Puts the cursor where `at` is.
    pub fn click(&mut self, at: Position, text: Rect) {
        if !self.asking {
            self.editor.click(at, text);
        }
    }

    /// Scrolls the text.
    pub fn wheel(&mut self, up: bool, lines: usize, text: Rect) {
        if !self.asking {
            self.editor.wheel(up, lines, text);
        }
    }

    /// What to draw in `text`.
    pub fn shown(&self, text: Rect) -> Shown {
        self.editor.shown(text)
    }
}

impl Form {
    /// Keys for the prompt editor while it is open, and `enter` on the focused prompt, which
    /// opens it; `None` leaves the key to the form.
    pub(super) fn editor_key(&mut self, a: Action, org: &Org) -> Option<FormOutcome> {
        let Some(text) = self.editor_text_area() else {
            return self.open_editor(a);
        };
        match self.editor.as_mut()?.handle(a, text) {
            EditorOutcome::Continue => {}
            EditorOutcome::Cancel => self.editor = None,
            EditorOutcome::Done(text) => {
                self.editor = None;
                if let Some(f) = self.field_mut(FieldId::Prompt) {
                    f.touched |= f.edit.text() != text;
                    f.edit = LineEdit::new(&text);
                }
                self.revalidate(org);
            }
        }
        Some(FormOutcome::Continue)
    }

    /// Pastes into the open editor; `false` when none is open.
    pub(super) fn editor_paste(&mut self, s: &str) -> bool {
        let area = self.editor_text_area();
        match (&mut self.editor, area) {
            (Some(e), Some(text)) => {
                e.paste(s, text);
                true
            }
            _ => false,
        }
    }

    /// Where the open editor's text is drawn; `None` when none is open.
    pub fn editor_text_area(&self) -> Option<Rect> {
        self.editor.as_ref()?;
        Some(editor_layout(self.screen, self.stacked.len()).text)
    }

    fn open_editor(&mut self, a: Action) -> Option<FormOutcome> {
        let f = self.fields.get(self.focus)?;
        if a != Action::DialogEnter || f.kind != FieldKind::Prompt {
            return None;
        }
        self.editor = Some(PromptEditor::new(self.editor_title(), f.edit.text()));
        Some(FormOutcome::Continue)
    }

    /// `Own prompt · billing-api`; the field's name alone while the node has none.
    fn editor_title(&self) -> String {
        let what = match self.target {
            Target::NewAgent(_) | Target::EditAgent(_) => "Own prompt",
            Target::NewRole(_) | Target::EditRole(_) => "Role prompt",
            Target::NewTeam | Target::EditTeam(_) => "Team prompt",
            Target::Org { .. } => return "Org prompt".to_owned(),
        };
        match self.field(FieldId::Name).map(|f| f.edit.text().trim()) {
            Some(name) if !name.is_empty() => format!("{what} · {name}"),
            _ => what.to_owned(),
        }
    }
}
