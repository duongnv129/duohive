# Learn from your own use; chat hidden by default — Implementation Plan

**State:** Shipped in 0.1.0-alpha.8 (#98). The bench gate with recording on (LU.11 step 1) and the hand check (LU.11 step 2) are open.

**History:** Plan, 2026-12-15. Designed with the author and approved 2026-12-15, the PRD, UI and TD edits first: tasks and feature use are recorded on the machine, raw rows rotate after 14 days into daily summaries kept 183 days, a review card starts Duo on a review that proposes at most 3 changes as ordinary cards, and the chat pane starts hidden.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** DuoHive records how each agent's tasks end and which features are used, keeps that data bounded on disk, and lets a review card make Duo propose prompt and org changes from it, each one approved by the author.

**Architecture:** `duohive-core` gets the pure parts (the `Feature` enum, the task and summary types, the digest, the outcome mapping) and the engine opens and closes task rows from status changes. `duohive-store` adds migration 10 and a rotation that folds old raw rows into daily summaries. The review is an ordinary card of a new source; Duo reads the digest through one new tool, `read_stats`. Nothing is sent anywhere.

**Tech Stack:** Rust 1.99.0, rusqlite (already in the workspace), the existing engine, MCP and TUI crates. No new dependency.

**Specs (already updated; the plan argues from them):** [PRD *Learn from your own use*, *One screen*](../product/prd.md) · [UI §3, §4.6, §4.7, §4.10, §4.11, §4.14](../ux/ui-spec.md) · [TD §5.8, §6.2, §6.4, §7, §8](../design/technical-design.md#58-learn-from-use-v11).

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; conventional commits, no `Co-Authored-By`, no trace of Claude or Anthropic, never push; no `unwrap`/`expect` outside tests; test first; `duohive-core` does no I/O; the dependency rule of TD §3.4. Work on a branch from `main` (`feat/learn-from-use`).

Values from the design, as named constants in `duohive-core/src/usage.rs` and used nowhere as literals:

- `REVIEW_AFTER_TASKS = 20`, `MIN_SAMPLE = 8`, `MAX_REVIEW_PROPOSALS = 3`, `REASON_MAX = 200` characters.
- `FOLLOW_UP_WINDOW` 10 minutes, `COUNTER_FLUSH` 60 seconds, `REVIEW_OPEN_LIMIT` 30 minutes.
- `RAW_MAX_ROWS = 100_000`; defaults `usage_raw_days = 14` and `usage_summary_days = 183`.
- `DURATION_BOUNDS_MIN = [1, 2, 5, 10, 20, 45, 90]` (eight buckets); `DIGEST_MAX_BYTES = 16 * 1024`; `PROMPT_TEXT_MAX = 8 * 1024`.
- Privacy: no network crate, `deny.toml` unchanged; no row holds message text, a reply or a screen.
- Duo's own working periods are never recorded or counted.
- A store change is a new entry at the end of `MIGRATIONS`, never an edit.
- The three living documents are corrected in the same change if the build shows them wrong; `status.md` and this plan's `State` move with the work.

## Decisions

| # | Decision |
|---|---|
| LU-D1 | Duo is excluded from recording and from the review trigger, so a review cannot trigger the next one. |
| LU-D2 | `Outcome` is `Open`, `Finished` (finished or idle), `Errored`, `Stopped` (a stop by you or by Duo's card) or `Lost` (the window went with no stop: a restart or a dead tmux). `Lost` counts in no rate. `quiet` keeps a task open. |
| LU-D3 | `prompt_version` is a stable 64-bit hex hash of the stacked prompt text of the launch. Use a hash crate already in `Cargo.lock`; otherwise FNV-1a in `usage.rs`. It need not be secret. |
| LU-D4 | Rejecting a review card snoozes it for 20 more tasks; there is no Never button, since `offer_reviews` in Settings turns the offer off. |
| LU-D5 | Days are UTC. Rotation runs at start-up and when the UTC day changes, on the engine's tick, in one transaction: fold, then delete. |
| LU-D6 | The TUI reports use with `Command::Count(Feature)`; the engine owns the in-memory counts and the flush. |
| LU-D7 | A `settings.toml` with no `show_chat` key means hidden, existing installs included. |

## Review Focus

1. Rotation at a UTC day change while DuoHive runs, or after a clock jump: each raw row is folded into a summary exactly once, never twice and never lost (LU.3, LU.5).
2. DuoHive killed or the machine restarted mid-task: the open row becomes `Lost`, not `Stopped`, and does not raise the "stopped by you" rate (LU.4).
3. Recording turned off: no rows are written, no review card is raised, `read_stats` answers `recording_off`, and rows already there stay until erased (LU.4, LU.6, LU.8).
4. Erase while DuoHive runs: unflushed counters and open task rows are cleared too, and nothing is written back after (LU.8).
5. Chat hidden at 80×24 with a queue of cards and a footer action line: nothing overflows, `tab` skips the chat, and showing it again restores its draft (LU.9).

---

### Task LU.1: Core types and the pure digest

**Files:**
- Create: `crates/duohive-core/src/usage.rs`, `crates/duohive-core/src/usage/tests.rs`
- Modify: `crates/duohive-core/src/lib.rs` (`pub mod usage;`)

**Interfaces:**
- Produces: the constants above; `enum Outcome`; `enum Feature` (screens, panes, actions and cards answered by source, one variant each, with `fn id(self) -> &'static str` and `Feature::ALL`); `struct TaskRow { id: u64, agent: AgentName, role: String, prompt_version: String, started_at: Millis, ended_at: Option<Millis>, outcome: Outcome, waits: u32, followed_up: bool }`; `struct DailySummary { day: i64, agent: AgentName, role: String, prompt_version: String, n: u32, finished: u32, errored: u32, stopped: u32, lost: u32, followed_up: u32, waits: u32, dur_sum_ms: u64, buckets: [u32; 8] }`; `fn duration_bucket(ms: u64) -> usize`; `fn median_ms(buckets: &[u32; 8]) -> Option<u64>`; `fn fold_rows(rows: &[TaskRow]) -> Vec<DailySummary>`; `struct ProposalRecord { card: CardId, kind: String, outcome: String, role: Option<String>, answered_at: Millis }`; `struct Digest` (`Serialize`); `fn build_digest(raw: &[TaskRow], summaries: &[DailySummary], proposals: &[ProposalRecord], counters: &[(Feature, u32)]) -> Digest`.

- [ ] **Step 1: Write the failing tests** in `usage/tests.rs`:
  - `duration_bucket_edges`: 59_999 ms → 0, 60_000 → 1, 5 min → 3, 89 min → 6, 90 min → 7.
  - `median_reads_the_middle_bucket`: buckets with 3, 1, 0… → the midpoint of bucket 0; all zero → `None`.
  - `fold_groups_by_day_agent_and_version`: three rows on one UTC day and two versions give two summaries with the right counts; a `Lost` row adds to `lost` only.
  - `rates_ignore_lost_and_open`: a group of 8 with 2 `Lost` has its stopped rate over 6.
  - `flag_needs_min_sample`: a group of 7 with every task stopped raises no flag; 8 raises one.
  - `version_comparison_flags_a_twenty_point_change`: version B's stopped rate 20 points below A's, both over `MIN_SAMPLE`, flags it; 19 points does not.
  - `digest_is_cut_at_the_limit`: a digest whose JSON passes `DIGEST_MAX_BYTES` is returned with `truncated: true` and fits.
- [ ] **Step 2: Run** `cargo test -p duohive-core usage` — expected: FAIL, the module does not exist.
- [ ] **Step 3: Implement** the items under Interfaces, all pure. Raw rows and summaries are merged by day: summaries cover only days older than the raw rows (fold deletes what it folds), so nothing is counted twice.
- [ ] **Step 4: Run** the same command and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: usage types and digest in duohive-core`.

### Task LU.2: Settings keys

**Files:**
- Modify: `crates/duohive-core/src/settings.rs` (`Settings`, its `Default`), `crates/duohive-store/src/settings_file.rs` (round trip)
- Test: beside each

**Interfaces:**
- Produces: `Settings { record_usage: bool (true), offer_reviews: bool (true), show_chat: bool (false), usage_raw_days: u32 (14), usage_summary_days: u32 (183) }`.

- [ ] **Step 1: Failing tests:** `defaults_record_and_offer_and_hide_chat`; `a_v1_file_without_the_new_keys_loads_with_defaults` (LU-D7); `retention_days_below_one_are_raised_to_one`; `unknown_keys_are_still_rejected`; the file round trip keeps all five.
- [ ] **Step 2: Run** `cargo test -p duohive-core settings` and `cargo test -p duohive-store settings` — expected: FAIL.
- [ ] **Step 3: Implement** the five fields and a `Settings::usage_limits(&self) -> RetentionLimits { raw_days, summary_days, raw_max_rows }` (defined in `usage.rs` as a plain struct).
- [ ] **Step 4: Run** both and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: settings for usage recording and the hidden chat`.

### Task LU.3: The store — migration 10, rotation, erase

**Files:**
- Modify: `crates/duohive-store/src/db.rs` (append the 10th migration), `crates/duohive-store/src/sqlite_store.rs`, `crates/duohive-core/src/ports.rs` (`Store`), `crates/duohive-core/src/testkit.rs` (the fake store)
- Create: `crates/duohive-store/src/usage.rs`, `crates/duohive-store/src/usage_tests.rs`

**Interfaces:**
- Consumes: LU.1's types.
- Produces on `Store`: `save_task(&mut self, row: &TaskRow) -> Result<u64, StoreError>` (inserts when `id == 0`); `load_open_tasks`; `save_prompt_version(&mut self, hash: &str, text: &str, at: Millis)`; `add_counters(&mut self, day: i64, counts: &[(Feature, u32)])`; `load_usage(&mut self, since: Option<Millis>) -> Result<UsageRows, StoreError>` (raw rows, summaries, counters, past proposals); `rotate_usage(&mut self, now: Millis, limits: &RetentionLimits) -> Result<(), StoreError>`; `erase_usage(&mut self)`; `usage_size_bytes(&mut self) -> Result<u64, StoreError>`.
- Tables: `tasks`, `task_daily`, `usage_counters`, `prompt_versions`, `reviews` (TD §5.8); `cards` gains `review INTEGER`.

- [ ] **Step 1: Failing tests** in `usage_tests.rs`:
  - `migration_10_is_appended_and_old_databases_upgrade` (a version 9 file gains the tables, `user_version` is 10).
  - `rotation_folds_old_rows_once`: rows older than 14 days appear in `task_daily` and are gone from `tasks`; a second `rotate_usage` changes nothing.
  - `rotation_respects_the_row_cap`: 100,001 recent rows leave 100,000, the oldest folded.
  - `rotation_keeps_an_open_row_until_it_closes`: an open row older than 14 days is not folded or deleted, and is folded after it closes.
  - `summaries_and_counters_past_183_days_are_deleted`.
  - `a_prompt_version_no_row_names_is_deleted`.
  - `erase_empties_every_usage_table_and_keeps_the_rest` (sessions, chat and other cards stay; a review card, pending or answered, stays with its figures emptied).
  - `a_hundred_thousand_rows_stay_under_sixteen_megabytes` (TD §5.8 estimate; the file mode stays `0600`).
- [ ] **Step 2: Run** `cargo test -p duohive-store usage` — expected: FAIL.
- [ ] **Step 3: Implement** the trait methods; `rotate_usage` loads the rows to fold, calls `fold_rows`, adds them into `task_daily` with `ON CONFLICT … DO UPDATE`, and deletes them in one `TransactionBehavior::Immediate` transaction. No `VACUUM`.
- [ ] **Step 4: Run** `cargo test -p duohive-store` and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: usage tables, rotation and erase in the store`.

### Task LU.4: The engine records tasks

**Files:**
- Modify: `crates/duohive-core/src/engine/signals.rs` (status changes), `crates/duohive-core/src/engine/lifecycle.rs` (launch: prompt version), `crates/duohive-core/src/engine/restore.rs` and the start-up path (`Lost`), `crates/duohive-core/src/engine/inbox.rs` (follow-ups)
- Test: `crates/duohive-core/src/engine/usage_record/tests.rs` (new module, `usage_record.rs`)

**Interfaces:**
- Consumes: LU.1–LU.3.
- Produces: `fn task_outcome(from: AgentState, to: AgentState, stopped_by_user: bool) -> Option<Outcome>` (pure, in `usage.rs`); the engine writes `TaskRow`s through `Store::save_task`.

- [ ] **Step 1: Failing tests** with the engine harness:
  - `working_opens_a_task_and_finished_closes_it` (LU-D2: `Idle` also maps to `Finished`).
  - `waiting_counts_on_the_open_task`; `quiet_keeps_the_task_open`.
  - `working_waiting_working_is_one_task` and `a_task_closes_from_waiting_on_finished_stopped_or_errored` (the transitions of `status.rs`).
  - `a_stop_by_the_user_or_a_card_is_stopped`; `an_error_is_errored`.
  - `duos_working_period_is_never_recorded` (LU-D1).
  - `an_open_row_at_startup_with_no_window_becomes_lost` (Review Focus 2); an open row whose agent still runs stays open.
  - `typing_or_an_at_message_within_ten_minutes_sets_followed_up`; `give_work_and_duos_messages_do_not`; eleven minutes does not.
  - `the_launch_records_the_stacked_prompt_hash_and_a_resume_records_the_current_one`.
  - `prompt_text_is_cut_at_eight_kib_and_the_hash_is_of_the_whole_text`.
  - `recording_off_writes_nothing` (Review Focus 3).
  - `a_failed_write_never_stops_the_task` (the footer note `couldn't record usage`).
- [ ] **Step 2: Run** `cargo test -p duohive-core usage_record` — expected: FAIL.
- [ ] **Step 3: Implement** `task_outcome` and the engine hooks; the store write is one call at each open and close.
- [ ] **Step 4: Run** `cargo test -p duohive-core` and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: record tasks from status changes`.

### Task LU.5: Counters, flush and rotation on the tick

**Files:**
- Modify: `crates/duohive-core/src/command.rs` (`Command::Count(Feature)`), `crates/duohive-core/src/engine/timers.rs`, `crates/duohive-core/src/engine/mod.rs` (`on_tick`, shutdown)
- Test: `crates/duohive-core/src/engine/usage_record/tests.rs`

**Interfaces:**
- Consumes: `Store::add_counters`, `Store::rotate_usage`, `Settings::usage_limits`.
- Produces: `Command::Count(Feature)`.

- [ ] **Step 1: Failing tests:**
  - `counts_are_held_and_written_on_the_flush_tick` (nothing before 60 s, one `add_counters` after).
  - `counts_are_flushed_at_shutdown`.
  - `an_idle_engine_adds_no_wakeups` (no timer is due when nothing is dirty).
  - `rotation_runs_at_startup_and_when_the_utc_day_changes_once_per_day` (Review Focus 1, with a clock set across midnight and a backwards jump).
  - `the_raw_cap_is_checked_at_the_flush` (an in-memory row count past `RAW_MAX_ROWS` triggers a rotation).
  - `recording_off_drops_counts`.
- [ ] **Step 2: Run** `cargo test -p duohive-core usage_record` — expected: FAIL.
- [ ] **Step 3: Implement** the in-memory map and the timer; the flush shares the existing tick deadline.
- [ ] **Step 4: Run** the tests and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: usage counters and rotation on the tick`.

### Task LU.6: `read_stats` and the proposal `reason`

**Files:**
- Modify: `crates/duohive-core/src/tool.rs` (`ToolName::ReadStats`, arguments, result), `crates/duohive-core/src/engine/tools.rs`, `crates/duohive-core/src/engine/rights.rs`, `crates/duohive-mcp/src/tools.rs` (list and schema), the Duo prompt text in `crates/duohive-core/src/duo.rs`
- Test: `crates/duohive-core/src/tool/tests.rs`, `crates/duohive-core/src/engine/rights/tests.rs`, `crates/duohive-mcp/src/tests.rs`

**Interfaces:**
- Produces: `ToolName::ReadStats` (Duo only, read-only); arguments `{since_review: bool}` (default `true`); `OrgChangeArgs.reason: Option<String>` (at most `REASON_MAX`), stored on the card.

- [ ] **Step 1: Failing tests:**
  - `read_stats_is_duo_only` and `tools_list_shows_it_to_duo_not_to_agents`.
  - `read_stats_answers_the_digest_since_the_last_answered_review_or_all_rows_when_none`.
  - `read_stats_during_a_review_includes_the_tasks_that_raised_its_card` (the cutoff is the review before the current one).
  - `read_stats_with_recording_off_is_refused_recording_off`.
  - `a_digest_over_sixteen_kib_is_cut_with_truncated_true`.
  - `reason_over_two_hundred_characters_is_invalid_change`.
  - `the_duo_prompt_names_read_stats_and_the_limit_of_three` (copy from TD §6.4).
  - `the_per_launch_permissions_allow_read_stats` for Claude Code and OpenCode (the existing allow-list tests).
- [ ] **Step 2: Run** `cargo test -p duohive-core tool` and `cargo test -p duohive-mcp` — expected: FAIL.
- [ ] **Step 3: Implement** the variant, its parsing and the engine answer; the digest comes from `Store::load_usage` and `build_digest`.
- [ ] **Step 4: Run** and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: read_stats for Duo and a reason on proposals`.

### Task LU.7: The review card

**Files:**
- Modify: `crates/duohive-core/src/card.rs` (`CardSource::Review`, `CardChange::Review { tasks, rows }`), `crates/duohive-core/src/engine/cards.rs`, `crates/duohive-store/src/cards.rs`
- Test: `crates/duohive-core/src/engine/cards/tests/review.rs`

**Interfaces:**
- Consumes: LU.4 (closing a task is the trigger), LU.6.
- Produces: the review lifecycle of TD §5.8: raise, approve (starts Duo, types the fixed task as an unframed message), reject (snooze 20 tasks), the limit of 3 proposals with `review_limit`.

- [ ] **Step 1: Failing tests:**
  - `the_twentieth_finished_task_raises_one_review_card`; no second while one is pending; none when `offer_reviews` or recording is off; Duo's tasks do not count (LU-D1).
  - `raising_the_card_does_not_change_duos_state`.
  - `approving_starts_a_stopped_duo_and_types_the_review_task_unframed` (the one card that starts Duo; an org card for a stopped Duo still waits).
  - `the_review_opens_when_its_task_is_delivered_not_at_approval` (Duo busy at approval: proposals from the delivered task still carry the id and the limit of 3 holds).
  - `rejecting_counts_the_next_twenty_from_now`.
  - `a_fourth_proposal_in_one_review_is_refused_review_limit`; the limit ends when Duo's turn ends or after `REVIEW_OPEN_LIMIT`.
  - `a_proposal_during_a_review_carries_its_id_and_reason`.
  - `the_review_card_survives_a_restart_and_keeps_its_figures`.
- [ ] **Step 2: Run** `cargo test -p duohive-core review` — expected: FAIL.
- [ ] **Step 3: Implement** with `Review` handled beside the other card kinds; the fixed task text is a constant in `duo.rs`.
- [ ] **Step 4: Run** `cargo test --workspace` and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: the review card starts Duo on a review`.

### Task LU.8: `duohive stats` and erase

**Files:**
- Modify: `crates/duohive/src/args.rs` (`Cli::Stats { erase: bool, yes: bool, json: bool }`, `USAGE`), `crates/duohive/src/main.rs`, `crates/duohive/src/hook_listener.rs` (a `kind` `stats` on `run.sock`), `crates/duohive/src/startup.rs`
- Create: `crates/duohive/src/stats_cmd.rs`, `crates/duohive/src/stats_cmd_tests.rs`

**Interfaces:**
- Produces: `duohive stats [--json] [--erase [--yes]]`; the `run.sock` request `{"kind":"stats", ...}`; the engine's `Command::EraseUsage`.

- [ ] **Step 1: Failing tests:**
  - `parse_stats_flags` (and a bad flag is an error, `--help` lists it).
  - `stats_prints_the_table_of_ui_4_14` (a snapshot, including the `Recorded` line with sizes).
  - `erase_without_yes_asks_and_n_changes_nothing`.
  - `erase_also_empties_the_figures_on_review_cards_and_leaves_other_cards_alone`.
  - `erase_with_duohive_closed_edits_the_database_directly`.
  - `erase_while_running_goes_through_the_socket_and_clears_unflushed_counters_and_open_tasks` (Review Focus 4: a count added before the erase is not written after it).
  - `stats_with_recording_off_says_so_and_still_prints_what_is_stored`.
- [ ] **Step 2: Run** `cargo test -p duohive stats` — expected: FAIL.
- [ ] **Step 3: Implement** the command; with `run.lock` held by a live instance, connect to `run.sock`, else open `state.db`.
- [ ] **Step 4: Run** and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: duohive stats and erase`.

### Task LU.9: The TUI, chat hidden

**Files:**
- Modify: `crates/duohive-tui/src/keymap.rs` (action `toggle_chat`, key `c`, context Everywhere, rebindable), `crates/duohive-tui/src/focus.rs` (order without the chat), `crates/duohive-tui/src/render/` (layout), `crates/duohive-tui/src/input.rs` (`c`, and `Command::Count` at the key and mouse handlers that the `Feature` list names)
- Test: `crates/duohive-tui/src/input/chat_toggle_tests.rs`, `crates/duohive-tui/src/render/chat_hidden_tests.rs`

**Interfaces:**
- Consumes: `Settings.show_chat` (saved through the existing settings command), `Command::Count`.

- [ ] **Step 1: Failing tests:**
  - `c_toggles_and_saves_show_chat`; `c_is_a_character_while_typing_in_the_chat_a_form_or_the_agent_pane`.
  - `tab_skips_the_chat_while_hidden`; `ctrl_up_and_down_do_nothing_while_hidden`.
  - `showing_the_chat_again_restores_history_and_draft`.
  - `a_duo_action_line_shows_in_the_footer_for_four_seconds_while_hidden`.
  - `enter_on_duos_row_types_into_duo_while_the_chat_is_hidden`.
  - Snapshots (insta) at 80×24, 100×30 and 120×36, hidden and shown, with a queue of three cards and a footer line (Review Focus 5): the agent pane takes the chat's rows and nothing overflows.
  - `rebinding_c_is_checked_for_clashes_in_the_keys_screen`.
  - `a_saved_binding_of_c_wins_and_toggle_chat_is_in_new_defaults`: add `ActionId::ToggleChat` to `NEW_DEFAULTS` (`keymap.rs`); with `[keys] move = "c"` saved, `c` still moves and the Keys screen shows `toggle_chat: c is taken by move`.
  - `a_click_on_the_footer_chat_hint_shows_the_chat_and_a_click_on_its_title_hides_it` (UI §3, mouse parity).
  - `counts_are_sent_for_each_feature_in_the_list` (one test per `Feature` group).
- [ ] **Step 2: Run** `cargo test -p duohive-tui chat_` — expected: FAIL.
- [ ] **Step 3: Implement** the layout rule of UI §3 (0 chat rows, the agent pane takes them) and the key.
- [ ] **Step 4: Run** `cargo test -p duohive-tui` and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: the chat pane is hidden by default; c toggles it`.

### Task LU.10: The TUI, review card and Settings

**Files:**
- Modify: `crates/duohive-tui/src/card_dialog/` (the review variant and the `Why` row), `crates/duohive-tui/src/forms/settings.rs` (the *Learn* section), `crates/duohive-tui/src/render/` (the Needs you row)
- Test: `crates/duohive-tui/src/card_dialog/review_tests.rs`, `crates/duohive-tui/src/forms/settings_learn_tests.rs`

- [ ] **Step 1: Failing tests:**
  - `the_review_card_dialog_matches_ui_4_14` (snapshot; `e` is disabled and skipped; focus starts on Reject).
  - `the_needs_you_row_reads_review_with_the_task_count`.
  - `a_proposal_from_a_review_shows_a_why_row_cut_at_two_hundred_characters`.
  - `settings_learn_rows_toggle_record_usage_and_offer_reviews`.
  - `review_now_raises_the_card_only_when_a_finished_task_exists`.
  - `erase_asks_first_and_clears_after_yes` (the confirmation of UI §4.8).
- [ ] **Step 2: Run** `cargo test -p duohive-tui review` — expected: FAIL.
- [ ] **Step 3: Implement** with the existing card dialog and form components.
- [ ] **Step 4: Run** `cargo test -p duohive-tui` and `make check` — expected: PASS.
- [ ] **Step 5: Commit** `feat: review card dialog and Learn settings`.

### Task LU.11: Acceptance and docs

**Files:**
- Modify: `docs/plans/status.md`, this plan's `State`, `docs/plans/v1.1-roadmap.md`, `docs/guide.md`, `CHANGELOG.md`, `docs/plans/bench-results.md`

- [ ] **Step 1:** Run `duohive bench --gate` at 10 and 100 agents with recording on; expected: every target still met (the flush is counted in idle CPU). A miss is a task to fix, not a note.
- [ ] **Step 2:** Hand check in iTerm2 at 80×24 and 160×48 with real Claude Code and OpenCode agents: finish 20 tasks, answer the review card, approve one proposal, reject one, run `duohive stats`, erase, press `c`.
- [ ] **Step 3:** Update the guide (the chat starts hidden and `c`; `duohive stats`; the review card), `README.md` line 58 (the README says "No telemetry" until this ships; then it says DuoHive sends nothing and a review you approve shows its figures to Duo's model), the changelog, the status board and this plan's `State`; correct any living document the build showed wrong.
- [ ] **Step 4: Run** `make check` and `scripts/check-docs.sh` — expected: PASS.
- [ ] **Step 5: Commit** `docs: learn from use is built`.

## After it ships: choosing the next milestone

This is the author's step, not a build task.
After about two weeks of daily use, run `duohive stats` and decide from the figures: whether the chat pane earns its space (feature counts for *chat shown* and *chat sent*), how often `enter` on Duo is used, which roles end by being stopped, and which review proposals were accepted.
Then choose the next milestone from the open candidates: [#92](https://github.com/duongnv129/duohive/issues/92) (Duo chat and autostart), [#93](https://github.com/duongnv129/duohive/issues/93) (CPU and memory monitor) and [#94](https://github.com/duongnv129/duohive/issues/94) (the six candidate features).
