//! `Use as` over an agent's prompt (UI §4.4.1): whether the prompt is its session goal, the
//! hint for writing one, and what saving does to the goal.

use duohive_core::goal::goal_of;
use duohive_core::names::AgentName;
use duohive_core::org::{Fields, Org};
use duohive_core::status::AgentState;

use super::{Field, FieldId, Form, Look, Target};

const LABEL: &str = "Use as";
/// What a prompt can be used as; [`choice_of`] is the place of each.
const USES: [&str; 2] = ["prompt", "session goal"];
const HINT: &str = "say when it is done, and a limit: \"or stop after 20 turns\"";
/// The prompt box's title without and with a goal.
pub(super) const OWN_PROMPT: &str = "Own prompt";
const SESSION_GOAL: &str = "Session goal";
const OTHER_CHANGES: &str = "other changes apply on next start";

/// The agent a form edits, as it was when the form opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Saved {
    /// Its name; `None` for a new agent, which goes by the name typed.
    pub(super) name: Option<AgentName>,
    /// Its state now.
    pub(super) state: AgentState,
    /// Its own fields.
    pub(super) fields: Fields,
    /// Whether its prompt was its goal.
    pub(super) goal: bool,
}

/// The entry of [`USES`] for a prompt that is the goal, or isn't.
fn choice_of(goal: bool) -> usize {
    usize::from(goal)
}

/// The choice of what the prompt is used as.
pub(super) fn use_as(goal: bool, look: Look) -> Field {
    let uses = USES.map(str::to_owned).to_vec();
    Field::choices(FieldId::Goal, LABEL, uses, choice_of(goal), look)
}

/// UI §4.4.1's table: what saving does, or `None` when the goal doesn't change.
pub(super) fn save_line(
    agent: &AgentName,
    state: AgentState,
    was: Option<&str>,
    now: Option<&str>,
) -> Option<String> {
    if was == now {
        return None;
    }
    if now.is_none() {
        return state
            .is_running()
            .then(|| format!("saving clears {agent}'s goal"));
    }
    Some(match state {
        AgentState::Stopped | AgentState::Errored => {
            format!("{agent} starts on this goal at its next start")
        }
        AgentState::Finished => format!("{agent} is finished: saving starts it on this goal"),
        AgentState::Idle => format!("{agent} is idle: saving starts it on this goal"),
        AgentState::Starting => format!("{agent} is starting: this goal is set when it is ready"),
        AgentState::Working => {
            format!("{agent} is working: saving stops its turn and sets this goal")
        }
        AgentState::Waiting => {
            format!("{agent} is waiting on you: this goal is set after you answer")
        }
    })
}

impl Form {
    /// Whether the prompt is used as the session goal; false for a form without that choice.
    pub(super) fn goal_on(&self) -> bool {
        self.field(FieldId::Goal)
            .is_some_and(|f| f.selected == choice_of(true))
    }

    /// Uses the prompt as proposed on a card (UI §4.6); that is how the form starts.
    pub(super) fn with_goal(mut self, on: bool, org: &Org) -> Self {
        if let Some(f) = self.field_mut(FieldId::Goal) {
            f.selected = choice_of(on);
            f.initial = f.selected;
        }
        self.revalidate(org);
        self
    }

    /// `agent` is in `state` now: what saving does may differ.
    pub(crate) fn sync_agent_state(&mut self, agent: &AgentName, state: AgentState) {
        if let Some(saved) = self.saved.as_mut()
            && saved.name.as_ref() == Some(agent)
        {
            saved.state = state;
            self.sync_goal();
        }
    }

    /// The box's title, the hint and the lines above the buttons follow the form.
    pub(super) fn sync_goal(&mut self) {
        if self.field(FieldId::Goal).is_none() {
            return;
        }
        let on = self.goal_on();
        if let Some(f) = self.field_mut(FieldId::Goal) {
            f.note = on.then(|| HINT.to_owned());
        }
        if let Some(f) = self.field_mut(FieldId::Prompt) {
            f.label = if on { SESSION_GOAL } else { OWN_PROMPT }.to_owned();
        }
        // A card's new agent keeps its task there.
        let Some(saved) = &self.saved else {
            return;
        };
        let now = self.fields_value();
        self.goal_line = self.saved_name().and_then(|name| {
            save_line(
                &name,
                saved.state,
                goal_of(saved.goal, saved.fields.prompt.as_deref()),
                goal_of(on, now.prompt.as_deref()),
            )
        });
        self.footer = match (&saved.name, &self.goal_line) {
            (Some(name), None) if saved.state.is_running() => {
                Some(format!("{name} is running: changes apply on next start"))
            }
            (Some(_), Some(_)) if saved.state.is_running() && others_changed(saved, &now, on) => {
                Some(OTHER_CHANGES.to_owned())
            }
            _ => None,
        };
    }

    fn saved_name(&self) -> Option<AgentName> {
        match &self.target {
            Target::EditAgent(name) => Some(name.clone()),
            _ => AgentName::parse(self.field(FieldId::Name)?.edit.text()).ok(),
        }
    }
}

/// Whether more than the goal changed. A prompt used as the goal is the goal; one that no
/// longer is goes back to the instructions, so its edits count.
fn others_changed(saved: &Saved, now: &Fields, on: bool) -> bool {
    let instructions = !on && now.prompt.is_some() && now.prompt != saved.fields.prompt;
    let was = Fields {
        prompt: now.prompt.clone(),
        ..saved.fields.clone()
    };
    was != *now || instructions
}
