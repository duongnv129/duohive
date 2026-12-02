# Pick up where you left off — Implementation Plan

**State:** Built · tasks RR.1 to RR.9 on the branch `feat/restart-resume`, not released; the hand check (RR.10 step 2) is open

**History:** Plan, 2026-12-01. The author chose approach A (keep the session row, resume from it), no nudge, and resuming only agents that were working, waiting or starting. The design is in the three living documents; this plan holds tasks, tests and order only.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** After a reboot, DuoHive resumes the agents that were working, waiting or starting in their own CLI sessions, and the org pane comes back with its folds and selection.

**Architecture:** A running agent whose window is gone at start-up keeps a `stopped` session row marked `interrupted_from`. A restore queue in the engine lists each marked agent's sessions through the existing session catalog and resumes the saved one through the existing `ResumeSession` path, three at a time, Duo first. Folds and the selected row are saved by the TUI loop through a new command and stored in a `ui_state` table.

**Tech stack:** Rust 1.99.0, edition 2024; Ratatui and crossterm (pinned with `=`); rusqlite; serde.

**Specs (the plan argues from these):** [PRD *Pick up where you left off (v1.1)*](../product/prd.md) · [TD §5.7](../design/technical-design.md#57-pick-up-after-a-restart-v11), §7, §8 · [UI/UX spec](../ux/ui-spec.md) §4.1.2, §4.1.5, §4.10. No behaviour changes in this plan; a task that contradicts a spec stops and goes to the author.

## Global Constraints

Every task includes these (from [AGENTS.md](../../AGENTS.md) and Phase 0's [Global Constraints](phase-0-plan.md#global-constraints)):

- Toolchain 1.99.0, edition 2024, licence Apache-2.0. `make check` (format, clippy, tests, `cargo deny`, `typos`) passes before every commit. Conventional commits; never a `Co-Authored-By` line; never push.
- No `unwrap`/`expect` outside tests; no `unsafe`.
- `duohive-core` does no I/O and depends on no `duohive-*` crate; the other crates depend only on `duohive-core`; only `duohive` depends on all.
- Never modify the user's global CLI configuration. No `std::env::set_var` in tests; tmux tests use a throwaway socket, never `duohive`.
- Test first. Migrations are append-only: this plan adds migration 9 and edits none before it.
- Docs change with the code, in place, and stay light (AGENTS.md *Keep `docs/` clean and light*).

## Review Focus

Failure modes the spec implies, most likely first; each has a test in the owning task.

1. A marked row for an agent the org no longer names (edited while closed): the row is deleted, nothing resumes, nothing crashes (RR.4, `marked_row_of_an_unknown_agent_is_deleted`).
2. The user presses `s`, gives work, deletes or renames a queued agent, before its turn or while its listing is in flight: it is never resumed over what they asked for, and the row the new start saved is never deleted by the old answer (RR.5, `a_started_agent_is_skipped_by_the_queue`, `a_start_during_the_listing_is_not_touched`).
3. DuoHive closes or the machine restarts again mid-restore: unresumed agents keep their mark and come back at the next start, unless `resume_after_restart` was turned off meanwhile, which clears the marks (RR.4, `marked_stopped_row_survives_a_second_start`, `setting_off_clears_retained_marks`).
4. The saved session is gone, held by another agent, or the CLI is missing: `stopped` with `couldn't resume · <reason>`, mark cleared, no retry (RR.5).
5. `r` pressed on an agent still queued for restore: a refusal, not a second listing that would steal the answer (RR.5, `restore_requests_its_own_listing_but_r_is_refused`).
6. A worktree check runs while a marked agent waits in the queue: a merged, clean worktree the agent's session ran in is not removed before the resume (RR.4, `a_marked_agents_worktree_survives_a_check`).
7. A stored `ui_state` value that is not valid JSON, or names a team, role or agent the org no longer has: defaults and no notice (RR.3, RR.8).

## Decisions

| # | Decision |
|---|---|
| RR-D1 | **Reuse the listing and resume path.** The restore queue calls `list_sessions` and `resume_session`. Listings made for a restore are answered inside the engine and never emit `SessionsListed` or `SessionsUnreadable`, which would open the picker. |
| RR-D2 | **The mark lives on `SessionRow`** (`interrupted_from`), with the `ui_state` table, in one migration (9). |
| RR-D3 | **The row note reuses `notice`.** `AgentRt` keeps the untested-version note and the restore note apart and shows them joined with ` · `. |
| RR-D4 | **View state is saved from the one place that sees every input:** the TUI loop compares `view_state()` before and after each key or mouse event. No per-widget saves. |
| RR-D5 | **No automated end-to-end test.** The e2e fixtures have no session files to resume from. RR.10 is a hand check; `tmux -L duohive kill-server` with DuoHive closed stands in for a reboot. |

## File structure

| Crate | New | Modified |
|---|---|---|
| `duohive-core` | `src/restore.rs` (types); `src/engine/restore.rs` with `restore/tests.rs` | `src/ports.rs` (`SessionRow`, `Store`), `src/settings.rs`, `src/command.rs`, `src/event.rs`, `src/testkit.rs`, `src/engine/{mod,reconnect,resume,lifecycle,worktrees}.rs` |
| `duohive-store` | | `src/db.rs` (migration 9), `src/sqlite_store.rs`, `src/settings_file.rs` tests |
| `duohive-tui` | | `src/model.rs`, `src/app.rs`, `src/forms/settings.rs`, `src/render/{settings,agent_pane}.rs`, `src/input.rs` |
| docs | | TD §5.7 and §7, UI §4.10, `CHANGELOG.md`, [status.md](status.md), [traceability](v1-traceability.md) |

The dependency rule (TD §3.4) is unchanged.

## Tasks

### Task RR.1: The `resume_after_restart` setting

**Files:** Modify `crates/duohive-core/src/settings.rs`; test in the same file and `crates/duohive-store/src/settings_file.rs`.

**Interfaces:** Produces `Settings.resume_after_restart: bool`, default `true`, read by RR.4.

- [ ] **Step 1: Tests.** `settings_defaults` asserts `resume_after_restart`. In the store, `resume_after_restart_round_trips` saves `false`, reloads it, and loads a file without the key as `true`.
- [ ] **Step 2: Run** `cargo test -p duohive-core settings` and `-p duohive-store settings_file`. Expected: FAIL (no field).
- [ ] **Step 3: Add** `pub resume_after_restart: bool` to `Settings` and `Default` (`true`); the struct is `#[serde(default, deny_unknown_fields)]`, so a missing key takes the default.
- [ ] **Step 4: Run** the same tests. Expected: PASS.
- [ ] **Step 5: Commit** `feat: resume_after_restart setting`.

### Task RR.2: Core types and the store port

**Files:** Create `crates/duohive-core/src/restore.rs`; modify `ports.rs`, `lib.rs`, `testkit.rs`, and every `SessionRow { .. }` literal the compiler reports.

**Interfaces:** Produces:
- `pub enum InterruptedFrom { Starting, Working, Waiting }` with `pub fn of(state: AgentState) -> Option<Self>` (`Some` only for those three), `pub fn word(self) -> &'static str`, `pub fn parse(&str) -> Option<Self>`.
- `pub struct ViewState { pub folded: BTreeSet<NodeKey>, pub selected: NodeKey }`, serde, `Default` (no folds, `NodeKey::Duo`).
- `pub const RESTORE_BATCH: usize = 3;`
- `SessionRow.interrupted_from: Option<InterruptedFrom>`.
- `Store::load_view_state(&mut self) -> Result<Option<ViewState>, StoreError>` and `Store::save_view_state(&mut self, v: &ViewState) -> Result<(), StoreError>`; `FakeStoreState.view_state: Option<ViewState>` backs the fake.

- [ ] **Step 1: Tests** in `restore.rs`: `of_marks_only_working_waiting_and_starting`, `word_and_parse_round_trip`, `view_state_serde_round_trips`.
- [ ] **Step 2: Run** `cargo test -p duohive-core restore`. Expected: FAIL.
- [ ] **Step 3: Implement** the types, the `Store` methods and the fake. Every existing `SessionRow` literal gets `interrupted_from: None`.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS (the sqlite store gets stubs returning `Ok(None)` and `Ok(())` until RR.3, marked `// RR.3`).
- [ ] **Step 5: Commit** `feat: restore types and the view-state store port`.

### Task RR.3: Migration 9 and the sqlite store

**Files:** Modify `crates/duohive-store/src/db.rs`, `sqlite_store.rs`.

**Interfaces:** Consumes RR.2's types. Produces `sessions.interrupted_from TEXT` and `ui_state(key TEXT PRIMARY KEY, value TEXT NOT NULL)`; `read_row` and `save_session` carry the mark; `load_view_state`/`save_view_state` store keys `folded` (JSON array of `NodeKey`) and `selected` (one `NodeKey` as JSON).

- [ ] **Step 1: Tests** in `sqlite_store.rs`: `session_row_keeps_interrupted_from`, `view_state_round_trips`, `view_state_with_invalid_json_loads_as_none`, `migration_9_applies_to_a_v8_database` (open a database at `user_version` 8, reopen, both objects exist).
- [ ] **Step 2: Run** `cargo test -p duohive-store`. Expected: FAIL.
- [ ] **Step 3: Append** migration 9 (`ALTER TABLE sessions ADD COLUMN interrupted_from TEXT; CREATE TABLE ui_state (...)`). `read_row` parses the word with `InterruptedFrom::parse` (an unknown word reads as `None`). `load_view_state` returns `Ok(None)` when either key is missing or does not parse.
- [ ] **Step 4: Run** the store tests. Expected: PASS.
- [ ] **Step 5: Commit** `feat(store): migration 9, the restore mark and view state`.

### Task RR.4: Mark interrupted agents and keep their rows

**Files:** Modify `crates/duohive-core/src/engine/{mod,reconnect,lifecycle}.rs`; tests in `engine/reconnect/tests.rs`.

**Interfaces:** Consumes RR.1 to RR.3. Produces `AgentRt.interrupted_from: Option<InterruptedFrom>`; `save_row` writes it; `change_with` keeps the row (saves, does not delete) and the agent's `worktree` when it reaches `Stopped` with the mark set; a launch clears the mark; `Engine::in_use` (worktrees) counts a marked agent as holding its worktree.

- [ ] **Step 1: Tests** (each builds a `Harness`, `put`s a row, runs `start_up` and an empty `inventory`):
  - `working_agent_with_no_window_is_kept_marked` (state `stopped`, row present, `interrupted_from == Some(Working)`, no error, not in Needs you). The same for `waiting` and `starting`.
  - `idle_finished_and_missing_session_id_are_deleted` (idle, finished, and a working row with `cli_session_id: None`).
  - `setting_off_deletes_the_row` (`resume_after_restart = false` when the window is found gone) and `setting_off_clears_retained_marks` (a marked stopped row at a start with the setting off is deleted and not queued).
  - `a_marked_agents_worktree_survives_a_check` (a merged, clean worktree row for the marked agent stays `in use` through a worktree check while the agent is queued).
  - `marked_stopped_row_survives_a_second_start` (a stopped row with the mark is restored and kept).
  - `marked_row_of_an_unknown_agent_is_deleted`.
  - `starting_clears_the_mark` (`h.start(agent)` saves a row without it) and `stopping_a_resumed_agent_deletes_the_row`.
- [ ] **Step 2: Run** `cargo test -p duohive-core reconnect`. Expected: FAIL.
- [ ] **Step 3: Implement.** In `match_windows`' `None if running` arm, set the mark when `self.settings.resume_after_restart` is on, `rt.cli_session_id` passes `is_valid_session_id`, and `InterruptedFrom::of(state)` is `Some`, then stop as before. In `change_with`, `to == Stopped` deletes the row only when the mark is `None`. In `start_up`, the "stopped means no row" partition keeps stopped rows that have the mark (restored as stopped) only while `resume_after_restart` is on; with it off they are deleted like any stopped row. `change_with` and `update_run` clear `rt.worktree` on `Stopped` only when there is no mark, and `Engine::in_use` adds `rt.interrupted_from.is_some() && rt.worktree == Some(row.task)`. `restore()` copies the mark into `AgentRt`; the launch path sets it to `None`.
- [ ] **Step 4: Run** the engine tests. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): keep a marked stopped row when a running agent's window is gone`.

### Task RR.5: The restore queue

**Files:** Create `crates/duohive-core/src/engine/restore.rs` and `restore/tests.rs`; modify `engine/mod.rs` (a `restore: Restore` field), `engine/reconnect.rs` (`finish_reconnect`), `engine/resume.rs`, `event.rs`.

**Interfaces:** Produces `struct Restore { queue: VecDeque<AgentName>, in_flight: HashSet<AgentName>, total: u32, done: u32 }`; `Event::RestoreProgress { total: u32, done: u32 }`; `Engine::start_restore(&mut self, out: &mut Vec<Event>)`, `Engine::pump_restore`, `Engine::restore_listed(&mut self, agent: AgentName, result: Result<Vec<SessionInfo>, CatalogError>) -> Vec<Event>`. In `resume.rs`, the body of `on_sessions_listed` moves into `store_listing(&mut self, agent, result) -> Result<Vec<SessionInfo>, String>`, which both the picker path and the restore path call (RR-D1).

- [ ] **Step 1: Tests** in `restore/tests.rs`, with `FakeSessionCatalog` and a harness holding marked rows:
  - `queue_is_duo_first_then_tree_order` and `at_most_three_are_in_flight` (five marked agents, `catalog.requests` has three until one is answered).
  - `found_session_resumes_it`: answering `SessionsListed` with the saved id launches with `ResumeTarget { session_id, cwd }`, emits no `Event::SessionsListed`, and the next agent's request goes out.
  - `missing_session_stops_with_a_note`: `couldn't resume · session not found`, mark and row cleared.
  - `held_session_is_refused`: another agent's live `cli_session_id` gives `couldn't resume · <agent> is using this session`.
  - `unreadable_listing_and_missing_cli_stop_with_the_reason`.
  - `failed_launch_is_errored_not_retried`.
  - `a_started_agent_is_skipped_by_the_queue`; `a_deleted_or_renamed_agent_is_skipped_by_the_queue` (no panic; the renamed agent keeps its mark under the new name); `a_start_during_the_listing_is_not_touched` (the user starts the agent while its listing is in flight; a late "not found" answer is dropped, the new session row stays and no note is set); `restore_requests_its_own_listing_but_r_is_refused` (`<agent> is being resumed after a restart` for the user's `ListSessions`, while the restore's own request goes out).
  - `progress_counts_up_to_total` (`RestoreProgress { total: 5, done: 0 }` first, `done == total` last).
- [ ] **Step 2: Run** `cargo test -p duohive-core restore`. Expected: FAIL.
- [ ] **Step 3: Implement.** `finish_reconnect` calls `start_restore`: queue the marked, `stopped` agents in `agent_names()` order and pump. `pump_restore` takes agents until `RESTORE_BATCH` are in flight; each is skipped when its mark is gone, the org no longer names it, or it is no longer `stopped`, else added to `in_flight` and sent to `list_sessions` (a `CommandRejected` in the returned events is a failure with that reason). `on_sessions_listed` hands the answer to `restore_listed` when the agent is in flight. A found, unheld id goes to `resume_session`; every failure clears the mark, deletes the row and records the note (RR.6). `list_sessions` (the user's command) refuses an agent that is queued or in flight; its other checks and the request itself move to `request_listing(&mut self, agent: AgentName) -> Vec<Event>`, which `pump_restore` calls directly. `restore_listed` first checks again that the agent is still marked and `stopped`, and drops the answer (counting the agent done) when it is not.
- [ ] **Step 4: Run** `cargo test -p duohive-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): the restore queue resumes marked agents three at a time`.

### Task RR.6: The row note

**Files:** Modify `engine/mod.rs`, `engine/lifecycle.rs`, `engine/restore.rs`; tests in `restore/tests.rs`.

**Interfaces:** Produces `AgentRt.restore_note: Option<String>` and `AgentRt.version_notice: Option<String>`; the shown `notice` is the two joined with ` · `, sent as `Event::AgentNoticeChanged`. The launch's untested-version code writes `version_notice`.

- [ ] **Step 1: Tests:** `resumed_agent_shows_the_note_with_its_old_state` (`resumed after restart · was working`; `waiting`, `starting` likewise), `note_clears_when_the_next_turn_starts`, `note_clears_on_a_new_launch`, `note_joins_the_untested_version_notice`, `failure_note_stays_until_the_agent_starts`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** a `refresh_notice(&mut self, agent, out)` used by the launch code and by RR.5; `change_with` clears `restore_note` when the trigger is `Launch` or the new state is `Working`.
- [ ] **Step 4: Run** `cargo test -p duohive-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): a resumed agent's row says it was resumed after a restart`.

