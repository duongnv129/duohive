//! `duohive bench-agent [--no-hooks] [--ignore-input] [--mcp-script <path>]
//! [--task <text>]`: a fake agent CLI for the bench, the e2e tests and CI
//! (`duohive_cli::fake::FakeCliAdapter` launches it).
//!
//! It fires `session-start` and shows its prompt `❯ `; a task runs as the first
//! turn; then each stdin line is a turn: `busy`, `working…` every 100 ms for 1 s
//! (3 s when the line holds `slow`, 30 s when it holds `long`), a reply,
//! `turn-end` with the reply, and the prompt again. With `--mcp-script`, a turn
//! the script answers makes its tool calls instead and replies its reply
//! ([`script`]). A turn whose text starts with `ask ` first asks: it shows
//! `allow? (y/n)` and fires `needs-input`, and the next line answers it.
//! `/goal <text>` runs one turn after another on the text, until it has run three
//! or another goal or `/goal clear` comes; each change is a `goal` event with its
//! status. A line that comes with an `Escape` ends the turn under way.
//! `/exit` (or the end of stdin) fires `session-end` and exits 0.
//! With `--ignore-input`, every other stdin line is dropped: a typed-in task is
//! never taken (P2-D11).
//! Hooks run `duohive hook` in order on a helper thread, so a slow hook never
//! stretches a turn; every payload carries `sent_at_ms`, the agent's clock.
//! With `--stamp-file`, every printed prompt appends the clock to that file:
//! the bench reads it as the screen-read path's `t0`.

use std::collections::{HashMap, VecDeque};
use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use self::script::{Script, Step};

mod script;

const PROMPT: &str = "❯ ";
const WORKING: &str = "working…";
const EXIT: &str = "/exit";
const SLOW_WORD: &str = "slow";
const LONG_WORD: &str = "long";
/// The reply of a turn cut short.
const INTERRUPTED: &str = "interrupted";
const ASK_PREFIX: &str = "ask ";
const ASKING: &str = "allow? (y/n)";
const GOAL_PREFIX: &str = "/goal ";
const GOAL_CLEAR: &str = "clear";
/// A goal is met after this many turns.
const GOAL_TURNS: u32 = 3;
const ESCAPE: char = '\u{1b}';
const TICK: Duration = Duration::from_millis(100);
const TURN: Duration = Duration::from_secs(1);
const SLOW_TURN: Duration = Duration::from_secs(3);
/// Holds an agent busy for a whole test; a stop meanwhile ends by the grace's kill.
const LONG_TURN: Duration = Duration::from_secs(30);

/// How the fake agent runs: `duohive bench-agent`'s flags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BenchAgentArgs {
    /// Fire hooks (unless `--no-hooks`).
    pub hooks: bool,
    /// Drop every stdin line but `/exit` (`--ignore-input`).
    pub ignore_input: bool,
    /// The first turn's task, verbatim.
    pub task: Option<String>,
    /// A script of tool calls to make through `duohive mcp` (`--mcp-script`).
    pub mcp_script: Option<PathBuf>,
    /// Append the time to this file whenever the prompt is printed
    /// (`--stamp-file`): the screen-read path's `t0`.
    pub stamp_file: Option<PathBuf>,
}

