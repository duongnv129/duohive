//! Session goals (TD §5.9): an agent's own prompt, handed to its CLI's `/goal`.

use serde::{Deserialize, Serialize};

use crate::names::AgentName;

/// How far an agent's goal is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalState {
    /// To be set in the session.
    Pending,
    /// Set, and not known to be over.
    Active,
    /// Met or given up on: not set again until its text changes.
    Ended,
    /// Taken off the agent, but the session may still have it.
    Removed,
}

impl GoalState {
    /// Its stable stored word.
    pub fn word(self) -> &'static str {
        match self {
            GoalState::Pending => "pending",
            GoalState::Active => "active",
            GoalState::Ended => "ended",
            GoalState::Removed => "removed",
        }
    }

    /// The state a stored word names.
    pub fn parse(word: &str) -> Option<GoalState> {
        [
            GoalState::Pending,
            GoalState::Active,
            GoalState::Ended,
            GoalState::Removed,
        ]
        .into_iter()
        .find(|s| s.word() == word)
    }
}

/// An agent's goal as saved in `state.db` (TD §5.9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalRow {
    /// Whose goal.
    pub agent: AgentName,
    /// The hash of its text, so a changed text is a new goal.
    pub hash: String,
    /// How far it is.
    pub state: GoalState,
    /// Why the CLI gave up on it.
    pub reason: Option<String>,
}

/// Most characters a goal may have, for both CLIs: Claude Code's limit.
pub const GOAL_MAX_CHARS: usize = 4000;
/// What starts every goal command.
const GOAL_COMMAND: &str = "/goal ";
/// What removes a session's goal.
pub const CLEAR_COMMAND: &str = "/goal clear";
/// Texts that `/goal` reads as a command instead of a goal.
const COMMAND_WORDS: [&str; 8] = [
    "clear", "stop", "off", "reset", "none", "cancel", "pause", "resume",
];

/// The goal a prompt gives: its trimmed text when it is used as one (`on`) and not blank.
pub fn goal_of(on: bool, prompt: Option<&str>) -> Option<&str> {
    prompt.map(str::trim).filter(|p| on && !p.is_empty())
}

/// What sets `goal` in a session, replacing the one it has.
pub fn set_command(goal: &str) -> String {
    format!("{GOAL_COMMAND}{}", goal.trim())
}

/// The part of `text` to type as keys, and the part to paste: a CLI that folds a long paste
/// into a placeholder reads a `/goal` inside it as an ordinary prompt (spike G3).
pub fn typed_part(text: &str) -> (&str, &str) {
    match text.strip_prefix(GOAL_COMMAND) {
        Some(rest) => (GOAL_COMMAND, rest),
        None => ("", text),
    }
}

/// Whether `/goal <text>` would be read as a command instead of a goal.
pub fn is_command_word(text: &str) -> bool {
    COMMAND_WORDS
        .iter()
        .any(|w| text.trim().eq_ignore_ascii_case(w))
}

/// Why `goal` can't be a session goal (UI §4.4.1).
pub fn goal_text_error(goal: &str) -> Option<String> {
    let goal = goal.trim();
    if is_command_word(goal) {
        return Some(format!("\"{goal}\" is a /goal command, not a goal"));
    }
    let n = goal.chars().count();
    (n > GOAL_MAX_CHARS).then(|| format!("a goal has at most {GOAL_MAX_CHARS} characters ({n})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_that_is_a_command_word_is_refused() {
        for w in [
            "clear", " Stop ", "OFF", "reset", "none", "cancel", "pause", "resume",
        ] {
            assert_eq!(
                goal_text_error(w),
                Some(format!("\"{}\" is a /goal command, not a goal", w.trim()))
            );
        }
        assert_eq!(goal_text_error("clear the backlog"), None);
    }

    #[test]
    fn a_goal_has_at_most_4000_characters() {
        assert_eq!(goal_text_error(&"é".repeat(GOAL_MAX_CHARS)), None);
        assert_eq!(goal_text_error(&format!("  {}\n", "é".repeat(4000))), None);
        assert_eq!(
            goal_text_error(&"é".repeat(4001)).as_deref(),
            Some("a goal has at most 4000 characters (4001)")
        );
    }

    #[test]
    fn only_a_goal_command_is_typed() {
        assert_eq!(
            typed_part("/goal Ship it.\nNow."),
            ("/goal ", "Ship it.\nNow.")
        );
        assert_eq!(typed_part(CLEAR_COMMAND), ("/goal ", "clear"));
        assert_eq!(typed_part("Read /goal now"), ("", "Read /goal now"));
        assert_eq!(typed_part("/goals list"), ("", "/goals list"));
    }

    #[test]
    fn set_command_trims_and_keeps_the_lines() {
        assert_eq!(
            set_command("  Ship it.\nThen stop.\n"),
            "/goal Ship it.\nThen stop."
        );
    }
}
