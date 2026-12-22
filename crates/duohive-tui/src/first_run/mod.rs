//! The first-run wizard (UI §4.3): three steps, shown while no org exists.

pub mod forms;
mod steps;

#[cfg(test)]
mod prompt_tests;
#[cfg(test)]
mod tests;

use duohive_core::adapter::CliPresence;
use duohive_core::cli_kind::CliKind;
use duohive_core::command::Command;

use crate::dir_suggest::DirSuggest;
use crate::forms::{LineEdit, PromptEditor, editor_layout};
use ratatui::layout::Rect;

pub use forms::{EngineeringForm, ProductForm, SquadForm, TeamRow};
pub(crate) use steps::ROLE_PROMPT;
pub use steps::{Outcome, build_input, errors, form_error, key, map_key, paste, refresh_suggest};

/// Which step the wizard shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Your name and Duo's CLI.
    You,
    /// The template list with its preview.
    Template,
    /// The chosen template's fields.
    Form,
}

/// The template chosen on step 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateChoice {
    /// A Generalist role under Duo.
    AgentSquad,
    /// A team with Backend, Frontend and QA.
    ProductTeam,
    /// Several teams, each Backend and QA.
    EngineeringOrg,
    /// Only you and Duo.
    Blank,
}

impl TemplateChoice {
    /// The choices, in the order the list shows them.
    pub const ALL: [TemplateChoice; 4] = [
        TemplateChoice::AgentSquad,
        TemplateChoice::ProductTeam,
        TemplateChoice::EngineeringOrg,
        TemplateChoice::Blank,
    ];

    /// Its name, as the list shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::AgentSquad => "Agent Squad",
            Self::ProductTeam => "Product Team",
            Self::EngineeringOrg => "Engineering Org",
            Self::Blank => "Blank",
        }
    }

    /// Its one-line description.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::AgentSquad => "a Generalist role; any free agent takes a task",
            Self::ProductTeam => "Backend · Frontend · QA, one agent each",
            Self::EngineeringOrg => "several teams, each Backend + QA",
            Self::Blank => "just you and Duo; build it yourself",
        }
    }
}

/// What a step's button does (UI §4.3, §4.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// The previous step.
    Back,
    /// The next step.
    Next,
    /// Make the org (first run).
    Create,
    /// Replace the org (replace mode).
    Replace,
    /// Leave DuoHive.
    Quit,
    /// Leave the wizard without changing anything (replace mode).
    Cancel,
}

/// The wizard's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstRun {
    /// The step shown.
    pub step: Step,
    /// Your name.
    pub you: LineEdit,
    /// Duo's CLI, and the default for every template.
    pub duo_cli: CliKind,
    /// The highlighted template.
    pub cursor: usize,
    /// The focused control: the step's fields, then its buttons.
    pub focus: usize,
    /// Agent Squad's answers.
    pub squad: SquadForm,
    /// Product Team's answers.
    pub product: ProductForm,
    /// Engineering Org's answers.
    pub engineering: EngineeringForm,
    /// `esc` on step 1 asked whether to quit.
    pub ask_quit: bool,
    /// The engine refused the last Create org.
    pub write_error: Option<String>,
    /// What CLI detection found.
    pub inventory: Vec<(CliKind, CliPresence)>,
    /// Replacing the org from Settings (UI §4.3): steps 2 and 3 only.
    pub replace: bool,
    /// The folder popup of the focused directory box (UI §4.4.1).
    pub suggest: DirSuggest,
    /// The Role prompt's editor, while it is open (UI §4.4.3).
    pub editor: Option<PromptEditor>,
    /// The screen the wizard is drawn on; set before each event.
    pub screen: Rect,
}

impl FirstRun {
    /// The wizard for `inventory`, with `your_name` filled in.
    pub fn new(inventory: Vec<(CliKind, CliPresence)>, your_name: Option<String>) -> Self {
        let duo_cli = first_found(&inventory);
        let your_name = your_name.unwrap_or_default();
        Self {
            step: Step::You,
            you: LineEdit::new(&your_name),
            duo_cli,
            cursor: 0,
            focus: 0,
            squad: SquadForm::new(duo_cli),
            product: ProductForm::new(duo_cli),
            engineering: EngineeringForm::new(duo_cli),
            ask_quit: false,
            write_error: None,
            inventory,
            replace: false,
            suggest: DirSuggest::default(),
            editor: None,
            screen: Rect::default(),
        }
    }

