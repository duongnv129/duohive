use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use duohive_core::card::{Card, CardChange, CardId, CardOutcome, CardSource};
use duohive_core::chat::{ChatEntry, ChatId, ChatKind};
use duohive_core::names::AgentName;
use duohive_core::ports::{SessionRow, Store};
use duohive_core::status::{AgentState, Status};
use duohive_core::time::Millis;
use duohive_core::usage::{Feature, Outcome, RetentionLimits, TaskRow};
use rusqlite::Connection;

use crate::db::{MIGRATIONS, open_db};
use crate::{Paths, SqliteStore};

const DAY_MS: u64 = 86_400_000;
const MIN_MS: u64 = 60_000;
const BUSY: Duration = Duration::from_millis(1000);

fn temp_paths() -> (tempfile::TempDir, Paths) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths {
        config_dir: tmp.path().join("config"),
        data_dir: tmp.path().join("data"),
        tmux_socket: "duohive".into(),
    };
    (tmp, paths)
}

fn who(s: &str) -> AgentName {
    AgentName::parse(s).unwrap()
}

fn at_day(day: u64) -> Millis {
    Millis(day * DAY_MS + 1_000)
}

fn task(day: u64, outcome: Outcome) -> TaskRow {
    let started = at_day(day);
    TaskRow {
        id: 0,
        agent: who("api"),
        role: "Backend".to_owned(),
        prompt_version: "v1".to_owned(),
        started_at: started,
        ended_at: (outcome != Outcome::Open).then(|| Millis(started.0 + 3 * MIN_MS)),
        outcome,
        waits: 1,
        followed_up: false,
    }
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn limits() -> RetentionLimits {
    RetentionLimits::default()
}

fn stop_card(id: u64, answer: Option<(CardOutcome, Millis)>) -> Card {
    Card {
        id: CardId(id),
        source: CardSource::Duo,
        change: CardChange::Stop { agent: who("api") },
        raised_at: Millis(5),
        answer,
        reason: None,
        review: None,
    }
}

#[test]
fn a_schema_10_database_upgrades_keeping_its_tasks_and_never_reusing_an_id() {
    let (_t, paths) = temp_paths();
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    {
        let old = Connection::open(paths.state_db()).unwrap();
        for sql in MIGRATIONS.iter().take(10) {
            old.execute_batch(sql).unwrap();
        }
        old.pragma_update(None, "user_version", 10).unwrap();
        old.execute(
            "INSERT INTO tasks(id, agent, role, prompt_version, started_at, ended_at, outcome, waits, followed_up) \
             VALUES (5, 'api', 'Backend', 'v1', 1000, 2000, 'finished', 2, 0)",
            [],
        )
        .unwrap();
    }
    let mut store = SqliteStore::open(&paths).unwrap();
    let rows = store.load_usage(None).unwrap().raw;
    assert_eq!(
        rows.iter().map(|r| (r.id, r.waits)).collect::<Vec<_>>(),
        [(5, 2)]
    );
    store.rotate_usage(Millis(100 * DAY_MS), &limits()).unwrap();
    let next = store.save_task(&task(100, Outcome::Open)).unwrap();
    assert!(next > 5, "task id {next} was reused");
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    let erased: i64 = conn
        .query_row("SELECT COUNT(*) FROM usage_erased", [], |r| r.get(0))
        .unwrap();
    assert_eq!(erased, 0);
}

#[test]
fn migration_10_is_appended_and_old_databases_upgrade() {
    let (_t, paths) = temp_paths();
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    {
        let old = Connection::open(paths.state_db()).unwrap();
        for sql in MIGRATIONS.iter().take(9) {
            old.execute_batch(sql).unwrap();
        }
        old.pragma_update(None, "user_version", 9).unwrap();
        old.execute("INSERT INTO ui_state(key, value) VALUES ('keep', 'me')", [])
            .unwrap();
    }
    assert_eq!(MIGRATIONS.len(), 13);
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 13);
    for table in [
        "tasks",
        "task_daily",
        "usage_counters",
        "prompt_versions",
        "reviews",
    ] {
        assert_eq!(count(&conn, table), 0, "{table}");
    }
    assert_eq!(count(&conn, "ui_state"), 1, "old rows survive");
    conn.execute("UPDATE cards SET review = 1", []).unwrap();
}

