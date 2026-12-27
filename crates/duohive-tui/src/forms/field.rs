//! One form field: what it holds, how keys and pastes change it, and where it is drawn.

use crate::forms::line_edit::LineEdit;
use crate::input::Action;
use crate::text_editor::TextEditor;

/// Lines of the Colour row: eight names, [`COLOUR_NAMES_PER_ROW`] to a line (UI §4.4.1).
pub const COLOUR_ROWS: u16 = 2;

/// Colour names drawn on one line of the Colour row.
pub const COLOUR_NAMES_PER_ROW: usize = 4;

/// Which setting a field edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldId {
    /// The agent's, role's, team's or Duo's name.
    Name,
    /// The CLI (a default, for the org form).
    Cli,
    /// Duo's CLI ("Runs on").
    DuoCli,
    /// The working directory.
    Directory,
    /// The model (text with a popup, UI §4.4.1).
    Model,
    /// The reasoning effort (text with a popup, UI §4.4.1).
    Effort,
    /// Extra CLI flags.
    Flags,
    /// Worktrees on or off.
    Worktrees,
    /// This level's own prompt.
    Prompt,
    /// Whether an agent's own prompt is its session goal (UI §4.4.1).
    Goal,
    /// How many agents a new role creates (D11).
    Agents,
    /// A team's or top-level role's colour: one of the four hues (UI §4.4.1).
    Colour,
}

/// How a field is edited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// One line of text.
    Text,
    /// One of these, cycled with ←→; the first is `inherit: <value>` where the field inherits.
    Choice(Vec<String>),
    /// A prompt, written in its text box (UI §4.4.3).
    Prompt,
    /// Digits only.
    Count,
    /// A checkbox and whether it is checked; `space` toggles it.
    Check(bool),
    /// Text with a popup of the CLI's models or efforts (UI §4.4.1).
    Dropdown,
    /// Shown, never edited, never focused.
    ReadOnly,
}

/// Where and how wide a field is drawn; cells are counted inside the form's border.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// A line drawn above the field.
    pub heading: Option<String>,
    /// A blank line above the field (and its heading).
    pub blank_before: bool,
    /// Cells before the label.
    pub indent: u16,
    /// The label is padded to this many cells.
    pub label_w: u16,
    /// Cells of text inside `[ … ]`.
    pub inner: u16,
    /// Drawn on the previous field's line.
    pub same_row: bool,
    /// On a shared line: the label's cell; `None` follows the previous control.
    pub col: Option<u16>,
    /// Spaces between the control and its suffix.
    pub suffix_gap: u16,
}

/// One field of a form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// The setting it edits.
    pub id: FieldId,
    /// Its label.
    pub label: String,
    /// How it is edited.
    pub kind: FieldKind,
    /// Its text (empty for choices, and for a prompt, whose text is in `editor`).
    pub edit: LineEdit,
    /// A prompt's text.
    pub editor: TextEditor,
    /// The prompt the form opened with.
    pub opened: String,
    /// What is wrong with it, shown as `✕ <error>` under it.
    pub error: Option<String>,
    /// A muted line under it (why it is read-only, why a choice is disabled).
    pub note: Option<String>,
    /// Shown in `fg.muted` while the text is empty: `inherit: <value>`.
    pub placeholder: Option<String>,
    /// Shown after the control: `✓ git repo`, `create this many now (…)`.
    pub suffix: Option<String>,
    /// The chosen entry of a choice.
    pub selected: usize,
    /// The entry chosen when the form opened; a checkbox's 1 is checked.
    pub initial: usize,
    /// Choice entries that can't be picked now.
    pub disabled: Vec<usize>,
    /// Changed by the user (an empty required name is an error only once touched).
    pub touched: bool,
    /// Placement.
    pub look: Look,
    /// A dropdown's popup state.
    pub drop: super::dropdown::Dropdown,
    /// Shown but not focusable now (OpenCode's Effort before a model is known).
    pub locked: bool,
    /// A Directory field's folder popup (UI §4.4.1).
    pub suggest: crate::dir_suggest::DirSuggest,
}

