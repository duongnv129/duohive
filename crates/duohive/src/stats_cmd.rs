//! `duohive stats` (TD §5.8, UI §4.14): prints what DuoHive recorded, and erases it.
//!
//! Reads and a closed-DuoHive erase go straight to `state.db`. While DuoHive runs, an erase goes
//! through `run.sock`, so the engine clears the counts and open tasks it holds too and nothing is
//! written back.

use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use duohive_core::inherit::resolve;
use duohive_core::org::Org;
use duohive_core::ports::Store;
use duohive_core::settings::Settings;
use duohive_core::usage::{
    Digest, GroupStats, Outcome, TaskRow, UsageRows, build_digest, prompt_hash, role_label,
};
use duohive_store::{Paths, SqliteStore, load_org, load_settings};

/// What the user asked of `duohive stats`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatsArgs {
    /// Delete every recorded row, after asking.
    pub erase: bool,
    /// Skip the question.
    pub yes: bool,
    /// Print the digest as JSON.
    pub json: bool,
}

/// How long the running DuoHive has to answer an erase.
const ANSWER_WAIT: Duration = Duration::from_secs(5);
/// The question before an erase.
const ASK: &str = "Erase all recorded usage? [y/N] ";
/// Characters of a prompt version's hash shown.
const HASH_SHOWN: usize = 4;
/// The column the numbers start in.
const NAME_WIDTH: usize = 18;
/// The one version a role's versions are folded into.
const ALL: &str = "all";
/// Bytes in a megabyte, for the `Recorded` line.
const MB: f64 = 1024.0 * 1024.0;

/// Runs the command; the exit code (0 done, 1 failed).
pub fn run(
    args: StatsArgs,
    paths: &Paths,
    stdin: &mut impl BufRead,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let result = if args.erase {
        erase(args.yes, paths, stdin, out)
    } else {
        show(args.json, paths, out)
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(err, "duohive stats: {e}");
            1
        }
    }
}

fn erase(
    yes: bool,
    paths: &Paths,
    stdin: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    if !yes {
        write!(out, "{ASK}").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        let mut answer = String::new();
        stdin.read_line(&mut answer).map_err(|e| e.to_string())?;
        if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            writeln!(out, "Nothing erased.").map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    match UnixStream::connect(paths.run_sock()) {
        Ok(stream) => erase_through_the_socket(stream)?,
        Err(_) => {
            // No socket answers, but a DuoHive that is shutting down has removed its socket and
            // still holds the lock (and counts it will write). Erase only with the lock ours.
            let _lock = take_instance_lock(paths)?;
            SqliteStore::open(paths)
                .and_then(|mut store| store.erase_usage())
                .map_err(|e| e.to_string())?;
        }
    }
    writeln!(out, "Erased all recorded usage.").map_err(|e| e.to_string())
}

/// Takes `run.lock` for the length of an offline erase, so no instance is running, shutting
/// down, or able to start meanwhile.
fn take_instance_lock(paths: &Paths) -> Result<File, String> {
    let path = paths.run_sock().with_file_name("run.lock");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => {
            Err("DuoHive is running or shutting down: quit DuoHive and try again".to_owned())
        }
        Err(TryLockError::Error(e)) => Err(e.to_string()),
    }
}

/// Asks the running DuoHive to erase, and waits for its answer.
fn erase_through_the_socket(mut stream: UnixStream) -> Result<(), String> {
    stream
        .set_read_timeout(Some(ANSWER_WAIT))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(b"{\"kind\":\"stats\",\"erase\":true}\n")
        .map_err(|e| format!("cannot reach the running DuoHive: {e}"))?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| format!("the running DuoHive did not answer: {e}"))?;
    let answer: serde_json::Value =
        serde_json::from_str(&line).map_err(|e| format!("unreadable answer: {e}"))?;
    match answer.get("ok") {
        Some(_) => Ok(()),
        None => Err(answer["error"]["message"]
            .as_str()
            .unwrap_or("the running DuoHive refused")
            .to_owned()),
    }
}