### Task RR.7: Save and load view state in the engine

**Files:** Modify `command.rs`, `event.rs`, `engine/mod.rs`, `engine/reconnect.rs`; tests in `engine/reconnect/tests.rs`.

**Interfaces:** Produces `Command::SaveViewState(ViewState)` and `Snapshot.view_state: Option<ViewState>`. Fix any non-exhaustive `match` the compiler reports in `duohive` and `duohive-tui`.

- [ ] **Step 1: Tests:** `save_view_state_command_writes_the_store`, `a_failed_write_is_reported_not_fatal`, `snapshot_carries_the_stored_view_state`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** the command handler (store write; a failure becomes `CommandRejected` `couldn't save state: …`) and load the value in `start_up` into the `Snapshot`.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): save and load the view state`.

### Task RR.8: The TUI loads and saves view state

**Files:** Modify `crates/duohive-tui/src/model.rs`, `src/app.rs`; tests in `model.rs` and `app/tests.rs`.

**Interfaces:** Consumes RR.7. Produces `UiModel::view_state(&self) -> ViewState`; `apply_snapshot` sets `folded` and `selected` from `Snapshot.view_state` and then calls `keep_selection_valid`, which already drops unknown keys and falls back to Duo.

- [ ] **Step 1: Tests:** `snapshot_restores_folds_and_selection`, `unknown_names_in_view_state_are_ignored_and_selection_falls_back_to_duo`, and in `app/tests.rs` `folding_a_team_sends_save_view_state`, `a_key_that_changes_nothing_sends_nothing`, `nothing_is_sent_before_the_first_snapshot`.
- [ ] **Step 2: Run** `cargo test -p duohive-tui`. Expected: FAIL.
- [ ] **Step 3: Implement.** In `run_loop`, after the key and mouse branches (where `m != before` is computed), send `Command::SaveViewState(m.view_state())` when `m.view_state() != before.view_state()` and the first snapshot has been applied (`clock.ready`).
- [ ] **Step 4: Run** the tui tests. Expected: PASS.
- [ ] **Step 5: Commit** `feat(tui): restore folds and selection, save them as they change`.

### Task RR.9: The Settings row and the banner

**Files:** Modify `crates/duohive-tui/src/forms/settings.rs`, `src/render/settings.rs`, `src/render/agent_pane.rs`, `src/model.rs`; update the affected insta snapshots.

**Interfaces:** Produces `SettingsRow::ResumeAfterRestart` toggled by `toggled`; `UiModel.restoring: Option<(u32, u32)>` set by `Event::RestoreProgress` and cleared when `done == total`.

- [ ] **Step 1: Tests:** `resume_after_restart_row_toggles_the_setting` (key and click), a Settings screen snapshot with the *Restart* group as in UI §4.10, `banner_says_resuming_with_the_count` (`Resuming 6 agents… 3 done`, singular for one), and `reconnecting_banner_wins_while_both_are_set`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** the row (group *Restart* between *Look* and *Keys*, the rows below move down one line each) and the banner text in `agent_pane.rs` next to `Reconnecting to N agents…`.
- [ ] **Step 4: Run** `cargo test -p duohive-tui`; review the snapshot diffs by hand. Expected: PASS.
- [ ] **Step 5: Commit** `feat(tui): the resume-after-restart setting and the Resuming banner`.

### Task RR.10: Docs, changelog and the hand check

**Files:** Modify TD §5.7 and §7, UI §4.10 (only where the build differs from the design), `CHANGELOG.md` (`[Unreleased]`, `### Added`), [status.md](status.md), [traceability](v1-traceability.md), this plan's `State` line.

