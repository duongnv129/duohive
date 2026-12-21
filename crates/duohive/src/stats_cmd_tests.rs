//! Tests for `duohive stats` (TD §5.8, UI §4.14; LU.8).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::os::unix::net::UnixListener;

use duohive_core::names::AgentName;
use duohive_core::ports::Store;
use duohive_core::settings::Settings;
use duohive_core::time::Millis;
use duohive_core::usage::{Feature, Outcome, TaskRow, UsageRows};
use duohive_store::{Paths, SqliteStore};

use crate::stats_cmd::{StatsArgs, render_table, run};

const A: &str = "a41c000000000000";
const B: &str = "9e07000000000000";
const MIN_MS: u64 = 60_000;

fn task(agent: &str, version: &str, outcome: Outcome, minutes: u64, waits: u32) -> TaskRow {
    TaskRow {
        id: 0,
        agent: AgentName::parse(agent).unwrap(),
        role: "Backend".to_owned(),
        prompt_version: version.to_owned(),
        started_at: Millis(1_000_000),
        ended_at: Some(Millis(1_000_000 + minutes * MIN_MS)),
        outcome,
        waits,
        followed_up: false,
    }
}

fn backend_rows() -> UsageRows {
    let mut raw = Vec::new();
    for i in 0..8 {
        let outcome = if i < 3 {
            Outcome::Finished
        } else {
            Outcome::Stopped
        };
        raw.push(task("api", A, outcome, 5, 2));
    }
    for _ in 0..4 {
        raw.push(task("api", B, Outcome::Finished, 6, 1));
    }
    UsageRows {
        raw,
        counters: vec![(Feature::ScreenHelp, 41), (Feature::ActionFilter, 9)],
        ..UsageRows::default()
    }
}

#[test]
fn stats_prints_the_table_of_ui_4_14() {
    let current = HashMap::from([("Backend".to_owned(), B.to_owned())]);
    let text = render_table(&backend_rows(), &Settings::default(), &current, 1_258_291);
    let expected = "\
Backend            12 tasks     7 finished     5 stopped by you     0 errored   median 5m   1.6 waits/task
  prompt a41c       8 tasks     3 finished     5 stopped by you     0 errored   median 5m   2.0 waits/task
  prompt 9e07 *     4 tasks     4 finished     0 stopped by you     0 errored   median 6m   1.0 waits/task
Features (30 days)  screen help 41 · action filter 9
Recorded            raw 14 days · summaries 183 days · 1.2 MB
";
    assert_eq!(text, expected);
}

fn paths(dir: &tempfile::TempDir) -> Paths {
    let vars = HashMap::from([
        (
            "DUOHIVE_CONFIG_DIR".to_owned(),
            dir.path().join("config").display().to_string(),
        ),
        (
            "DUOHIVE_DATA_DIR".to_owned(),
            dir.path().join("data").display().to_string(),
        ),
    ]);
    Paths::from_vars(&vars).unwrap()
}

/// A data directory holding one recorded task.
fn with_a_task() -> (tempfile::TempDir, Paths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(&dir);
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    SqliteStore::open(&paths)
        .unwrap()
        .save_task(&task("api", A, Outcome::Finished, 5, 0))
        .unwrap();
    (dir, paths)
}

fn tasks_stored(paths: &Paths) -> usize {
    SqliteStore::open(paths).unwrap().count_tasks().unwrap()
}