fn show(json: bool, paths: &Paths, out: &mut impl Write) -> Result<(), String> {
    let mut store = SqliteStore::open(paths).map_err(|e| e.to_string())?;
    let rows = store.load_usage(None).map_err(|e| e.to_string())?;
    let size = store.usage_size_bytes().map_err(|e| e.to_string())?;
    let settings = load_settings(&paths.settings_toml()).unwrap_or_default();
    let text = if json {
        let digest = build_digest(&rows.raw, &rows.summaries, &rows.proposals, &rows.counters);
        serde_json::to_string(&digest).map_err(|e| e.to_string())? + "\n"
    } else {
        let org = load_org(&paths.org_toml()).ok().flatten();
        render_table(&rows, &settings, &current_versions(org.as_ref()), size)
    };
    out.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

/// The prompt version each role's agents would launch with now, by role name.
fn current_versions(org: Option<&Org>) -> HashMap<String, String> {
    let Some(org) = org else {
        return HashMap::new();
    };
    let mut versions = HashMap::new();
    for loc in org.agents() {
        if let Ok(resolved) = resolve(org, &loc.agent.name) {
            versions
                .entry(role_label(
                    loc.team.map(|t| t.name.as_str()),
                    loc.role.name.as_str(),
                ))
                .or_insert_with(|| prompt_hash(&resolved.prompt));
        }
    }
    versions
}

/// Counts of one role or one role's prompt version.
#[derive(Default)]
struct Tally {
    finished: u32,
    stopped: u32,
    errored: u32,
}

impl Tally {
    fn add_row(&mut self, row: &TaskRow) {
        match row.outcome {
            Outcome::Finished => self.finished += 1,
            Outcome::Stopped => self.stopped += 1,
            Outcome::Errored => self.errored += 1,
            Outcome::Open | Outcome::Lost => {}
        }
    }

    fn tasks(&self) -> u32 {
        self.finished + self.stopped + self.errored
    }
}

/// The table of UI §4.14.
pub fn render_table(
    rows: &UsageRows,
    settings: &Settings,
    current: &HashMap<String, String>,
    size_bytes: u64,
) -> String {
    let mut out = String::new();
    if !settings.record_usage {
        out.push_str("Recording is off · showing what is stored\n");
    }
    let (by_role, by_version) = tallies(rows);
    // One group per role (versions folded together) for the median and waits.
    let whole = whole_roles(rows);
    let detail = build_digest(&rows.raw, &rows.summaries, &[], &[]);
    let mut roles: Vec<&String> = by_role.keys().collect();
    roles.sort_by_key(|r| std::cmp::Reverse(by_role[*r].tasks()));
    if roles.is_empty() {
        out.push_str("Nothing recorded yet.\n");
    }
    for role in roles {
        let total = &by_role[role];
        out.push_str(&line(role, total, whole.get(role.as_str())));
        let mut versions: Vec<_> = by_version.iter().filter(|((r, _), _)| r == role).collect();
        versions.sort_by_key(|((_, version), tally)| (std::cmp::Reverse(tally.tasks()), version));
        for ((r, version), tally) in versions {
            let group = detail
                .roles
                .iter()
                .find(|g| &g.role == r && &g.prompt_version == version);
            let star = current.get(role).is_some_and(|c| c == version);
            let name = format!(
                "  prompt {}{}",
                version.chars().take(HASH_SHOWN).collect::<String>(),
                if star { " *" } else { "" }
            );
            out.push_str(&line(&name, tally, group));
        }
    }
    if !rows.counters.is_empty() {
        let features: Vec<String> = rows
            .counters
            .iter()
            .map(|(f, n)| format!("{} {n}", f.id().replace('_', " ")))
            .collect();
        out.push_str(&format!(
            "{:<20}{}\n",
            "Features (30 days)",
            features.join(" · ")
        ));
    }
    out.push_str(&format!(
        "{:<20}raw {} days · summaries {} days · {}\n",
        "Recorded",
        settings.usage_raw_days,
        settings.usage_summary_days,
        size_text(size_bytes)
    ));
    out
}

/// A group's counted tasks by role and by role and version, from raw rows and summaries.
fn tallies(rows: &UsageRows) -> (BTreeMap<String, Tally>, BTreeMap<(String, String), Tally>) {
    let mut by_role: BTreeMap<String, Tally> = BTreeMap::new();
    let mut by_version: BTreeMap<(String, String), Tally> = BTreeMap::new();
    for row in &rows.raw {
        by_role.entry(row.role.clone()).or_default().add_row(row);
        by_version
            .entry((row.role.clone(), row.prompt_version.clone()))
            .or_default()
            .add_row(row);
    }
    for s in &rows.summaries {
        for tally in [
            by_role.entry(s.role.clone()).or_default(),
            by_version
                .entry((s.role.clone(), s.prompt_version.clone()))
                .or_default(),
        ] {
            tally.stopped += s.stopped;
            tally.errored += s.errored;
            tally.finished += s.finished;
        }
    }
    (by_role, by_version)
}

/// The digest's groups with every prompt version folded into one, by role.
fn whole_roles(rows: &UsageRows) -> HashMap<String, GroupStats> {
    let raw: Vec<TaskRow> = rows
        .raw
        .iter()
        .map(|r| TaskRow {
            prompt_version: ALL.to_owned(),
            ..r.clone()
        })
        .collect();
    let summaries: Vec<_> = rows
        .summaries
        .iter()
        .map(|s| {
            let mut s = s.clone();
            s.prompt_version = ALL.to_owned();
            s
        })
        .collect();
    let Digest { roles, .. } = build_digest(&raw, &summaries, &[], &[]);
    roles.into_iter().map(|g| (g.role.clone(), g)).collect()
}

fn line(name: &str, tally: &Tally, group: Option<&GroupStats>) -> String {
    let median = group
        .and_then(|g| g.median_ms)
        .map_or_else(|| "-".to_owned(), duration_text);
    let waits = group.map_or(0, |g| g.waits_per_task_centi);
    format!(
        "{name:<NAME_WIDTH$}{:>3} tasks   {:>3} finished   {:>3} stopped by you   {:>3} errored   median {median}   {}.{} waits/task\n",
        tally.tasks(),
        tally.finished,
        tally.stopped,
        tally.errored,
        waits / 100,
        (waits % 100) / 10,
    )
}

fn duration_text(ms: u64) -> String {
    let secs = ms / 1000;
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        _ => format!("{}h{}m", secs / 3600, (secs % 3600) / 60),
    }
}

fn size_text(bytes: u64) -> String {
    #[expect(clippy::cast_precision_loss, reason = "a size shown to one decimal")]
    let mb = bytes as f64 / MB;
    if mb >= 0.1 {
        format!("{mb:.1} MB")
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}
