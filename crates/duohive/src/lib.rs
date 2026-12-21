//! DuoHive binary internals: argument parsing, start-up and logging, the `hook`
//! subcommand, the hook listener, the fake agent, the headless system and the bench.

pub mod args;
pub mod bench;
pub mod fake_agent;
pub mod git;
pub mod hook_cmd;
pub mod hook_listener;
pub mod local_time;
pub mod logging;
pub mod mcp_cmd;
pub mod notifier;
pub mod real_ports;
pub mod startup;
pub mod stats_cmd;
pub mod system;

/// The longest `run.sock` line (without its newline), shared by `duohive hook`
/// (which shrinks a payload to fit) and the listener (which drops longer lines).
pub const MAX_HOOK_LINE: usize = 1024 * 1024;

#[cfg(test)]
mod stats_cmd_tests;