/// Runs the fake agent; `env` holds the process environment (`DUOHIVE_AGENT`
/// names the agent its hooks are for).
pub fn run_bench_agent(args: &BenchAgentArgs, env: &HashMap<String, String>) -> ExitCode {
    let agent = env.get("DUOHIVE_AGENT").filter(|a| !a.is_empty());
    let exe = std::env::current_exe().ok();
    let script = match &args.mcp_script {
        Some(path) => match Script::load(path, exe.as_deref(), env) {
            Ok(script) => Some(script),
            Err(e) => {
                show(&format!("bad --mcp-script: {e}\n"));
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };
    let hooks = match (args.hooks, agent, exe) {
        (true, Some(agent), Some(exe)) => Hooks::start(exe, agent.clone()),
        _ => Hooks::off(),
    };
    let mut agent = Agent {
        hooks,
        ignore_input: args.ignore_input,
        asked: None,
        script,
        stamp_file: args.stamp_file.clone(),
        input: Lines::stdin(),
        goal: None,
    };
    agent.hooks.fire("session-start", json!({}));
    show(PROMPT);
    let mut going = args.task.as_deref().is_none_or(|t| agent.task(t));
    while going {
        if agent.goal.is_some() && !agent.input.has_line() {
            agent.goal_turn();
            continue;
        }
        let Some(line) = agent.input.next() else {
            break;
        };
        going = agent.line(&line);
    }
    agent.hooks.fire("session-end", json!({}));
    agent.hooks.finish();
    ExitCode::SUCCESS
}

/// The lines typed in, read on a thread so a turn can be interrupted.
struct Lines {
    rx: mpsc::Receiver<String>,
    /// Lines that came during a turn.
    waiting: VecDeque<String>,
}

impl Lines {
    fn new(rx: mpsc::Receiver<String>) -> Self {
        Self {
            rx,
            waiting: VecDeque::new(),
        }
    }

    /// Stdin's lines; with no thread to read them there are none, as at its end.
    fn stdin() -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("bench-agent-stdin".to_owned())
            .spawn(move || {
                for bytes in io::stdin().lock().split(b'\n') {
                    let Ok(bytes) = bytes else { break };
                    if tx
                        .send(String::from_utf8_lossy(&bytes).into_owned())
                        .is_err()
                    {
                        break;
                    }
                }
            });
        Self::new(rx)
    }

    /// The next line, waited for; `None` at the end of stdin.
    fn next(&mut self) -> Option<String> {
        self.waiting.pop_front().or_else(|| self.rx.recv().ok())
    }

    /// Whether a line is waiting.
    fn has_line(&mut self) -> bool {
        self.waiting.extend(self.rx.try_iter());
        !self.waiting.is_empty()
    }

    /// Waits `pause`; true as soon as a line with an `Escape` comes. `/exit` interrupts
    /// nothing: a stop ends a long turn by its grace.
    fn interrupted_within(&mut self, pause: Duration) -> bool {
        let end = Instant::now() + pause;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match self.rx.recv_timeout(left) {
                Ok(line) => {
                    let interrupts = line.contains(ESCAPE) && !line.trim_end().ends_with(EXIT);
                    self.waiting.push_back(line);
                    if interrupts {
                        return true;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => return false,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    thread::sleep(left);
                    return false;
                }
            }
        }
        false
    }
}

struct Agent {
    hooks: Hooks,
    ignore_input: bool,
    /// The turn waiting for an answer to its question.
    asked: Option<String>,
    /// The `--mcp-script`, if any.
    script: Option<Script>,
    /// Where the prompt times are appended (`--stamp-file`).
    stamp_file: Option<PathBuf>,
    /// What is typed in.
    input: Lines,
    /// The goal under way and the turns it has run.
    goal: Option<(String, u32)>,
}

impl Agent {
    /// The launch task: always taken, even with `--ignore-input`.
    fn task(&mut self, text: &str) -> bool {
        self.input(text, false)
    }

    /// One stdin line: `false` once it is `/exit`.
    fn line(&mut self, text: &str) -> bool {
        self.input(text, self.ignore_input)
    }

    /// One input: `false` once it is `/exit`. Control bytes (the Escape a stop
    /// sends first) are dropped, like a CLI's input box.
    fn input(&mut self, text: &str, ignore: bool) -> bool {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let text = text.trim();
        if text == EXIT {
            return false;
        }
        if ignore {
            return true;
        }
        if let Some(asked) = self.asked.take() {
            self.hooks.fire("busy", json!({}));
            self.work(&asked);
        } else if text.is_empty() {
            show(PROMPT);
        } else if let Some(goal) = text.strip_prefix(GOAL_PREFIX) {
            self.set_goal(goal.trim());
        } else {
            self.turn(text);
        }
        true
    }

    /// `/goal <text>`: its turns follow while no line waits.
    fn set_goal(&mut self, text: &str) {
        let cleared = text == GOAL_CLEAR;
        self.goal = (!cleared).then(|| (text.to_owned(), 0));
        let status = (!cleared).then_some("active");
        self.hooks.fire("goal", json!({ "status": status }));
        if cleared {
            show(PROMPT);
        }
    }

    /// One turn on the goal; its last one meets it, reported before the turn's end.
    fn goal_turn(&mut self) {
        let Some((text, turns)) = self.goal.take() else {
            return;
        };
        show("\n");
        self.hooks.fire("busy", json!({}));
        if !self.pass_time(TURN) {
            self.goal = Some((text, turns));
            self.end_turn(INTERRUPTED);
            return;
        }
        let turns = turns + 1;
        if turns < GOAL_TURNS {
            self.goal = Some((text.clone(), turns));
        } else {
            self.hooks.fire("goal", json!({ "status": "complete" }));
        }
        self.end_turn(&format!("done: {text}"));
    }

    /// One turn: `busy`, then a question when it starts with `ask `, else the work.
    fn turn(&mut self, text: &str) {
        show("\n");
        self.hooks.fire("busy", json!({}));
        if let Some(steps) = self.script.as_ref().and_then(|s| s.steps_for(text)) {
            self.scripted(text, &steps);
            return;
        }
        if text.starts_with(ASK_PREFIX) {
            show(&format!("{ASKING}\n"));
            self.hooks.fire("needs-input", json!({ "prompt": ASKING }));
            self.asked = Some(text.to_owned());
            return;
        }
        self.work(text);
    }

    /// A scripted turn: its calls in order, then its reply (or `done: <text>`).
    fn scripted(&mut self, text: &str, steps: &[Step]) {
        let mut reply = format!("done: {text}");
        for step in steps {
            match step {
                Step::Call { tool, args } => {
                    show(&format!("{WORKING}\n"));
                    if let Some(script) = &mut self.script {
                        script.call(tool, args);
                    }
                }
                Step::Reply(text) => reply.clone_from(text),
            }
        }
        self.end_turn(&reply);
    }

    /// The rest of a turn: `working…` lines, a reply, `turn-end`, the prompt.
    /// An `Escape` cuts it short.
    fn work(&mut self, text: &str) {
        let length = if text.contains(LONG_WORD) {
            LONG_TURN
        } else if text.contains(SLOW_WORD) {
            SLOW_TURN
        } else {
            TURN
        };
        if self.pass_time(length) {
            self.end_turn(&format!("done: {text}"));
        } else {
            self.end_turn(INTERRUPTED);
        }
    }

    /// `working…` lines for `length`; false when an `Escape` ends the turn first.
    fn pass_time(&mut self, length: Duration) -> bool {
        let start = Instant::now();
        while let Some(left) = length.checked_sub(start.elapsed()).filter(|l| !l.is_zero()) {
            show(&format!("{WORKING}\n"));
            if self.input.interrupted_within(left.min(TICK)) {
                return false;
            }
        }
        true
    }

    /// The reply, `turn-end` with it, and the prompt: the prompt's time is the
    /// screen-read path's `t0`.
    fn end_turn(&self, reply: &str) {
        show(&format!("{reply}\n"));
        self.hooks.fire("turn-end", json!({ "last_reply": reply }));
        show(PROMPT);
        self.stamp();
    }

    /// Appends the wall clock to the stamp file, when there is one.
    fn stamp(&self) {
        let Some(path) = self.stamp_file.as_deref() else {
            return;
        };
        let line = format!("{}\n", now_ms());
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

/// Writes to the terminal; a closed stdout is ignored (the agent keeps going).
fn show(text: &str) {
    let mut out = io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

/// Hook delivery, in order, on a helper thread.
struct Hooks {
    tx: Option<mpsc::Sender<(&'static str, Value)>>,
    thread: Option<JoinHandle<()>>,
}

impl Hooks {
    fn off() -> Self {
        Self {
            tx: None,
            thread: None,
        }
    }

    fn start(exe: PathBuf, agent: String) -> Self {
        let (tx, rx) = mpsc::channel::<(&'static str, Value)>();
        let spawned = thread::Builder::new()
            .name("bench-agent-hooks".to_owned())
            .spawn(move || {
                for (event, payload) in rx {
                    run_hook(&exe, &agent, event, &payload);
                }
            });
        match spawned {
            Ok(thread) => Self {
                tx: Some(tx),
                thread: Some(thread),
            },
            Err(_) => Self::off(),
        }
    }

    /// Queues `event`, stamping the payload with `sent_at_ms` now.
    fn fire(&self, event: &'static str, mut payload: Value) {
        let Some(tx) = &self.tx else { return };
        payload["sent_at_ms"] = json!(now_ms());
        let _ = tx.send((event, payload));
    }

    /// Delivers every queued hook, then returns.
    fn finish(mut self) {
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// `<exe> hook <agent> <event>` with the payload on stdin; the environment
/// (`DUOHIVE_TOKEN`, `DUOHIVE_DATA_DIR`) is inherited.
fn run_hook(exe: &Path, agent: &str, event: &str, payload: &Value) {
    let child = Command::new(exe)
        .args(["hook", agent, event])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.to_string().as_bytes());
    }
    let _ = child.wait();
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_agent_stamps_turn_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stamp");
        let before = now_ms();
        let agent = Agent {
            hooks: Hooks::off(),
            ignore_input: false,
            asked: None,
            script: None,
            stamp_file: Some(path.clone()),
            input: Lines::new(mpsc::channel().1),
            goal: None,
        };
        agent.end_turn("done: x");
        let text = std::fs::read_to_string(&path).unwrap();
        let stamped: u64 = text.trim().parse().unwrap();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(stamped >= before, "{stamped} < {before}");
        agent.end_turn("done: y");
        assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 2);
    }
}