    /// The wizard in replace mode (UI §4.3): no step 1, since you and Duo are kept.
    pub fn replace(inventory: Vec<(CliKind, CliPresence)>, your_name: Option<String>) -> Self {
        let mut w = Self::new(inventory, your_name);
        w.replace = true;
        w.step = Step::Template;
        w
    }

    /// Where the open editor's text is drawn.
    pub fn editor_text_area(&self) -> Rect {
        editor_layout(self.screen, 0).text
    }

    /// The highlighted template.
    pub fn template(&self) -> TemplateChoice {
        TemplateChoice::ALL
            .get(self.cursor)
            .copied()
            .unwrap_or(TemplateChoice::AgentSquad)
    }

    /// Whether the CLI is installed, and so pickable in a radio. A replace has no
    /// inventory (detection ran at first run only), so both radios stay usable.
    pub fn available(&self, cli: CliKind) -> bool {
        self.inventory.is_empty()
            || self
                .inventory
                .iter()
                .any(|(k, p)| *k == cli && matches!(p, CliPresence::Found { .. }))
    }

    /// The version `cli` reported, when found.
    pub fn version(&self, cli: CliKind) -> Option<&str> {
        self.inventory.iter().find_map(|(k, p)| match p {
            CliPresence::Found { version } if *k == cli => Some(version.as_str()),
            _ => None,
        })
    }

    /// No supported CLI found: the blocking screen, not the wizard.
    pub fn blocked(&self) -> bool {
        !self.inventory.is_empty()
            && !self
                .inventory
                .iter()
                .any(|(_, p)| matches!(p, CliPresence::Found { .. }))
    }

    /// The controls before the buttons, for the current step.
    pub fn controls(&self) -> usize {
        match self.step {
            Step::You => 2,
            Step::Template => 1,
            Step::Form => match self.template() {
                TemplateChoice::AgentSquad => 5,
                TemplateChoice::ProductTeam => 6,
                TemplateChoice::EngineeringOrg => 2 * self.engineering.rows.len() + 3,
                TemplateChoice::Blank => 0,
            },
        }
    }

    /// The buttons, in focus order, for the current step.
    pub fn buttons(&self) -> &'static [&'static str] {
        match (self.step, self.replace) {
            (Step::You, _) => &["Next →", "Quit"],
            (Step::Template, true) => &["Next →", "Cancel"],
            (Step::Template, false) => &["← Back", "Next →", "Quit"],
            (Step::Form, true) => &["← Back", "Replace org", "Cancel"],
            (Step::Form, false) => &["← Back", "Create org", "Quit"],
        }
    }

    /// What each button does, matching [`FirstRun::buttons`].
    pub fn actions(&self) -> &'static [Button] {
        match (self.step, self.replace) {
            (Step::You, _) => &[Button::Next, Button::Quit],
            (Step::Template, true) => &[Button::Next, Button::Cancel],
            (Step::Template, false) => &[Button::Back, Button::Next, Button::Quit],
            (Step::Form, true) => &[Button::Back, Button::Replace, Button::Cancel],
            (Step::Form, false) => &[Button::Back, Button::Create, Button::Quit],
        }
    }

    /// The command the last button sends, when every answer is valid: Create org on
    /// a first run, Replace org in replace mode.
    pub fn command(&self) -> Option<Command> {
        let template = build_input(self)?;
        if self.replace {
            return Some(Command::NewOrgFromTemplate { template });
        }
        let your_name = trimmed(&self.you).map(ToOwned::to_owned);
        Some(Command::CreateOrg {
            template,
            your_name,
            duo_cli: self.duo_cli,
        })
    }
}

/// The first CLI found, else Claude Code (UI §4.3's fallback).
pub fn first_found(inventory: &[(CliKind, CliPresence)]) -> CliKind {
    CliKind::ALL
        .into_iter()
        .find(|k| {
            inventory
                .iter()
                .any(|(c, p)| c == k && matches!(p, CliPresence::Found { .. }))
        })
        .unwrap_or(CliKind::Claude)
}

/// `s` trimmed, or `None` when it is blank.
pub(crate) fn trimmed(edit: &LineEdit) -> Option<&str> {
    let text = edit.text().trim();
    (!text.is_empty()).then_some(text)
}