#[test]
fn a_task_row_is_inserted_then_updated_in_place() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let open = task(100, Outcome::Open);
    let id = store.save_task(&open).unwrap();
    assert_ne!(id, 0);
    assert_eq!(
        store.load_open_tasks().unwrap(),
        vec![TaskRow { id, ..open.clone() }]
    );

    let closed = TaskRow {
        id,
        outcome: Outcome::Finished,
        ended_at: Some(Millis(open.started_at.0 + MIN_MS)),
        ..open
    };
    assert_eq!(store.save_task(&closed).unwrap(), id);
    assert!(store.load_open_tasks().unwrap().is_empty());
    assert_eq!(store.load_usage(None).unwrap().raw, vec![closed]);
}

#[test]
fn rotation_folds_old_rows_once() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    store.save_task(&task(10, Outcome::Finished)).unwrap();
    store.save_task(&task(10, Outcome::Stopped)).unwrap();
    store.save_task(&task(100, Outcome::Finished)).unwrap();
    let now = at_day(100);

    store.rotate_usage(now, &limits()).unwrap();
    let rows = store.load_usage(None).unwrap();
    assert_eq!(rows.raw.len(), 1, "the recent row stays raw");
    assert_eq!(rows.summaries.len(), 1);
    let s = &rows.summaries[0];
    assert_eq!((s.day, s.n, s.finished, s.stopped), (10, 2, 1, 1));
    assert_eq!(s.buckets.iter().sum::<u32>(), 2);

    store.rotate_usage(now, &limits()).unwrap();
    assert_eq!(
        store.load_usage(None).unwrap(),
        rows,
        "a second rotation changes nothing"
    );
}

#[test]
fn folding_into_an_existing_summary_adds_to_it() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    store.save_task(&task(10, Outcome::Finished)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    store.save_task(&task(10, Outcome::Errored)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    let s = &store.load_usage(None).unwrap().summaries[0];
    assert_eq!((s.n, s.finished, s.errored), (2, 1, 1));
}

#[test]
fn rotation_respects_the_row_cap() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    let base = i64::try_from(at_day(100).0).unwrap();
    conn.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 100001)
         INSERT INTO tasks(agent, role, prompt_version, started_at, ended_at, outcome, waits, followed_up)
         SELECT 'api', 'Backend', 'v1', ?1 + i, ?1 + i + 1000, 'finished', 0, 0 FROM n",
        [base],
    )
    .unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    assert_eq!(count(&conn, "tasks"), 100_000);
    let folded: i64 = conn
        .query_row("SELECT SUM(n) FROM task_daily", [], |r| r.get(0))
        .unwrap();
    assert_eq!(folded, 1, "the oldest row was folded");
    let oldest: i64 = conn
        .query_row("SELECT MIN(started_at) FROM tasks", [], |r| r.get(0))
        .unwrap();
    assert_eq!(oldest, base + 2);
}

#[test]
fn rotation_keeps_an_open_row_until_it_closes() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let id = store.save_task(&task(10, Outcome::Open)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    let rows = store.load_usage(None).unwrap();
    assert_eq!(rows.raw.len(), 1);
    assert!(rows.summaries.is_empty());

    let closed = TaskRow {
        id,
        outcome: Outcome::Finished,
        ended_at: Some(Millis(at_day(10).0 + MIN_MS)),
        ..task(10, Outcome::Open)
    };
    store.save_task(&closed).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    let rows = store.load_usage(None).unwrap();
    assert!(rows.raw.is_empty());
    assert_eq!(rows.summaries.len(), 1);
}

