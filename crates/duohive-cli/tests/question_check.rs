//! DuoHive types nothing while the CLI asks you something (TD §5.5).

#![allow(clippy::unwrap_used, reason = "test-only helpers")]

use std::path::Path;

use duohive_cli::{ClaudeAdapter, OpencodeAdapter};
use duohive_core::adapter::CliAdapter;

/// The recorded screens in `dir` that read as a question, by name.
fn questions(cli: &dyn CliAdapter, dir: &str) -> Vec<String> {
    let asks = cli.question_check().unwrap();
    let screens = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(dir)
        .join("screens");
    let mut found: Vec<String> = std::fs::read_dir(screens)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| asks(&std::fs::read_to_string(p).unwrap()))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// Every prompt of each version is seen, and nothing else is: at rest, working, OpenCode's `/status`.
#[test]
fn only_the_recorded_prompts_are_questions() {
    let claude: &dyn CliAdapter = &ClaudeAdapter;
    let opencode: &dyn CliAdapter = &OpencodeAdapter;
    for (cli, dir, want) in [
        (
            claude,
            "claude/2.1.358",
            &[
                "approval-narrow",
                "approval-second-choice",
                "background-agent-approval",
                "plan-approval",
                "question-narrow",
                "question-own-answer",
                "question-submit",
                "question-tabs",
            ][..],
        ),
        (
            claude,
            "claude/2.1.288",
            // A menu you left open counts too: `Enter` would choose from it.
            &[
                "approval-write",
                "approval-write-2",
                "mcp-list",
                "model-picker",
                "model-picker-opus",
                "startup-trust",
            ],
        ),
        (
            opencode,
            "opencode/2.7.0",
            &[
                "approval-fullscreen",
                "approval-narrow",
                "background-subagent-approval",
                "question-own-answer",
                "question-submit",
                "question-tabs",
                "reject-note",
            ],
        ),
        (
            opencode,
            "opencode/2.0.29",
            &[
                "approval-always-selected",
                "approval-shell",
                "approval-write",
                "evaluate-hook-reprompts-after-always",
                "g1-approval-shell",
                "g1-approval-write",
                "g1-question",
                "question-form",
            ],
        ),
    ] {
        assert_eq!(questions(cli, dir), want, "{dir}");
    }
}

/// What you or the agent wrote above, or in, the input box is not a question.
#[test]
fn text_that_quotes_a_prompt_is_not_a_question() {
    let rule = "─".repeat(40);
    let claude = ClaudeAdapter.question_check().unwrap();
    for text in ["Press esc to cancel", "Do you want to go?\n  ❯ 1. Yes"] {
        let screen = format!("⏺ {text}\n\n{rule}\n❯ {text}\n{rule}\n  ? for shortcuts\n");
        assert!(!claude(&screen), "{screen}");
    }
    let opencode = OpencodeAdapter.question_check().unwrap();
    let quoted = "△ Permission required\n  Questions\n  enter confirm  esc dismiss";
    let screen = format!(
        "  {quoted}\n\n  ┃\n  ┃  {quoted}\n  ┃  Build\n  ╹{}\n  /tmp  ctrl+p commands\n",
        "▀".repeat(40)
    );
    assert!(!opencode(&screen), "{screen}");
}

/// The row below the input box names the working directory, which can hold any text.
#[test]
fn a_directory_named_like_a_prompt_is_not_a_question() {
    let opencode = OpencodeAdapter.question_check().unwrap();
    for name in [
        "△ Permission required",
        "△ Reject permission",
        "enter confirm",
        "enter submit",
        "esc dismiss",
    ] {
        let border = "▀".repeat(40);
        let screen = format!("  ┃\n  ┃  Build\n  ╹{border}\n  /tmp/{name}  ctrl+p commands\n");
        assert!(!opencode(&screen), "{screen}");
        // The start screen has the directory on its last row.
        let screen = format!("  ┃\n  ╹{border}\n  ctrl+p commands\n\n  /tmp/{name}  2.7.0\n");
        assert!(!opencode(&screen), "{screen}");
        // A prompt below an input box still counts.
        let screen = format!("  ╹{border}\n  ┃  {name}\n  ┃\n");
        assert!(opencode(&screen), "{screen}");
    }
}
