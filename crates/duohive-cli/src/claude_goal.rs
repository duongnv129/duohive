//! What Claude Code's screen and hooks say about its session goal (TD §5.9).

use duohive_core::adapter::GoalSignal;
use duohive_core::goal::is_command_word;

const ACHIEVED: &str = "✔ Goal achieved";
const GIVEN_UP: &str = "✘ Goal couldn't be achieved";

/// The goal a prompt sets: typed at rest it arrives as `/goal …`, queued during a
/// turn as `Goal set: …` (spike G1).
pub(crate) fn prompt_goal(prompt: &str) -> Option<GoalSignal> {
    let goal = prompt
        .strip_prefix("/goal ")
        .filter(|g| !is_command_word(g))
        .or_else(|| prompt.strip_prefix("Goal set: "))?;
    (!goal.trim().is_empty()).then_some(GoalSignal::Active)
}

/// The goal shown at rest: the `footer` below the input box names one that is still
/// set; otherwise a verdict since the last prompt `above` the box says how it ended.
pub(crate) fn screen_goal(above: &[&str], footer: &[&str]) -> Option<GoalSignal> {
    let in_footer = |text: &str| footer.iter().any(|l| l.contains(text));
    if in_footer("/goal active") {
        return Some(GoalSignal::Active);
    }
    if in_footer("/goal paused") {
        return Some(GoalSignal::Paused);
    }
    let since = above.iter().rposition(|l| l.starts_with('❯')).unwrap_or(0);
    let turn = &above[since..];
    let at = turn
        .iter()
        .rposition(|l| l.starts_with(ACHIEVED) || l.starts_with(GIVEN_UP))?;
    if turn[at].starts_with(ACHIEVED) {
        return Some(GoalSignal::Met);
    }
    let reason: Vec<&str> = turn[at + 1..]
        .iter()
        .take_while(|l| l.starts_with(char::is_whitespace))
        .map(|l| l.trim())
        .collect();
    Some(GoalSignal::Ended {
        reason: reason.join(" "),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use duohive_core::adapter::{CliAdapter, GoalSignal, Interrupt, ScreenState};
    use duohive_core::launch::Key;
    use serde_json::json;

    use crate::claude::ClaudeAdapter;

    fn fixture(name: &str) -> String {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/claude/goal");
        std::fs::read_to_string(format!("{dir}/{name}.txt")).unwrap()
    }

    fn goal(screen: &str) -> Option<GoalSignal> {
        ClaudeAdapter.read_screen(screen).goal
    }

    #[test]
    fn a_goal_in_the_footer_is_active_only_at_rest() {
        assert_eq!(goal(&fixture("active-at-rest")), Some(GoalSignal::Active));
        let working = ClaudeAdapter.read_screen(&fixture("active-working"));
        assert_eq!(working.state, Some(ScreenState::Busy));
        assert_eq!(working.goal, None);
    }

    #[test]
    fn a_paused_goal_in_the_footer_is_paused() {
        let paused = fixture("active-at-rest").replace("/goal active", "/goal paused");
        assert_eq!(goal(&paused), Some(GoalSignal::Paused));
    }

    #[test]
    fn an_achieved_line_is_met() {
        assert_eq!(goal(&fixture("met")), Some(GoalSignal::Met));
    }

    #[test]
    fn a_given_up_goal_is_ended_with_its_reason() {
        let Some(GoalSignal::Ended { reason }) = goal(&fixture("failed")) else {
            panic!("not ended");
        };
        assert!(
            reason.starts_with("The condition requires the file /nonexistent/x to exist, and"),
            "{reason}"
        );
        assert!(reason.ends_with("not creating it, holds."), "{reason}");
        assert!(!reason.contains("  ") && !reason.contains('\n'), "{reason}");
    }

    #[test]
    fn an_old_goal_line_above_a_new_prompt_is_not_met() {
        for (name, line) in [("met", "✻ Baked for"), ("failed", "✻ Crunched for")] {
            let later = fixture(name).replace(line, &format!("❯ hi\n\n⏺ Hello.\n\n{line}"));
            assert_eq!(goal(&later), None, "{name}");
        }
    }

    #[test]
    fn a_reply_that_quotes_a_goal_line_is_not_a_verdict() {
        let quoted = fixture("met").replace("✔ Goal achieved", "  ✔ Goal achieved");
        assert_eq!(goal(&quoted), None);
    }

    #[test]
    fn a_prompt_that_sets_a_goal_is_active() {
        let signal = |event: &str, prompt: &str| {
            ClaudeAdapter.goal_signal(event, &json!({ "prompt": prompt }))
        };
        for prompt in ["/goal ship it", "Goal set: ship it"] {
            assert_eq!(signal("busy", prompt), Some(GoalSignal::Active), "{prompt}");
        }
        for prompt in ["ship it", "/goal", "/goal clear", "/goals x", ""] {
            assert_eq!(signal("busy", prompt), None, "{prompt}");
        }
        assert_eq!(signal("turn-end", "/goal ship it"), None);
        assert_eq!(ClaudeAdapter.goal_signal("busy", &json!({})), None);
    }

    #[test]
    fn interrupt_is_one_escape() {
        assert_eq!(
            ClaudeAdapter.interrupt(),
            Interrupt {
                key: Key::Escape,
                presses: 1,
                gap: Duration::ZERO,
            }
        );
    }
}