#[test]
fn summaries_and_counters_past_183_days_are_deleted() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    store.save_task(&task(10, Outcome::Finished)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    store.add_counters(10, &[(Feature::ScreenKeys, 4)]).unwrap();
    store
        .add_counters(300, &[(Feature::ScreenKeys, 2)])
        .unwrap();
    assert_eq!(store.load_usage(None).unwrap().summaries.len(), 1);

    store.rotate_usage(at_day(10 + 182), &limits()).unwrap();
    assert_eq!(
        store.load_usage(None).unwrap().summaries.len(),
        1,
        "day 10 is 182 days old: kept"
    );
    store.rotate_usage(at_day(10 + 183), &limits()).unwrap();
    let rows = store.load_usage(None).unwrap();
    assert!(rows.summaries.is_empty(), "183 days old: deleted");
    assert_eq!(rows.counters, vec![(Feature::ScreenKeys, 2)]);
}

#[test]
fn a_prompt_version_no_row_names_is_deleted() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    store
        .save_prompt_version("v1", "text one", at_day(100))
        .unwrap();
    store
        .save_prompt_version("orphan", "nobody", at_day(100))
        .unwrap();
    store
        .save_prompt_version("v1", "changed", at_day(101))
        .unwrap();
    store.save_task(&task(100, Outcome::Finished)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    let kept: Vec<String> = conn
        .prepare("SELECT hash FROM prompt_versions")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(kept, vec!["v1".to_owned()]);
    let text: String = conn
        .query_row(
            "SELECT text FROM prompt_versions WHERE hash = 'v1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(text, "text one", "a known hash keeps its first text");
}

#[test]
fn a_prompt_version_text_is_cut_at_eight_kib() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    store
        .save_prompt_version("big", &"é".repeat(9000), at_day(1))
        .unwrap();
    let len: i64 = conn
        .query_row(
            "SELECT LENGTH(CAST(text AS BLOB)) FROM prompt_versions",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(len <= 8 * 1024, "{len}");
}

#[test]
fn counters_add_up_per_day_and_feature() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    store
        .add_counters(5, &[(Feature::ScreenKeys, 1), (Feature::ActionStop, 2)])
        .unwrap();
    store.add_counters(5, &[(Feature::ScreenKeys, 3)]).unwrap();
    store.add_counters(6, &[(Feature::ScreenKeys, 1)]).unwrap();
    let mut got = store.load_usage(None).unwrap().counters;
    got.sort();
    let mut want = vec![(Feature::ScreenKeys, 5), (Feature::ActionStop, 2)];
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn answered_review_proposals_are_loaded_with_their_kind() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    store
        .save_card(&stop_card(7, Some((CardOutcome::Rejected, Millis(9_000)))))
        .unwrap();
    store.save_card(&stop_card(8, None)).unwrap();
    store
        .save_card(&stop_card(9, Some((CardOutcome::Approved, Millis(9_500)))))
        .unwrap();
    conn.execute("UPDATE cards SET review = 3 WHERE id IN (7, 8)", [])
        .unwrap();

    let proposals = store.load_usage(None).unwrap().proposals;
    assert_eq!(proposals.len(), 1, "answered and tagged by a review only");
    assert_eq!(proposals[0].card, CardId(7));
    assert_eq!(proposals[0].outcome, "rejected");
    assert_eq!(proposals[0].kind, "stop agent");
    assert_eq!(proposals[0].role, None);
    assert_eq!(proposals[0].answered_at, Millis(9_000));
}

