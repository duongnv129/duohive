//! The list of a select (UI §4.4.1): the rows it shows, the highlight and what choosing takes.
//! A choice has fixed rows. Model and Effort list what the CLI offers and also take a typed
//! name: their text is the value, and a blank one inherits.

use std::collections::BTreeMap;

use duohive_core::adapter::ModelList;
use duohive_core::cli_kind::CliKind;

use super::INHERIT;
use super::field::{Field, FieldId, FieldKind};

/// Each CLI's list once read, or why it couldn't be (TD §5.2).
pub type Models = BTreeMap<CliKind, Result<ModelList, String>>;

/// Most rows a Model, Effort or Directory popup shows at once.
pub const VISIBLE_ROWS: usize = 6;
/// Why OpenCode's Effort is locked until a model is known (UI §4.4.1).
pub const EFFORT_NEEDS_MODEL: &str = "OpenCode sets effort per model · choose a model";

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropRow {
    /// `inherit: <value>`: clears the field.
    Inherit(String),
    /// A listed value.
    Option(String),
    /// `use "<typed>" as typed`: a value the list doesn't have.
    Typed(String),
}

impl DropRow {
    /// The row as drawn.
    pub fn label(&self) -> String {
        match self {
            Self::Inherit(l) | Self::Option(l) => l.clone(),
            Self::Typed(t) => format!("use \"{t}\" as typed"),
        }
    }
}

/// A select's list and its state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dropdown {
    /// The list is showing.
    pub open: bool,
    /// The highlighted row.
    pub cursor: usize,
    /// The list for the CLI this field resolves to.
    pub options: Vec<String>,
    /// The CLI's list has not arrived yet.
    pub loading: bool,
    /// The text when the list opened; `esc` puts it back.
    pub before: String,
    /// Nothing was typed since the list opened, so all of it shows.
    pub whole: bool,
    /// The last typed name that isn't listed, so stepping past it can come back.
    pub typed: Option<String>,
}

impl Field {
    /// The rows of its list. For a Model or Effort: inherit, the listed names (those holding
    /// the typed text, once something is typed), and a typed name that isn't listed.
    pub fn drop_rows(&self) -> Vec<DropRow> {
        if let FieldKind::Choice(options) = &self.kind {
            return options
                .iter()
                .map(|o| match o.starts_with(INHERIT) {
                    true => DropRow::Inherit(o.clone()),
                    false => DropRow::Option(o.clone()),
                })
                .collect();
        }
        let text = self.edit.text().trim();
        let whole = !self.drop.open || self.drop.whole;
        let needle = if whole {
            String::new()
        } else {
            text.to_lowercase()
        };
        let inherit = self
            .placeholder
            .clone()
            .unwrap_or_else(|| "inherit".to_owned());
        let listed = self.drop.options.iter();
        let kept = self.drop.typed.as_deref().filter(|_| whole);
        let typed = [Some(text), kept]
            .into_iter()
            .flatten()
            .find(|t| self.is_typed(t));
        std::iter::once(DropRow::Inherit(inherit))
            .chain(
                listed
                    .filter(|o| o.to_lowercase().contains(&needle))
                    .cloned()
                    .map(DropRow::Option),
            )
            .chain(typed.map(|t| DropRow::Typed(t.to_owned())))
            .collect()
    }

    /// Whether `text` is a name the list doesn't have.
    fn is_typed(&self, text: &str) -> bool {
        !text.is_empty() && !self.drop.options.iter().any(|o| o == text)
    }

    /// The row of the value it has.
    fn value_row(&self) -> usize {
        if let FieldKind::Choice(_) = self.kind {
            return self.selected;
        }
        let text = self.edit.text().trim();
        self.drop_rows()
            .iter()
            .position(|r| match r {
                DropRow::Inherit(_) => text.is_empty(),
                DropRow::Option(o) | DropRow::Typed(o) => o == text,
            })
            .unwrap_or(0)
    }

    /// Whether row `i` can't be chosen now.
    pub fn drop_disabled(&self, i: usize) -> bool {
        self.disabled.contains(&i)
    }

    /// Opens the list on the value it has.
    pub(super) fn drop_open(&mut self) {
        self.edit.text().clone_into(&mut self.drop.before);
        self.drop.open = true;
        self.drop.whole = true;
        self.drop.cursor = self.value_row();
    }

    /// Closes the list; `restore` puts back the text it opened with.
    pub(super) fn drop_close(&mut self, restore: bool) {
        self.drop.open = false;
        if restore {
            self.edit = super::LineEdit::new(&self.drop.before);
        }
    }

    /// Moves the highlight, staying inside the rows.
    pub(super) fn drop_move(&mut self, down: bool) {
        let last = self.drop_rows().len().saturating_sub(1);
        self.drop.cursor = if down {
            (self.drop.cursor + 1).min(last)
        } else {
            self.drop.cursor.saturating_sub(1)
        };
    }

