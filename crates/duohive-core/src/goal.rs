//! Session goals (TD §5.9): an agent's own prompt, handed to its CLI's `/goal`.

/// Most characters a goal may have, for both CLIs: Claude Code's limit.
pub const GOAL_MAX_CHARS: usize = 4000;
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
    format!("/goal {}", goal.trim())
}

/// Why `goal` can't be a session goal (UI §4.4.1).
pub fn goal_text_error(goal: &str) -> Option<String> {
    let goal = goal.trim();
    if COMMAND_WORDS.iter().any(|w| goal.eq_ignore_ascii_case(w)) {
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
    fn set_command_trims_and_keeps_the_lines() {
        assert_eq!(
            set_command("  Ship it.\nThen stop.\n"),
            "/goal Ship it.\nThen stop."
        );
    }
}