- [ ] **Step 1: Docs.** Correct any spec sentence the build contradicts, in place. Set this plan to `State: Built`. Move its `status.md` row to *Built* and list the hand check under *Open: author*.
- [ ] **Step 2: Hand check (for the author, RR-D5).** With 3 real agents working (Claude Code and OpenCode), quit DuoHive, run `tmux -L duohive kill-server`, start DuoHive. Expected: the banner `Resuming 3 agents…`, Duo first, each agent back in its own session with `resumed after restart · was working` under its row, nothing typed into it; folds and the selected row as left; with `resume_after_restart` off the agents stay stopped. Also check an agent whose session file was deleted (`couldn't resume · session not found`).
- [ ] **Step 3: Gate and commit** `make check`, then `docs: the restart resume as built`.

## Spec coverage

| Spec | Task |
|---|---|
| TD §5.7 the mark; setting it; start-up keeps marked rows | RR.2, RR.3, RR.4 |
| TD §5.7 queue, per-agent steps, no nudge, failures | RR.5 |
| TD §5.7 note; UI §4.1.5 notice line | RR.6 |
| TD §5.7 banner; UI §4.1.2 | RR.5 (event), RR.9 |
| TD §5.7 view state; PRD *the org pane comes back* | RR.3, RR.7, RR.8 |
| Setting `resume_after_restart`; UI §4.10 | RR.1, RR.9 |
| TD §8 error rows | RR.5 |