    /// Narrows the list to the typed text and highlights its best match: that name, else the
    /// first row after `inherit`.
    pub(super) fn drop_filter(&mut self) {
        self.drop.whole = false;
        let text = self.edit.text().trim();
        let rows = self.drop_rows();
        let exact = |r: &DropRow| matches!(r, DropRow::Option(o) if o == text);
        self.drop.cursor = if text.is_empty() {
            0
        } else {
            let best = rows.iter().position(exact).unwrap_or(1);
            best.min(rows.len().saturating_sub(1))
        };
    }

    /// The next or previous value, round the list; `true` when it changed.
    pub(super) fn drop_step(&mut self, forward: bool) -> bool {
        let rows = self.drop_rows();
        let n = rows.len();
        let by = if forward { 1 } else { n.saturating_sub(1) };
        if let FieldKind::Choice(_) = self.kind {
            return self.cycle(n, by);
        }
        let now = self.value_row();
        let next = (now + by) % n.max(1);
        self.edit.text().clone_into(&mut self.drop.before);
        next != now && self.take(rows.get(next))
    }

    /// Takes the highlighted row and closes the list; `false`, the list still open, for one
    /// that can't be chosen now.
    pub(super) fn drop_choose(&mut self) -> bool {
        let at = self.drop.cursor;
        if self.drop_disabled(at) {
            return false;
        }
        if let FieldKind::Choice(_) = self.kind {
            self.selected = at;
            self.touched = true;
        } else {
            self.take(self.drop_rows().get(at));
        }
        self.drop.open = false;
        true
    }

    /// Makes `row` the text, remembering a typed name it replaces.
    fn take(&mut self, row: Option<&DropRow>) -> bool {
        let Some(row) = row else {
            return false;
        };
        if self.is_typed(self.drop.before.trim()) {
            self.drop.typed = Some(self.drop.before.trim().to_owned());
        }
        self.edit = super::LineEdit::new(match row {
            DropRow::Inherit(_) => "",
            DropRow::Option(o) | DropRow::Typed(o) => o,
        });
        self.touched = true;
        true
    }

    /// Keeps the highlight on its row after the list changed under it.
    fn relist(&mut self) {
        if self.drop.open && self.drop.whole {
            self.drop.cursor = self.value_row();
        } else if self.drop.open {
            self.drop_filter();
        }
    }
}

/// The CLI a choice names, with or without the `inherit: ` lead.
pub fn cli_of(choice: &str) -> Option<CliKind> {
    let name = choice.strip_prefix(INHERIT).unwrap_or(choice);
    CliKind::ALL.into_iter().find(|c| c.display() == name)
}

/// The text after `inherit: `, which is the value the field would inherit.
fn inherited(f: &Field) -> Option<String> {
    f.placeholder
        .as_deref()
        .and_then(|p| p.strip_prefix(INHERIT))
        .map(str::to_owned)
}

/// Sets the Model and Effort lists from `models` for the CLI the form resolves to. `model_changed`
/// clears an Effort the new model doesn't offer.
pub(super) fn refresh(
    fields: &mut [Field],
    models: &Models,
    cli: Option<CliKind>,
    model_changed: bool,
) {
    let entry = cli.and_then(|c| models.get(&c).map(|r| (c, r)));
    let list: Option<&ModelList> = entry.and_then(|(_, r)| r.as_ref().ok());
    let model = fields
        .iter()
        .find(|f| f.id == FieldId::Model)
        .and_then(|f| f.value().or_else(|| inherited(f)));
    for f in fields.iter_mut() {
        let listed = f.drop.options.clone();
        match f.id {
            FieldId::Model => {
                f.drop.options = list.map(|l| l.models.clone()).unwrap_or_default();
                f.drop.loading = cli.is_some() && entry.is_none();
                f.note = match entry {
                    Some((c, Err(_))) => Some(format!(
                        "✕ couldn't list {}'s models · type a name or keep inherit",
                        c.binary()
                    )),
                    _ => None,
                };
            }
            FieldId::Effort => {
                let per_model = cli == Some(CliKind::Opencode);
                f.drop.options = match (list, per_model, &model) {
                    (Some(l), false, _) => l.efforts.clone(),
                    (Some(l), true, Some(m)) => l.variants.get(m).cloned().unwrap_or_default(),
                    _ => Vec::new(),
                };
                f.locked = per_model && model.is_none();
                f.note = f.locked.then(|| EFFORT_NEEDS_MODEL.to_owned());
                if f.locked {
                    f.drop.open = false;
                }
                if model_changed
                    && !f.drop.options.is_empty()
                    && f.value().is_some_and(|v| !f.drop.options.contains(&v))
                {
                    f.edit = super::LineEdit::new("");
                }
            }
            _ => {}
        }
        if f.drop.options != listed {
            f.relist();
        }
    }
}