#[test]
fn proposals_answered_before_an_erase_are_not_loaded_but_later_ones_are() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    store
        .save_card(&stop_card(7, Some((CardOutcome::Rejected, Millis(9_000)))))
        .unwrap();
    conn.execute("UPDATE cards SET review = 3 WHERE id = 7", [])
        .unwrap();
    store.erase_usage().unwrap();
    assert!(
        store.load_usage(None).unwrap().proposals.is_empty(),
        "an erased proposal came back"
    );
    // The card itself stays in the card log.
    assert!(
        store
            .load_cards()
            .unwrap()
            .iter()
            .any(|c| c.id == CardId(7))
    );
    // One answered after the erase is history again.
    let after = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
        + 60_000;
    store
        .save_card(&stop_card(8, Some((CardOutcome::Approved, Millis(after)))))
        .unwrap();
    conn.execute("UPDATE cards SET review = 4 WHERE id = 8", [])
        .unwrap();
    let proposals = store.load_usage(None).unwrap().proposals;
    assert_eq!(
        proposals.iter().map(|p| p.card).collect::<Vec<_>>(),
        [CardId(8)]
    );
}

fn session_row() -> SessionRow {
    SessionRow {
        agent: who("api"),
        token: None,
        window: None,
        status: Status {
            state: AgentState::Stopped,
            quiet: false,
            quiet_since: None,
            from_screen: false,
            since: Millis(1),
            error: None,
            waiting_on: None,
        },
        last_reply: None,
        task_at_launch: false,
        saw_end_hook: false,
        last_task: None,
        worktree: None,
        launched_as_duo: false,
        cli_session_id: None,
        interrupted_from: None,
        cli: None,
    }
}

#[test]
fn erase_empties_every_usage_table_and_keeps_the_rest() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    store.save_task(&task(10, Outcome::Finished)).unwrap();
    store.save_task(&task(100, Outcome::Open)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    store
        .add_counters(100, &[(Feature::ScreenHelp, 1)])
        .unwrap();
    store.save_prompt_version("v1", "t", at_day(100)).unwrap();
    conn.execute(
        "INSERT INTO reviews(at, tasks_since, outcome) VALUES (1, 20, 'approved')",
        [],
    )
    .unwrap();
    store
        .save_chat(&ChatEntry {
            id: ChatId(0),
            at: Millis(1),
            kind: ChatKind::Duo,
            text: "hi".into(),
        })
        .unwrap();
    let card = stop_card(1, None);
    store.save_card(&card).unwrap();
    conn.execute("UPDATE cards SET review = 1", []).unwrap();
    store.save_session(&session_row()).unwrap();

    store.erase_usage().unwrap();
    for table in [
        "tasks",
        "task_daily",
        "usage_counters",
        "prompt_versions",
        "reviews",
    ] {
        assert_eq!(count(&conn, table), 0, "{table}");
    }
    assert_eq!(store.load_sessions().unwrap().len(), 1);
    assert_eq!(store.load_chat(10).unwrap().len(), 1);
    let tagged = Card {
        review: Some(1),
        ..card
    };
    assert_eq!(store.load_cards().unwrap(), vec![tagged], "cards stay");
}

#[test]
fn a_hundred_thousand_rows_stay_under_sixteen_megabytes() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    conn.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 100000)
         INSERT INTO tasks(agent, role, prompt_version, started_at, ended_at, outcome, waits, followed_up)
         SELECT 'agent-' || (i % 100), 'Backend', 'version-' || (i % 2), ?1 + i, ?1 + i + 90000, 'finished', 1, 0 FROM n",
        [i64::try_from(at_day(100).0).unwrap()],
    )
    .unwrap();
    let used = store.usage_size_bytes().unwrap();
    assert!(used < 16 * 1024 * 1024, "{used}");
    assert!(used > 1024 * 1024, "the estimate counts the rows: {used}");
    let file = std::fs::metadata(paths.state_db()).unwrap();
    assert!(file.len() < 16 * 1024 * 1024, "{}", file.len());
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
}

