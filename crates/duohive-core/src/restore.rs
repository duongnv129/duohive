//! Types for picking up after a restart (TD §5.7).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::org::NodeKey;
use crate::status::AgentState;

/// How many agents are resumed at once.
pub const RESTORE_BATCH: usize = 3;

/// The state an agent was in when its window was found gone at start-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterruptedFrom {
    /// It was starting.
    Starting,
    /// It was working.
    Working,
    /// It was waiting for the user.
    Waiting,
}

impl InterruptedFrom {
    /// The mark for a running agent in `state`; `None` for states that are not resumed.
    pub fn of(state: AgentState) -> Option<Self> {
        match state {
            AgentState::Starting => Some(Self::Starting),
            AgentState::Working => Some(Self::Working),
            AgentState::Waiting => Some(Self::Waiting),
            _ => None,
        }
    }

    /// The word stored and shown.
    pub fn word(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Working => "working",
            Self::Waiting => "waiting",
        }
    }

    /// The mark for a stored word; `None` for an unknown one.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "starting" => Some(Self::Starting),
            "working" => Some(Self::Working),
            "waiting" => Some(Self::Waiting),
            _ => None,
        }
    }
}

/// What the org pane remembers between runs: its folds and the selected row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewState {
    /// The folded nodes.
    pub folded: BTreeSet<NodeKey>,
    /// The selected row.
    pub selected: NodeKey,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            folded: BTreeSet::new(),
            selected: NodeKey::Duo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::{AgentName, NodeName};

    #[test]
    fn of_marks_only_working_waiting_and_starting() {
        assert_eq!(
            InterruptedFrom::of(AgentState::Working),
            Some(InterruptedFrom::Working)
        );
        assert_eq!(
            InterruptedFrom::of(AgentState::Waiting),
            Some(InterruptedFrom::Waiting)
        );
        assert_eq!(
            InterruptedFrom::of(AgentState::Starting),
            Some(InterruptedFrom::Starting)
        );
        for s in [
            AgentState::Stopped,
            AgentState::Idle,
            AgentState::Finished,
            AgentState::Errored,
        ] {
            assert_eq!(InterruptedFrom::of(s), None, "{s:?}");
        }
    }

    #[test]
    fn word_and_parse_round_trip() {
        for m in [
            InterruptedFrom::Starting,
            InterruptedFrom::Working,
            InterruptedFrom::Waiting,
        ] {
            assert_eq!(InterruptedFrom::parse(m.word()), Some(m));
        }
        assert_eq!(InterruptedFrom::parse("idle"), None);
    }

    #[test]
    fn view_state_serde_round_trips() {
        let v = ViewState {
            folded: BTreeSet::from([NodeKey::Team(NodeName::parse("Web").unwrap())]),
            selected: NodeKey::Agent(AgentName::parse("Ada").unwrap()),
        };
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<ViewState>(&json).unwrap(), v);
        assert_eq!(ViewState::default().selected, NodeKey::Duo);
    }
}