/// Every kind of line break as `\n`.
fn unify_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Pasted text for a prompt or a task: line breaks stay, a tab becomes a space, and other
/// control characters go.
pub(crate) fn clean_prompt(text: &str) -> String {
    unify_breaks(text)
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

impl Field {
    fn new(id: FieldId, label: &str, kind: FieldKind, look: Look) -> Self {
        Self {
            id,
            label: label.to_owned(),
            kind,
            edit: LineEdit::default(),
            editor: TextEditor::default(),
            opened: String::new(),
            error: None,
            note: None,
            placeholder: None,
            suffix: None,
            selected: 0,
            initial: 0,
            disabled: Vec::new(),
            touched: false,
            look,
            drop: super::dropdown::Dropdown::default(),
            locked: false,
            suggest: crate::dir_suggest::DirSuggest::default(),
        }
    }

    /// A text field holding `value`, showing `placeholder` while empty.
    pub fn text(id: FieldId, label: &str, value: Option<&str>, look: Look) -> Self {
        // Model and Effort are text with a popup of the CLI's list (UI §4.4.1).
        let kind = match id {
            FieldId::Model | FieldId::Effort => FieldKind::Dropdown,
            _ => FieldKind::Text,
        };
        Self {
            edit: LineEdit::new(value.unwrap_or_default()),
            ..Self::new(id, label, kind, look)
        }
    }

    /// A multi-line prompt field.
    pub fn prompt(label: &str, value: Option<&str>, look: Look) -> Self {
        let mut f = Self::new(FieldId::Prompt, label, FieldKind::Prompt, look);
        f.set_prompt(value.unwrap_or_default());
        f
    }

    /// Makes `text` the prompt the form opened with.
    pub fn set_prompt(&mut self, text: &str) {
        self.editor = TextEditor::new(text);
        text.clone_into(&mut self.opened);
    }

    /// Its text; empty for choices.
    pub fn content(&self) -> &str {
        match self.kind {
            FieldKind::Prompt => self.editor.text(),
            _ => self.edit.text(),
        }
    }

    /// A digits-only field.
    pub fn count(id: FieldId, label: &str, value: &str, look: Look) -> Self {
        Self {
            edit: LineEdit::new(value),
            ..Self::new(id, label, FieldKind::Count, look)
        }
    }

    /// A checkbox, checked when `on`.
    pub fn check(id: FieldId, label: &str, on: bool, look: Look) -> Self {
        Self {
            initial: usize::from(on),
            ..Self::new(id, label, FieldKind::Check(on), look)
        }
    }

    /// Whether a checkbox is not as it was when the form opened.
    pub fn toggled(&self) -> bool {
        matches!(self.kind, FieldKind::Check(on) if usize::from(on) != self.initial)
    }

    /// A choice of `options`, `selected` chosen.
    pub fn choices(
        id: FieldId,
        label: &str,
        options: Vec<String>,
        selected: usize,
        look: Look,
    ) -> Self {
        Self {
            selected,
            initial: selected,
            ..Self::new(id, label, FieldKind::Choice(options), look)
        }
    }

    /// With a placeholder.
    pub fn with_placeholder(self, placeholder: Option<String>) -> Self {
        Self {
            placeholder,
            ..self
        }
    }

    /// The chosen entry's text; empty for a field that isn't a choice.
    pub fn choice(&self) -> &str {
        match &self.kind {
            FieldKind::Choice(options) => options.get(self.selected).map_or("", String::as_str),
            _ => "",
        }
    }

    /// The text trimmed, or `None` when blank: a blank field inherits.
    pub fn value(&self) -> Option<String> {
        let t = self.edit.text().trim();
        (!t.is_empty()).then(|| t.to_owned())
    }

    /// Rows the field takes on its own line and below: one, except the Colour row, which takes
    /// [`COLOUR_ROWS`] for its eight names. A prompt's box is sized by the form's layout.
    pub fn height(&self) -> u16 {
        if self.id == FieldId::Colour {
            COLOUR_ROWS
        } else {
            1
        }
    }

    /// Whether tab stops here.
    pub fn focusable(&self) -> bool {
        self.kind != FieldKind::ReadOnly && !self.locked
    }

    /// Whether it holds text typed in place on one line.
    fn is_text(&self) -> bool {
        matches!(
            self.kind,
            FieldKind::Text | FieldKind::Count | FieldKind::Dropdown
        )
    }

    /// Applies an editing key; `true` when the value changed.
    pub fn apply(&mut self, a: Action) -> bool {
        if let FieldKind::Choice(options) = &self.kind {
            let n = options.len();
            if n == 0 {
                return false;
            }
            return match a {
                Action::Left => self.cycle(n, n - 1),
                Action::Right => self.cycle(n, 1),
                _ => false,
            };
        }
        if let FieldKind::Check(on) = self.kind {
            let toggles = a == Action::Char(' ');
            self.kind = FieldKind::Check(on ^ toggles);
            return toggles;
        }
        if !self.is_text() {
            return false;
        }
        let before = self.edit.text().to_owned();
        match a {
            Action::Char(c) => self.type_char(c),
            Action::Backspace => self.edit.backspace(),
            Action::DeleteForward => self.edit.delete(),
            Action::Left => self.edit.left(),
            Action::Right => self.edit.right(),
            Action::Home => self.edit.home(),
            Action::End => self.edit.end(),
            _ => {}
        }
        self.changed(&before)
    }

    /// Pastes `text`: one-line fields turn line breaks and tabs into spaces, counts keep
    /// digits; `true` when the value changed.
    pub fn paste(&mut self, text: &str) -> bool {
        let unified = unify_breaks(text);
        let clean: String = match self.kind {
            FieldKind::Text | FieldKind::Dropdown => unified
                .chars()
                .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
                .filter(|c| !c.is_control())
                .collect(),
            FieldKind::Count => unified.chars().filter(char::is_ascii_digit).collect(),
            FieldKind::Choice(_)
            | FieldKind::Check(_)
            | FieldKind::Prompt
            | FieldKind::ReadOnly => return false,
        };
        let before = self.edit.text().to_owned();
        self.edit.insert_str(&clean);
        self.changed(&before)
    }

    fn type_char(&mut self, c: char) {
        let ok = match self.kind {
            FieldKind::Count => c.is_ascii_digit(),
            _ => !c.is_control(),
        };
        if ok {
            self.edit.insert(c);
        }
    }

    fn changed(&mut self, before: &str) -> bool {
        let changed = self.edit.text() != before;
        self.touched |= changed;
        changed
    }

    /// Steps `by` (mod `n`) to the next entry that isn't disabled.
    fn cycle(&mut self, n: usize, by: usize) -> bool {
        let next = (1..n)
            .map(|k| (self.selected + k * by) % n)
            .find(|i| !self.disabled.contains(i));
        match next {
            Some(i) => {
                self.selected = i;
                self.touched = true;
                true
            }
            None => false,
        }
    }
}