#[test]
fn count_tasks_counts_the_raw_rows() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    assert_eq!(store.count_tasks().unwrap(), 0);
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    conn.execute(
        "INSERT INTO tasks(agent, role, prompt_version, started_at, outcome, waits, followed_up)
         VALUES ('api', 'Backend', 'v1', 1, 'open', 0, 0)",
        [],
    )
    .unwrap();
    assert_eq!(store.count_tasks().unwrap(), 1);
}

#[test]
fn erase_also_empties_the_figures_on_review_cards_and_leaves_other_cards_alone() {
    use duohive_core::card::{CardChange, CardSource, ReviewRow};
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let figures = CardChange::Review {
        tasks: 20,
        rows: vec![ReviewRow {
            role: "Backend".into(),
            tasks: 12,
            stopped: 5,
            errored: 0,
            waits_centi: 150,
        }],
    };
    let review = |id: u64, answer| Card {
        source: CardSource::Review,
        change: figures.clone(),
        ..stop_card(id, answer)
    };
    store
        .save_card(&review(1, Some((CardOutcome::Rejected, Millis(9)))))
        .unwrap();
    store.save_card(&review(2, None)).unwrap();
    let ordinary = stop_card(3, None);
    store.save_card(&ordinary).unwrap();

    store.erase_usage().unwrap();

    let empty = CardChange::Review {
        tasks: 0,
        rows: Vec::new(),
    };
    let cards = store.load_cards().unwrap();
    let change_of = |id: u64| {
        cards
            .iter()
            .find(|c| c.id.0 == id)
            .map(|c| c.change.clone())
    };
    // The answered one is the newest-but-two, so only the pending ones load: read it directly.
    assert_eq!(change_of(2), Some(empty.clone()));
    assert_eq!(change_of(3), Some(ordinary.change));
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    let answered: String = conn
        .query_row("SELECT change FROM cards WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(answered, serde_json::to_string(&empty).unwrap());
}

#[test]
fn a_task_id_is_not_reused_after_rotation_removes_the_newest_row() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let first = store.save_task(&task(10, Outcome::Finished)).unwrap();
    store.rotate_usage(at_day(100), &limits()).unwrap();
    let second = store.save_task(&task(100, Outcome::Open)).unwrap();
    assert_ne!(
        first, second,
        "a retained follow-up could overwrite the new row"
    );
}

#[test]
fn a_proposal_answered_in_the_same_second_as_an_erase_is_erased_too() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let conn = open_db(&paths.state_db(), BUSY).unwrap();
    // Answered half a second into the current second, erased just after.
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let answered = now - now % 1000 + 500;
    std::thread::sleep(std::time::Duration::from_millis(
        (answered + 100).saturating_sub(now),
    ));
    store
        .save_card(&stop_card(
            7,
            Some((CardOutcome::Rejected, Millis(answered))),
        ))
        .unwrap();
    conn.execute("UPDATE cards SET review = 3 WHERE id = 7", [])
        .unwrap();
    store.erase_usage().unwrap();
    assert!(store.load_usage(None).unwrap().proposals.is_empty());
}

#[test]
fn a_proposal_answered_at_the_erase_millisecond_is_erased_and_one_after_it_is_not() {
    let (_t, paths) = temp_paths();
    let mut store = SqliteStore::open(&paths).unwrap();
    let mut conn = open_db(&paths.state_db(), BUSY).unwrap();
    for (id, at) in [(7, 5_000_200), (8, 5_000_201)] {
        store
            .save_card(&stop_card(id, Some((CardOutcome::Rejected, Millis(at)))))
            .unwrap();
        conn.execute(
            "UPDATE cards SET review = 3 WHERE id = ?1",
            [i64::try_from(id).unwrap()],
        )
        .unwrap();
    }
    crate::usage::erase_usage_at(&mut conn, 5_000_200).unwrap();
    let proposals = store.load_usage(None).unwrap().proposals;
    assert_eq!(
        proposals.iter().map(|p| p.card).collect::<Vec<_>>(),
        [CardId(8)]
    );
}