fn stats(args: StatsArgs, paths: &Paths, input: &str) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(
        args,
        paths,
        &mut Cursor::new(input.to_owned()),
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

const ERASE: StatsArgs = StatsArgs {
    erase: true,
    yes: false,
    json: false,
};

#[test]
fn erase_without_yes_asks_and_n_changes_nothing() {
    let (_dir, paths) = with_a_task();
    for answer in ["n\n", "\n", "no\n", ""] {
        let (code, out, _) = stats(ERASE, &paths, answer);
        assert_eq!(code, 0);
        assert!(out.starts_with("Erase all recorded usage? [y/N] "), "{out}");
        assert_eq!(tasks_stored(&paths), 1, "{answer:?} erased");
    }
}

#[test]
fn erase_with_duohive_closed_edits_the_database_directly() {
    let (_dir, paths) = with_a_task();
    let (code, out, _) = stats(ERASE, &paths, "y\n");
    assert_eq!(code, 0);
    assert!(out.contains("Erased all recorded usage."), "{out}");
    assert_eq!(tasks_stored(&paths), 0);
    // `--yes` asks nothing.
    let (_dir, paths) = with_a_task();
    let (_, out, _) = stats(StatsArgs { yes: true, ..ERASE }, &paths, "");
    assert!(!out.contains("[y/N]"), "{out}");
    assert_eq!(tasks_stored(&paths), 0);
}

#[test]
fn erase_refuses_when_the_instance_lock_is_held_and_no_socket_answers() {
    let (_dir, paths) = with_a_task();
    // DuoHive is shutting down: the socket is gone, the lock is still held.
    let held = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(paths.run_sock().with_file_name("run.lock"))
        .unwrap();
    held.try_lock().unwrap();
    let (code, out, err) = stats(StatsArgs { yes: true, ..ERASE }, &paths, "");
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("quit DuoHive"), "{err}");
    assert!(!out.contains("Erased"), "{out}");
    assert_eq!(tasks_stored(&paths), 1, "erased under a held lock");
}

#[test]
fn erase_while_running_goes_through_the_socket_and_leaves_the_database_to_the_engine() {
    let (_dir, paths) = with_a_task();
    std::fs::create_dir_all(paths.run_sock().parent().unwrap()).unwrap();
    let listener = UnixListener::bind(paths.run_sock()).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(stream.try_clone().unwrap())
            .read_line(&mut line)
            .unwrap();
        stream.write_all(b"{\"ok\":{\"erased\":true}}\n").unwrap();
        line
    });
    let (code, out, err) = stats(StatsArgs { yes: true, ..ERASE }, &paths, "");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("Erased all recorded usage."), "{out}");
    let request: serde_json::Value = serde_json::from_str(&server.join().unwrap()).unwrap();
    assert_eq!(request, serde_json::json!({"kind": "stats", "erase": true}));
    // The running engine does the erase; the command wrote nothing itself.
    assert_eq!(tasks_stored(&paths), 1);
}

#[test]
fn an_error_from_the_running_duohive_is_reported_and_fails() {
    let (_dir, paths) = with_a_task();
    std::fs::create_dir_all(paths.run_sock().parent().unwrap()).unwrap();
    let listener = UnixListener::bind(paths.run_sock()).unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(stream.try_clone().unwrap())
            .read_line(&mut line)
            .unwrap();
        stream
            .write_all(
                b"{\"error\":{\"code\":\"unavailable\",\"message\":\"DuoHive is closing\"}}\n",
            )
            .unwrap();
    });
    let (code, _, err) = stats(StatsArgs { yes: true, ..ERASE }, &paths, "");
    assert_eq!(code, 1);
    assert!(err.contains("DuoHive is closing"), "{err}");
}

#[test]
fn stats_with_recording_off_says_so_and_still_prints_what_is_stored() {
    let (_dir, paths) = with_a_task();
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(paths.settings_toml(), "record_usage = false\n").unwrap();
    let (code, out, _) = stats(
        StatsArgs {
            erase: false,
            yes: false,
            json: false,
        },
        &paths,
        "",
    );
    assert_eq!(code, 0);
    assert!(
        out.starts_with("Recording is off · showing what is stored\n"),
        "{out}"
    );
    assert!(out.contains("Backend"), "{out}");
    assert!(out.contains("1 tasks"), "{out}");
}

#[test]
fn json_prints_the_digest() {
    let (_dir, paths) = with_a_task();
    let (code, out, _) = stats(
        StatsArgs {
            erase: false,
            yes: false,
            json: true,
        },
        &paths,
        "",
    );
    assert_eq!(code, 0);
    let digest: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(digest["roles"][0]["role"], "Backend");
    assert_eq!(digest["truncated"], false);
}
