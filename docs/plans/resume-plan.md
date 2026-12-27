# DuoHive Implementation Plan — Resume an old session

**State:** Shipped in 0.1.0-alpha.3 (#59) · the hand check (R.14) and the author decisions are not recorded as closed (see [Open items](#open-items))

**History:** Plan, drafted 2026-10-31 · tasks R.1 to R.13 built on the branch `feat/resume-session` (2026-11-01), not released · awaiting the hand check (R.14 step 1, [spike report R4](spike-report.md#r4-hand-check-author)) and the author decisions in the [open items](#open-items) · planned as v1.1, part of v1 since 2026-12-27, which is why its decisions are numbered `V11-`.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `r` on a stopped or errored agent opens a picker of the Claude Code or OpenCode sessions in the agent's directory and kept worktrees, and the agent continues the chosen session at rest, with its full context.

**Architecture:** The core owns the types and a `SessionCatalog` port (no I/O). `duohive-cli` implements it by reading Claude Code's session files and running `opencode session list`; the binary calls it off the core task, as it does for model lists, and answers with an `Input`. The engine marks sessions in use from a new `sessions.cli_session_id` column, and resumes through the existing launch path with a `resume` field on `LaunchSpec`. The picker is a new TUI dialog.

**Tech stack:** Rust 1.99.0, edition 2024; Ratatui and crossterm (pinned with `=`); rusqlite; tokio `spawn_blocking`; `serde_json`.

**Specs (the plan argues from these; read them first):** [PRD *Resume an old session*](../product/prd.md) · [UI §4.13](../ux/ui-spec.md) · [TD §5.6](../design/technical-design.md#56-resume-an-old-session). No behaviour changes in this plan; a spike that contradicts a spec stops the task and goes to the author (V11-D2).

## Global Constraints

Every task includes these (from [AGENTS.md](../../AGENTS.md) and Phase 0's [Global Constraints](phase-0-plan.md#global-constraints)):

- Toolchain 1.99.0, edition 2024, licence Apache-2.0. `make check` (format, clippy, tests, `cargo deny`, `typos`) passes before every commit. Conventional commits; never a `Co-Authored-By` line; never push.
- No `unwrap`/`expect` outside tests; no `unsafe`.
- `duohive-core` does no I/O and depends on no `duohive-*` crate; the other crates depend only on `duohive-core`; only `duohive` depends on all.
- Never modify the user's global CLI configuration: reading `~/.claude/projects/` and running `opencode session list` are read-only.
- No `std::env::set_var` in tests; tmux tests use a throwaway socket, never `duohive`.
- Supported CLIs: Claude Code and OpenCode only.
- Test first, except for the spikes (V11-D1).
- A session id reaches a command only as one argument in `LaunchCommand.args` (passed verbatim), never inside a shell string.

## Review Focus

The specs are silent on these; each has a test in the owning task, most likely first.

1. A session file that is huge, truncated, empty or not JSON, or a title with control characters or ANSI escapes: the entry is skipped or sanitised, the picker never crashes or garbles the screen (R.9, `claude_catalog_skips_unreadable_files`, `title_strips_control_characters`).
2. A session directory spelled differently from the agent's (trailing slash, `~`, a symlink): it still matches (R.9, `directory_match_resolves_symlinks_and_slashes`).
3. Two agents resume the same session in the same moment, before either hook has recorded an id: the second is refused (R.8, `second_resume_of_same_session_is_refused`; the id is recorded at launch, not only from the hook).
4. A session id that is not a plain id (spaces, quotes, `;`): refused before launch (R.8, `resume_rejects_odd_session_id`).
5. Thousands of sessions in one directory: listing stays off the core task and the picker stays responsive (R.9, `claude_catalog_reads_metadata_only`; open question V11-Q2 on a cap).

## Author decisions

| # | Decision |
|---|---|
| V11-D1 | **Spikes first, no tests.** R.1 to R.3 are throwaway spikes like S1 to S4 (TD §5.2); their results go in [spike-report.md](spike-report.md). Every task after them is test first. |
| V11-D2 | **A spike never changes behaviour on its own.** Where a result contradicts the PRD or UI, the task marked *Fallback* says what to do for the code; if the fallback changes what the user sees, the task stops and the author decides before the docs change. |
| V11-D3 | **Listing is a port, answered by an `Input`** (the model-list pattern in `duohive/src/system/models.rs`): the engine asks, the binary reads on `spawn_blocking`, the answer arrives as `Input::SessionsListed`. The core task never blocks. (My call, as the closest existing pattern.) |
| V11-D4 | **The session id is recorded twice:** at launch (the id we resumed) and from the first hook (a fresh session's id). The first closes the same-moment race; the second covers sessions DuoHive did not choose. (My call, from Review Focus 3.) |

## Spec coverage

| Spec | Task |
|---|---|
| PRD: `r` asked for, never automatic; `s` still fresh; running agent says stop first | R.7, R.12 |
| PRD: picker, search, count, newest first | R.13 |
| PRD: sessions in the agent's directory and kept worktrees, including ones started outside DuoHive | R.7, R.9, R.10 |
| PRD: Claude Code reader, unreadable format shows a note, tested versions | R.9, R.14 |
| PRD: OpenCode list kept to those directories | R.2, R.10 |
| PRD: `in use by <agent>` and the recorded session id | R.5, R.6, R.7 |
| PRD: resume continues the original session, hooks/token/role instructions as any start, at rest, no task, queued messages at first rest | R.8, R.9, R.10 |
| PRD: written in the last 5 minutes warns and confirms | R.13 |
| UI §4.13: entries, `worktree <task-id>`, empty, unreadable copy | R.13 |
| UI §4.13: errored agent closes its still-up session first | R.8 |
| UI §4.13 *Where `r` appears* (key table, key map, footer, node menu, Keys screen) | R.12 |
| TD §5.6 spikes R1 to R3 | R.1 to R.3 |
| TD §5.6 port, commands and events, column, launch, worktree re-mark | R.4 to R.8 |
| TD §8, §9, §13 rows | R.14 |

## File structure

| Crate | New | Modified |
|---|---|---|
| `duohive-core` | `src/session_catalog.rs` (types, port); `src/engine/resume.rs` with `resume/tests.rs` | `src/ports.rs` (`SessionRow.cli_session_id`), `src/adapter.rs` (`cli_session_id`), `src/launch.rs` (`LaunchSpec.resume`), `src/command.rs`, `src/event.rs`, `src/engine/{mod,lifecycle,signals}.rs`, `src/testkit.rs` |
| `duohive-store` | | `src/db.rs` (migration 8), `src/sqlite_store.rs` |
| `duohive-cli` | `src/claude_sessions.rs`; `src/opencode_sessions.rs`; fixtures under `tests/fixtures/sessions/` | `src/claude.rs`, `src/opencode.rs` (resume launch, `cli_session_id`), `src/lib.rs` |
| `duohive` | `src/system/sessions.rs` | `src/system/mod.rs`, `src/main.rs` wiring |
| `duohive-tui` | `src/forms/resume_picker.rs`; `src/render/resume.rs`; `src/input/resume_tests.rs`; `src/render/resume_tests.rs` | `src/keymap.rs`, `src/model.rs`, `src/input.rs`, `input/panes.rs`, `input/mouse.rs`, `render/{help,org_pane,menu}.rs` |
| docs | | `spike-report.md`, TD, UI, PRD, roadmap, traceability, status |

Dependency rule (TD §3.4) is unchanged: `SessionCatalog` is a trait in core; its implementations live in `duohive-cli`.

## Tasks

Order: R.1 to R.3 (spikes, can run in parallel), then R.4, R.5, R.6, R.7, R.8, R.9 and R.10 (parallel after R.4), R.11, R.12, R.13, R.14. Every task from R.4 on ends with `make check` and a conventional commit on its own branch.

### Task R.1: Spike R1 — Claude Code `--resume`

**Files:** `docs/plans/spike-report.md` (new section *R1*). No product code.

- [ ] **Step 1: Run the checks** against the pinned Claude Code version, in a throwaway directory with a throwaway session, and record the command and result for each:
  - `claude --resume <id>` together with `--settings <file>`, `--append-system-prompt`, `--mcp-config` and `--model`: starts, shows the old conversation, takes the per-launch hooks.
  - The `SessionStart` payload: does it carry `session_id`, and is it the original id after a resume (or a new one)?
  - The session files under `~/.claude/projects/<folder>/`: how a directory maps to `<folder>`; which fields give the title, last-written time (file mtime), git branch and size; how a session with no title shows its first prompt.
  - A worktree directory: where its sessions are stored.
- [ ] **Step 2: Write the findings and the exact reader rules** (file glob, JSON fields, folder-name encoding) in `spike-report.md`, with the CLI version.
- [ ] **Step 3: Commit.** `docs: spike R1, claude code resume`

**Fallbacks (record the one that applies):**
- *`--resume` refuses one of the per-launch flags:* R.9 omits that flag on resume and the task stops for the author (the role instructions or hooks would be lost).
- *The hook `session_id` is absent or changes after a resume:* R.6 records the id we launched with (V11-D4) and, for a fresh session, the newest session file's id in the directory after `SessionStart`.
- *The title, branch or size is not in the file:* the picker shows what exists; a missing field is left out of the line (UI §4.13 already cuts a missing title to the first prompt).

### Task R.2: Spike R2 — OpenCode session list and `--session`

**Files:** `docs/plans/spike-report.md` (section *R2*). No product code.

- [ ] **Step 1: Run the checks** on the pinned OpenCode version: `opencode session list --format json` (fields: id, title, directory, branch, size, last-written time; does it list a whole project or the current directory); `opencode --standalone --session <id>` with `OPENCODE_CONFIG` and DuoHive's plugin: resumes from the session's own directory, shows the old conversation, hooks fire.
- [ ] **Step 2: Record the field names, the filtering rule** (by directory in the JSON, or by running the command in each directory), and the version.
- [ ] **Step 3: Commit.** `docs: spike R2, opencode session list`

**Fallbacks:**
- *No directory field:* R.10 runs the command once per directory with that as its working directory and keeps what it lists.
- *No size:* the line omits size. *No last-written time:* every OpenCode resume asks the 5-minute confirmation (the safe side); the author is told, since the UI shows it more often.
- *`--session` does not resume under `--standalone`:* stop and report; OpenCode resume cannot ship until the author decides.

### Task R.3: Spike R3 — the OpenCode plugin's session id

**Files:** `docs/plans/spike-report.md` (section *R3*); a scratch copy of the plugin, not committed.

- [ ] **Step 1: In a scratch plugin,** log what `setup(ctx)` and the bus events (`session.created`, `chat.message`) expose: is there a session id, and is it the id `opencode session list` shows and `--session` takes?
- [ ] **Step 2: Record the field and the event** that carries it.
- [ ] **Step 3: Commit.** `docs: spike R3, opencode plugin session id`

**Fallback:** *no id reaches the plugin:* OpenCode sessions record `cli_session_id` at launch only (V11-D4); a session another DuoHive agent started fresh cannot be marked in use, so only the 5-minute warning guards it. Report to the author; the PRD's refusal then holds for Claude Code and for resumed OpenCode sessions only.

### Task R.4: Core types, port, commands and events

**Files:** Create `duohive-core/src/session_catalog.rs`. Modify `lib.rs`, `ports.rs`, `command.rs`, `event.rs`, `engine/mod.rs` (`Input::SessionsListed`), `testkit.rs`.

**Interfaces:**
- Produces: `pub struct SessionInfo { pub id: String, pub title: String, pub updated_ms: u64, pub branch: Option<String>, pub size_bytes: u64, pub dir: PathBuf, pub worktree: Option<TaskId>, pub in_use_by: Option<AgentName> }`; `pub enum CatalogError { Unreadable(String) }` (a `Display` impl gives the reason); `pub trait SessionCatalog: Send { fn request(&mut self, agent: &AgentName, cli: CliKind, dirs: Vec<(PathBuf, Option<TaskId>)>); }` (fire and forget; the answer is an `Input`).
- Produces: `Command::ListSessions { agent: AgentName }`, `Command::ResumeSession { agent: AgentName, session_id: String }`; `Event::SessionsListed { agent, sessions: Vec<SessionInfo> }`, `Event::SessionsUnreadable { agent, reason: String }`; `Input::SessionsListed { agent, result: Result<Vec<SessionInfo>, CatalogError> }`.
- Produces: in `testkit`, `FakeSessionCatalog` recording requests and replaying a canned result.

- [ ] **Step 1: Write the failing tests** (`session_catalog.rs` inline): `session_info_serde_round_trip`; `catalog_error_display_is_the_reason`; in `event.rs` tests, the new events serialise (commands and events are plain serialisable enums, TD §3.2).
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-core -- session_catalog`
- [ ] **Step 3: Implement** the types, the trait, the enum variants and the fake; add the port to the engine's `Ports` struct.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: session catalog port and resume commands`

### Task R.5: Store — `sessions.cli_session_id`

**Files:** Modify `duohive-store/src/db.rs` (migration 8, append-only), `sqlite_store.rs`; `duohive-core/src/ports.rs` (`SessionRow.cli_session_id: Option<String>`).

- [ ] **Step 1: Write the failing tests** (`sqlite_store` tests): `cli_session_id_round_trips`; `migration_8_keeps_existing_rows` (a database at version 7 with a session row opens at 8 with `cli_session_id` NULL); `stopped_row_delete_removes_the_id` (TD §7: a stopped agent's row, and so its id, is deleted).
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-store -- cli_session_id migration_8`
- [ ] **Step 3: Implement** `ALTER TABLE sessions ADD COLUMN cli_session_id TEXT;` as the next entry in `MIGRATIONS`, and read/write it in `save_session`/`load_sessions`.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: store the cli session id`

### Task R.6: Hook session id

**Files:** Modify `duohive-core/src/adapter.rs`, `engine/signals.rs`; `duohive-cli/src/{claude,opencode}.rs`.

**Interfaces:**
- Produces: `CliAdapter::cli_session_id(&self, event: &str, payload: &serde_json::Value) -> Option<String>` (default `None`); Claude Code reads `session_id` from `SessionStart`; OpenCode reads the field R.3 found.
- Consumes: `SessionRow.cli_session_id` (R.5).

- [ ] **Step 1: Write the failing tests:** adapters: `claude_session_start_yields_session_id`, `claude_other_events_yield_none`, `opencode_session_start_yields_session_id` (with a recorded payload from R.1/R.3); engine: `first_hook_records_cli_session_id`, `later_hooks_do_not_overwrite_it`, `id_with_odd_characters_is_ignored`.
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-core -p duohive-cli -- cli_session_id`
- [ ] **Step 3: Implement** the trait method and have `on_hook` store the first id a launch reports. *Fallbacks:* as R.1 and R.3 (use the launch id; the newest file's id).
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: record the cli session id from hooks`

### Task R.7: Engine — `ListSessions`

**Files:** Create `duohive-core/src/engine/resume.rs` and `resume/tests.rs`. Modify `engine/mod.rs` (dispatch).

**Interfaces:**
- Consumes: `SessionCatalog::request`, `WorktreeRow`s (TD §5.3), `SessionRow.cli_session_id`.
- Produces: `Engine::list_sessions(&mut self, agent: AgentName) -> Vec<Event>`; `Engine::on_sessions_listed(&mut self, agent, result) -> Vec<Event>` marks `in_use_by` and emits `SessionsListed` or `SessionsUnreadable`.

- [ ] **Step 1: Write the failing tests** (`resume/tests.rs`): `list_asks_for_the_agent_directory_and_each_kept_worktree`; `list_refused_while_running` (`<agent> is running · stop it first`; the TUI note adds the active Start / stop key); `list_refused_for_unknown_agent`; `list_refused_while_worktree_is_being_created` (`<agent> is getting a worktree ready`, P2-D20); `in_use_marks_a_session_held_by_another_running_agent`; `in_use_marks_errored_agent_with_window_up`; `in_use_ignores_stopped_and_crash_errored_agents`; `own_session_is_never_in_use_by_itself`; `unreadable_answer_becomes_sessions_unreadable`.
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-core -- resume`
- [ ] **Step 3: Implement** `list_sessions` (the same guards as `start_agent`, then `dirs` = the resolved directory plus each kept worktree's path) and `on_sessions_listed` (the in-use rule from TD §5.6).
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: list sessions for resume`

### Task R.8: Engine — `ResumeSession` and the launch

**Files:** Modify `duohive-core/src/launch.rs` (`LaunchSpec.resume: Option<ResumeTarget>`; `pub struct ResumeTarget { pub session_id: String, pub cwd: PathBuf }`), `engine/{resume,lifecycle}.rs`.

**Interfaces:** Produces `Engine::resume_session(&mut self, agent: AgentName, session_id: String) -> Vec<Event>`; `launch()` takes the resume target and sets `LaunchSpec.task = None`.

- [ ] **Step 1: Write the failing tests:** `resume_launches_with_the_session_and_no_task`; `resume_runs_in_the_sessions_own_directory`; `resume_in_a_kept_worktree_marks_it_in_use_again` (`sessions.worktree` set, TD §5.3); `resume_on_errored_agent_kills_its_window_first`; `resume_refused_while_running`; `resume_refused_when_session_in_use_by_another_agent` (`<agent> is using this session`); `second_resume_of_same_session_is_refused` (Review Focus 3); `resume_rejects_odd_session_id` (Review Focus 4); `resume_records_the_launch_session_id` (V11-D4); `queued_messages_arrive_at_the_first_rest_after_resume`; `resume_while_cli_not_found_errors_like_any_start`.
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-core -- resume_`
- [ ] **Step 3: Implement** `resume_session` through `launch_or_queue`'s checks (a `Command::ResumeSession` queued before the CLI inventory is the same as `StartAgent`), with the id validated as `[A-Za-z0-9_-]{1,128}`.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: resume a session through the launch path`

### Task R.9: Claude Code — launch flag and session reader

**Files:** Create `duohive-cli/src/claude_sessions.rs`, fixtures `tests/fixtures/sessions/claude/`. Modify `claude.rs`, `lib.rs`, `snapshots/`.

**Interfaces:** Produces `pub fn read_claude_sessions(home: &Path, dirs: &[(PathBuf, Option<TaskId>)], now_ms: u64) -> Result<Vec<SessionInfo>, CatalogError>` (pure over files); `ClaudeAdapter::launch` adds `--resume <id>` when `spec.resume` is set, and no task prompt.

- [ ] **Step 1: Write the failing tests:** `launch_snapshot_resume` (insta snapshot: `--resume <id>` with the per-launch `--settings`, `--append-system-prompt` and `--mcp-config`); `launch_resume_has_no_task_prompt`; `claude_catalog_lists_newest_first`; `claude_catalog_filters_to_the_given_directories`; `claude_catalog_names_the_worktree`; `claude_catalog_title_falls_back_to_first_prompt`; `claude_catalog_skips_unreadable_files` (Review Focus 1); `title_strips_control_characters`; `directory_match_resolves_symlinks_and_slashes` (Review Focus 2); `claude_catalog_reads_metadata_only` (a 100 MB file is not read whole); `untested_format_is_unreadable_not_a_crash`.
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-cli -- claude_catalog launch_resume`
- [ ] **Step 3: Implement** the reader from the rules R.1 recorded, and the flag. *Fallback (R.1):* a refused flag is omitted and the task stops for the author.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: claude code resume`

### Task R.10: OpenCode — launch flag and session list

**Files:** Create `duohive-cli/src/opencode_sessions.rs`, fixtures `tests/fixtures/sessions/opencode/`. Modify `opencode.rs`, `lib.rs`, snapshots.

**Interfaces:** Produces `pub fn parse_opencode_sessions(json: &str, dirs: &[(PathBuf, Option<TaskId>)]) -> Result<Vec<SessionInfo>, CatalogError>` and `pub fn run_opencode_session_list(dir: &Path) -> Result<String, CatalogError>` (the only part that spawns); the adapter adds `--session <id>` (with `--standalone` as today).

- [ ] **Step 1: Write the failing tests:** `launch_snapshot_resume_opencode`; `opencode_list_parses_recorded_output`; `opencode_list_keeps_only_given_directories`; `opencode_list_bad_json_is_unreadable`; `opencode_list_command_failure_is_unreadable_with_the_reason`; `opencode_titles_are_sanitised`.
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-cli -- opencode_list launch_snapshot_resume_opencode`
- [ ] **Step 3: Implement** from R.2's field names. *Fallbacks (R.2):* per-directory runs; omit size; always confirm.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: opencode resume`

### Task R.11: Binary wiring

**Files:** Create `duohive/src/system/sessions.rs`. Modify `system/mod.rs`, `main.rs`.

**Interfaces:** Consumes `SessionCatalog`, `Adapters`, `Input::SessionsListed`. Produces `pub struct SessionCatalogRunner` implementing the port: `request` spawns on `spawn_blocking`, calls the CLI's reader, and sends the `Input`.

- [ ] **Step 1: Write the failing tests** (`sessions.rs` inline, with a fake reader): `request_answers_with_an_input`; `reader_panic_becomes_unreadable_not_a_crash`; `request_does_not_block_the_caller`.
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive -- sessions`
- [ ] **Step 3: Implement** and wire it into the engine's ports in `main.rs`.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: wire the session catalog`

### Task R.12: The `r` key on every surface

**Files:** Modify `duohive-tui/src/{keymap.rs, input.rs, model.rs}`, `input/{panes,mouse}.rs`, `render/{help,org_pane,menu}.rs`; tests beside them.

**Interfaces:** Produces `ActionId::Resume` (default key `r`, Org pane context, rebindable); a `Resume…` row in an agent's node menu; the footer text; the key map and Keys screen entries. Consumes `Command::ListSessions` (R.4).

- [ ] **Step 1: Write the failing tests:** `r_on_stopped_agent_sends_list_sessions`; `r_on_errored_agent_sends_list_sessions`; `r_on_running_agent_says_stop_it_first` (footer `<agent> is running · stop it first (s)`); `r_on_team_or_role_does_nothing`; `selected_footer_adds_r_resume_for_stopped_and_errored`; `key_map_lists_r_in_the_org_column` (snapshots at 80×24 and 160×48); `node_menu_has_resume_disabled_with_reason_while_running`; `keys_screen_lists_resume_and_conflict_check_counts_it`; `every_action_has_a_click_path` (existing test, now including `Resume`).
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-tui -- resume keymap menu`
- [ ] **Step 3: Implement** the action in the registry the way `Worktrees` and `Move` are (the keymap layer from phase 4), the handler, the menu row and the render changes.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: the resume key, menu and help`

### Task R.13: The picker

**Files:** Create `duohive-tui/src/forms/resume_picker.rs`, `render/resume.rs`, `input/resume_tests.rs`, `render/resume_tests.rs`. Modify `model.rs` (`Dialog::Resume(Box<ResumePicker>)`, the `SessionsListed`/`SessionsUnreadable` events), `input.rs`.

**Interfaces:** Produces `pub struct ResumePicker { agent: AgentName, sessions: Vec<SessionInfo>, search: String, cursor: usize, confirm: Option<usize> }` with `visible(&self) -> Vec<&SessionInfo>` (search matches title and branch, newest first), `count_label(&self) -> String` (`1 of 36`, `n of total` while searching), `needs_confirm(&self, s: &SessionInfo, now_ms: u64) -> bool` (written in the last 5 minutes: `300_000` ms, a named constant).

- [ ] **Step 1: Write the failing tests:** picker: `entries_show_title_age_branch_size_newest_first`; `worktree_entries_name_the_task`; `title_less_entry_shows_first_prompt_cut_with_ellipsis`; `search_filters_by_title_and_branch_and_updates_the_count`; `esc_clears_search_then_closes`; `in_use_entry_ignores_enter_and_footer_says_who` (`<agent> is using this session`); `recent_entry_adds_may_be_open_elsewhere`; `enter_on_recent_asks_with_cancel_focused` (`Resume "<title>"? It was active 3 minutes ago and may still be open in another terminal.`); `enter_sends_resume_session`; `empty_shows_no_cli_sessions_for_dir` (`No <CLI> sessions for <dir>`, `esc close`); `unreadable_shows_couldnt_read_with_status_error_colour` (`Couldn't read <CLI>'s sessions: <reason>`, agent unchanged); mouse: `click_row_selects_and_double_click_or_enter_resumes`, `click_confirm_buttons`; render snapshots at 80×24 and 160×48 in `dark`, `light` and no-colour (state never colour-only).
- [ ] **Step 2: Run, see FAIL.** `cargo test -p duohive-tui -- resume_picker resume`
- [ ] **Step 3: Implement** the dialog, input, render (UI §4.13's mockup) and the event handling.
- [ ] **Step 4: Run, see PASS.** `make check`
- [ ] **Step 5: Commit.** `feat: the resume picker`

### Task R.14: Acceptance and docs

**Files:** `docs/plans/spike-report.md`, `docs/plans/status.md`, `docs/plans/v1-traceability.md`, `docs/plans/v1-roadmap.md`, `docs/product/prd.md`, `docs/ux/ui-spec.md`, `docs/design/technical-design.md` (§5.2 tested versions, §5.6, §7, §8, §9, §12, §13), `docs/README.md`, `README.md`. The tested-versions list in `duohive-cli`.

- [ ] **Step 1: Real-CLI check by hand** (iTerm2, 80×24 and 160×48), for each of Claude Code and OpenCode: start a session outside DuoHive; `r` on a stopped agent; resume it; the old conversation shows, no task typed; the 5-minute confirmation; a session held by another agent is refused; an errored agent resumes after its session is closed; a kept worktree's session resumes and the worktree is in use; empty and unreadable states. Record it in `spike-report.md`.
- [ ] **Step 2: Add the CLI versions** the readers were tested on to the adapters' `tested_versions` and to TD §5.2.
- [ ] **Step 3: Update the docs:** remove "(v1.1, planned)" and the pending-spike wording that the spikes settled; TD §5.6 against what was built; PRD and UI "Not in v1" lines; traceability rows to the shipped tasks; roadmap feature 1 `done <date>`; status board.
- [ ] **Step 4: `make check`, then commit.** `docs: resume an old session acceptance and status`

## TODO checklist

- [x] R.1 Spike R1 · [x] R.2 Spike R2 · [x] R.3 Spike R3
- [x] R.4 Core types and port · [x] R.5 Store column · [x] R.6 Hook session id
- [x] R.7 Engine list · [x] R.8 Engine resume
- [x] R.9 Claude Code · [x] R.10 OpenCode · [x] R.11 Binary wiring
- [x] R.12 The `r` key · [x] R.13 The picker · [ ] R.14 Acceptance (docs updated; the hand check, step 1, is open)

## Open questions (decide when the work starts)

| # | Question | Default if not decided |
|---|---|---|
| V11-Q1 | If a spike contradicts the PRD (a refused flag, no session id), is the author happy with the stated fallback or does the PRD change first? | Stop the task and ask (V11-D2) |
| V11-Q2 | Should the picker cap very long lists (for example the newest 500)? | No cap; read metadata only and scroll (Review Focus 5); add a cap only if a real directory proves slow |
| V11-Q3 | The tested-versions entries for the readers | The CLI versions the spikes ran on |

## Risks

| Risk | Mitigation |
|---|---|
| Claude Code's session files are an internal format and change | A reader per tested version, `Unreadable` for others, spike R1 first (TD §13) |
| The resumed session's id differs from the one we resumed, so the in-use rule misses it | V11-D4 records the launch id too; R.1 settles it |
| OpenCode gives no way to report its session id or directory | Fallbacks in R.2 and R.3; the 5-minute warning is the guard of last resort |
| The feature adds start-up or render cost at 100 agents | The listing runs only on `r`, off the core task; re-run `make bench-gate` in R.14 |

## Open items

The feature was built and reviewed task by task, merged in #59 and shipped in 0.1.0-alpha.3. These items were open when it merged, and no later note closes them:

- **(a) The hand check.** [Spike report R4](spike-report.md#r4-hand-check-author): Claude Code and OpenCode in iTerm2 at 80x24 and 160x48. For the author.
- **(b) AUTHOR DECISION: OpenCode entries omit branch and size.** `opencode session list` carries no branch and no size (spike R2), so an OpenCode entry shows its title, age and `worktree <task-id>` only, and the picker's search matches the title only. The PRD, TD §5.6 and UI §4.13 now say so: age always, branch and size only when the CLI provides them. Confirm the built behaviour, or choose another way.
- **(c) AUTHOR DECISION: a fresh idle OpenCode session is "in use" only after its first prompt.** OpenCode's plugin has no session id before the first prompt (spike R3), so another agent's session that has not yet had a prompt cannot be marked `in use by` (it does not yet exist in the list either). Confirm, or change the PRD and TD wording.
- **(d) Known limitation: hashed long directory names (Claude Code).** A directory name long enough that Claude Code truncates and hashes its project folder name is not matched; those sessions are not listed. Untested against a real long path.
- **(e) The count label call.** The count is `{position} of {visible}`: the position of the highlighted row within the entries that match the search (`0 of 0` when none match), and the UI spec's `(1 of 36)` is that format at the start. Author call: confirm, or change to a total-entries denominator.
- **(f) Final review triage** (reviewer's, none blocking):
  - **Shipped as-is:** engine events from `worktree_rows` are dropped on the replace-rejection and queued paths and `worktrees_stale` is set even if the launch failed; a trailing-slash directory encodes a trailing `-` and astral characters may encode as two `-` (Claude reader); the 80x24 node-menu snapshot overlaps the Needs you border and `↓ more` is cosmetic; an entry both in use and recent shows both marks and `size_text` can overflow in its column.
  - **Follow-up:** a Claude `/clear` or an in-CLI `/resume` keeps the old session id (first id wins); no cross-crate end-to-end test (a temp-HOME fixture); OpenCode runs one command per distinct directory, so a per-project dedupe would cut the wait; the worktree resume's two cwd sources and its test gaps; bidi and zero-width (`Cf`) characters are not stripped by `clean()` (R.9, R.13); id-rule tests and a code comment for the long-name limitation; consolidating the session-id rule (core `signals.rs` and `claude_sessions.rs`) into one function and the merge test's `None` tags; a near-vacuous R.11 test; the Agent pane's help column does not list `r resume`; the dead `ResumePicker.confirm` field, picker test gaps, `error_note` as a bool.
  - **Fixed after the second review (round 2):** the Claude reader canonicalises a record's `cwd` and skips a session that ran in a directory nobody asked for (it no longer lands on the first directory of a shared folder); the engine keeps one pending listing per agent and a CLI or directory fingerprint with the pending request and the cache, so a duplicate `r` sends one request and a stale answer or cache after an edit is dropped; the picker cuts an entry's leading fields before its `in use by` and `may be open elsewhere` marks.
  - **Fixed in the final fix wave:** a v1 `settings.toml` binding of `r` to another action beats Resume's default (see the keymap rule below); an empty `*.jsonl` no longer turns an empty list into `unrecognised Claude Code session format`; `r` shows `reading <CLI>'s sessions…` until the answer arrives (no lockout); the picker's search matches the cleaned text it shows; an answer is dropped while a context menu is open; the engine does not cache a listing for an unknown agent; `resume_blocked_while_replacing` asserts exactly one launch; the OpenCode runner's `try_wait` error arm kills the group and waits the child (not unit-tested: `try_wait` cannot be made to fail); the missing `action_for` test after rebinding Resume.
- **(g) AUTHOR DECISION: `entrypoint: sdk-cli` sessions.** `entrypoint: sdk-cli` sessions (non-interactive, e.g. claude-mem observer sessions) appear in the picker though Claude Code's `/resume` hides them; decide whether to hide them.
- **(h) The keymap rule for a saved `r`.** In v1 `r` was free, so a user may have saved `[keys] move = "r"`. A saved binding of `r` to another action in a shared context wins over Resume's new default: Resume is left without a key (an unbound Resume still works from the node menu), and the Keys screen shows `resume: r is taken by move · rebind it in Keys`. A saved `resume = "x"` is always honoured, with no notice. Confirm.
- **(i) Known limitation: OpenCode lists at most 1000 sessions per project.** The reader runs `opencode session list --max-count 1000` and keeps the sessions of the requested directories (TD §5.6), so in a project with more than 1000 sessions an older session in a requested directory can be missed, though the PRD says every session. Open: raise or page the listing, or accept the limit.
- **(i) A flaky test, not caused by this work.** `opencode::plugin_tests::plugin_replays_recorded_events` (node-driven) failed once under load and passed alone and on re-run.
