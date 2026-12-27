//! A question on the screen holds text back from a working agent (TD §5.9).

use duohive_cli::{ClaudeAdapter, OpencodeAdapter};
use duohive_core::adapter::CliAdapter;

#[test]
fn an_open_approval_is_a_question_and_a_turn_is_not() {
    let screen = |dir: &str, name: &str| {
        let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        std::fs::read_to_string(format!("{fixtures}/{dir}/screens/{name}.txt")).unwrap()
    };
    let clis: [(&dyn CliAdapter, &str); 3] = [
        (&ClaudeAdapter, "claude/2.1.288"),
        (&OpencodeAdapter, "opencode/1.18.34"),
        (&OpencodeAdapter, "opencode/2.0.29"),
    ];
    for (cli, dir) in clis {
        let asks = cli.question_check().unwrap();
        assert!(asks(&screen(dir, "approval-write")), "{dir}");
        assert!(!asks(&screen(dir, "working-1")), "{dir}");
        assert!(!asks(&screen(dir, "at-rest-after-turn")), "{dir}");
    }
}
