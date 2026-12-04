# `enter` starts or resumes a stopped agent; `s` only stops — Implementation Plan

**State:** Built: tasks ESR.1 to ESR.4 on the branch `feat/enter-start-impl`, not released

**History:** Plan, 2026-12-03. Approved by the author 2026-12-03 (UI, PRD, TD and guide edits approved first): `enter` on a stopped or errored agent opens the resume picker with `＋ New session` first (or starts at once when there are no sessions); `s` only stops; the cursor opens on New; `r` stays as an alias. Not built.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** One key brings a stopped agent up. `enter` starts a new session or resumes an old one, and `s` always stops, so a stopped agent no longer leaves you in a pane where `s` does nothing.

**Architecture:** The resume flow (§4.13) becomes the start flow. `enter` on a stopped or errored agent sends `ListSessions`; the answer either starts a new session at once (no sessions), or opens the picker with a pinned `＋ New session` row that starts one. Duo has no sessions and starts directly. `s` loses its start branch. Copy, footers and the menu follow. `duohive-core`, the engine and the commands are untouched: `StartAgent` and `ListSessions` already exist.

**Specs (already updated; the plan argues from them):** [PRD *Lifecycle*, *Resume an old session*](../product/prd.md) · [UI §4.1, §4.1.2, §4.11, §4.13](../ux/ui-spec.md) · [TD *Commands and events*](../design/technical-design.md).

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; conventional commits, no `Co-Authored-By`, no trace of Claude or Anthropic, never push; no `unwrap`/`expect` outside tests; test first; `duohive-tui` only (`duohive-core` untouched); no `std::env::set_var` in tests; files under 800 lines (`input.rs` is 982: new code goes in `input/resume.rs`, not `input.rs`). Work on the branch `feat/enter-starts-or-resumes`, never on `main`. Copy is exact:

- note on `s` for a stopped agent: `already stopped · enter start · <give work key> give work` (the key as bound, `space` by default; unbound, the last part is left out);
- stopped pane: `○ stopped · enter to start · space to give work`;
- footer for a stopped or errored agent: `enter start · z zoom · space give work`;
- picker title `Start <agent> · N sessions` (`1 session`, `0 sessions`); hint `enter start` on New, `enter resume` on a session; the row `＋ New session` with `A fresh session with no task; the agent waits, idle` under it;
- team or role note on `s`: `s stops an agent`.

## Decisions

| # | Decision |
|---|---|
| ESR-D1 | **Supersedes the `s` start of the lifecycle.** `s` stops (asks first when running, at once when errored); on a stopped agent it only says the note above. `StartStop` keeps its id `start_stop`; its label is `Stop`. |
| ESR-D2 | `enter` on a stopped or errored agent, in the org pane, in Needs you or in the agent pane (Selected mode), is `start_or_resume`. Focus stays in the pane it was pressed in. A click on a row or in the pane still only selects or focuses. |
| ESR-D3 | The picker opens on `＋ New session`. `↓` leaves it for the first session, `↑` from the first session returns to it. Typing in the search moves the highlight to the first match (or to New when none match); New is never filtered out. |
| ESR-D4 | No sessions: no picker, `StartAgent` at once, and the model records the queued start (`start_queued`) until the agent's next `AgentStatusChanged` or a refused command, so a second answer in that window queues nothing. Unreadable store: the existing footer note, and the picker opens with New only. Both only when the answer is not dropped (a dialog, menu or wizard is open, or the agent is gone) and only while the agent is still stopped or errored in the model. |
| ESR-D5 | Duo: `enter` on a stopped or errored Duo sends `StartAgent` with no listing (Duo has no picker, as `r` does nothing on it today). |
| ESR-D6 | `r` is `start_or_resume` too (action id `resume` unchanged), not shown in the footer. The menu's Resume row becomes `Start…`, shows the key `enter`, comes before Stop, and is disabled with `stop it first` while the agent runs. |

## Review Focus

1. A second `enter` while the listing is in flight, on an agent with no sessions: the second answer must not send a second `StartAgent`, even before the engine's status event arrives; a later `enter` works again after a refusal (ESR.2).
2. An answer that arrives while a dialog, a menu or the first-run wizard is open: no picker and no start (ESR.2).
3. `ListSessions` refused (`<agent> is getting a worktree ready`): the footer note shows, nothing opens, nothing starts (ESR.3).
4. A stopped or errored Duo: `enter` sends `StartAgent` and no `ListSessions`; a running Duo still types (ESR.3).
5. An errored agent: `enter` sends `ListSessions` (not `StopAgent`), `s` still sends `StopAgent`; Typing mode sends `s` and `enter` to the agent (ESR.3).

---

### Task ESR.1: The picker's `＋ New session` row

**Files:**
- Modify: `crates/duohive-tui/src/forms/resume_picker.rs` (state and movement), `crates/duohive-tui/src/input/resume.rs` (`enter`), `crates/duohive-tui/src/render/resume.rs` (title, row, hint)
- Test: `crates/duohive-tui/src/input/resume_tests.rs`, `crates/duohive-tui/src/render/resume_tests.rs`, a unit test beside the picker

**Interfaces:**
- Produces: `ResumePicker::on_new(&self) -> bool` (true when the highlight is on New); `ResumePicker::selected()` returns `None` while on New; `ResumePicker::count_label(&self) -> String` returns `36 sessions` / `1 session` / `0 sessions` (matching sessions only); `ResumePicker::new(...)` opens on New.

- [ ] **Step 1: Write the failing tests.**
  - `picker_opens_on_new_session`: `ResumePicker::new` over 3 sessions → `on_new()` and `selected() == None`.
  - `down_leaves_new_and_up_returns`: `step(true)` → on the first session; `step(false)` → `on_new()`; `step(false)` again stays on New.
  - `typing_moves_off_new_to_first_match`: `type_char('f')` with a match → not on New and `selected()` is that match; with no match → `on_new()`, `count_label() == "0 sessions"`; `clear_search()` → the list is whole again.
  - In `resume_tests.rs`: `enter_on_new_sends_start_agent` (dialog closed, `UiEffect::Send(Command::StartAgent { agent })`), `click_on_new_row_does_what_enter_does`, and `enter_on_a_session_still_resumes` (the 5-minute confirmation and `in use by` cases unchanged).
  - In `render/resume_tests.rs` (insta): the picker at 120×36 with 3 sessions on New, one with the highlight on a session, one with no match (`No sessions match` under New), and one with no sessions (New only); the title and hint copy from Global Constraints.
- [ ] **Step 2: Run** `cargo test -p duohive-tui resume` — Expected: the new tests FAIL (no `on_new`).
- [ ] **Step 3: Implement** the API above in `forms/resume_picker.rs`; the highlight is an `on_new` flag plus the existing cursor, so the confirmation's row index (`confirm`) is unchanged. `input/resume.rs::enter` returns the `StartAgent` send when `on_new()`. `render/resume.rs` draws New pinned above the list, the title and the two hints (`HINT`, `HINT_SEARCHING`), and drops the old `draw_empty` screen (no sessions never reaches the picker, ESR.2). The mouse hit rows include the New row.
- [ ] **Step 4: Run** the same command and `cargo insta review` for the new snapshots only — Expected: PASS; the old resume snapshots change only in the title, the New row and the hint.
- [ ] **Step 5: Commit** `feat: a New session row in the resume picker`.

### Task ESR.2: Answers start or open

**Files:**
- Modify: `crates/duohive-tui/src/model.rs` (a command outbox), `crates/duohive-tui/src/input/resume.rs` (`sessions_listed`, `sessions_failed`), `crates/duohive-tui/src/app.rs` (drain it)
- Test: `crates/duohive-tui/src/input/resume_tests.rs`

**Interfaces:**
- Consumes: `ResumePicker::new` (ESR.1).
- Produces: `UiModel::take_commands(&mut self) -> Vec<Command>` (drains the commands an engine answer queued); a `start_queued: BTreeSet<AgentName>` field on `UiModel`, filled when `StartAgent` is queued and cleared for an agent by its `Event::AgentStatusChanged` and by `command_rejected`; `sessions_listed` with an empty list queues `Command::StartAgent { agent }` and opens nothing; `sessions_failed` also opens the picker with no sessions.

- [ ] **Step 1: Write the failing tests** (apply `Event::SessionsListed` / `Event::SessionsUnreadable` to a model whose agent is `stopped`):
  - `no_sessions_starts_without_a_picker`: `take_commands() == [StartAgent { agent }]`, `dialog` is `None`, the `reading…` note is gone.
  - `sessions_open_the_picker_on_new`: `dialog` is `Dialog::Resume` with `on_new()`, `take_commands()` empty.
  - `unreadable_opens_new_only_with_the_note`: `error_note` is `Couldn't read Claude Code's sessions: <reason>` and the picker has no sessions.
  - `a_second_empty_answer_does_not_start_twice` (Review Focus 1): apply a second empty answer right after the first, with no engine event between → `take_commands()` is empty.
  - `a_refusal_or_status_event_clears_the_queued_start`: after the first answer, `command_rejected(..)` (and separately an `AgentStatusChanged` for the agent) → a later empty answer queues `StartAgent` again.
  - `dropped_answers_start_nothing` (Review Focus 2): with a dialog open, then a menu, then the wizard → no command, no picker; likewise for an agent no longer in the org and one already running.
- [ ] **Step 2: Run** `cargo test -p duohive-tui resume` — Expected: FAIL (no `take_commands`).
- [ ] **Step 3: Implement.** One private guard `fn can_answer(&self, agent) -> bool` (the existing known/dialog/menu/wizard check plus "the agent's state is stopped or errored") shared by both answers, which also refuses an agent in `start_queued`; the outbox is a `Vec<Command>` field on `UiModel`; `app.rs` sends `m.take_commands()` right after `m.apply(event)` with the existing `send` helper.
- [ ] **Step 4: Run** the same command — Expected: PASS.
- [ ] **Step 5: Commit** `feat: an agent with no sessions starts at once; an unreadable store still opens the picker`.

### Task ESR.3: `enter` brings it up; `s` only stops

**Files:**
- Modify: `crates/duohive-tui/src/input.rs` (`start_stop` loses its start branch; `resume` moves out), `crates/duohive-tui/src/input/resume.rs` (`start_or_resume`), `crates/duohive-tui/src/input/panes.rs` (`enter`, `needs_you_action`), `crates/duohive-tui/src/input/agent.rs` (`Action::Enter`)
- Test: `crates/duohive-tui/src/input/tests.rs`, `crates/duohive-tui/src/input/agent_tests.rs`, `crates/duohive-tui/src/input/pane_tests.rs`, `crates/duohive-tui/src/input/resume_tests.rs`

**Interfaces:**
- Consumes: `UiModel::take_commands` and the answer handling (ESR.2).
- Produces: `pub(super) fn start_or_resume(m: &mut UiModel) -> Vec<UiEffect>` in `input/resume.rs`, replacing `input.rs::resume`: a running agent sets the `<agent> is running · stop it first (<key>)` note; Duo (stopped or errored) sends `StartAgent` (ESR-D5); a team or role does nothing; any other agent sets the `reading…` note and sends `ListSessions`. `Action::Resume` and `Action::Enter` (org pane, agent pane Selected mode, Needs you agent row) call it when the agent is stopped or errored.

- [ ] **Step 1: Write the failing tests.**
  - `enter_on_a_stopped_agent_lists_sessions_and_keeps_focus`: org pane; effects `[Send(ListSessions { agent })]`, `focus.pane == Org`, note `reading Claude Code's sessions…`. Same for an errored agent (Review Focus 5), from Needs you, and from the agent pane in Selected mode.
  - `enter_on_a_running_agent_still_types`; `typing_mode_sends_enter_and_s_to_the_agent`.
  - `enter_on_a_stopped_duo_starts_without_listing` and `enter_on_a_running_duo_types` (Review Focus 4).
  - `enter_on_a_team_or_role_folds` (unchanged); `r` equals `enter` on a stopped agent and still says `stop it first (s)` on a running one.
  - `s_on_a_stopped_agent_only_notes`: effects `[]`, note `already stopped · enter start · space give work`; with Give work unbound the note ends at `enter start`; `s_on_an_errored_agent_still_stops` and `s_on_a_running_agent_still_asks`; `s_on_a_team_says_s_stops_an_agent`.
  - `a_refused_listing_shows_its_reason_and_opens_nothing` (Review Focus 3): feed `command_rejected("billing-api is getting a worktree ready")` → the note shows, `take_commands()` empty, no dialog.
- [ ] **Step 2: Run** `cargo test -p duohive-tui` — Expected: the new tests FAIL; existing `s`-starts tests in `input/tests.rs` FAIL and are rewritten in this step to the new behaviour.
- [ ] **Step 3: Implement** the interface above. `panes::enter` returns `Vec<UiEffect>`; the caller in `org_action` keeps its `view_if_finished` branch for typing. `GROUP_START_STOP` becomes `s stops an agent`. Remove the old `resume` and keep its in-flight rule (no lock-out).
- [ ] **Step 4: Run** `cargo test -p duohive-tui` — Expected: PASS.
- [ ] **Step 5: Commit** `feat: enter starts or resumes a stopped agent and s only stops`.

### Task ESR.4: Copy and chrome

**Files:**
- Modify: `crates/duohive-tui/src/render/header.rs` (`AGENT_KEYS_STOPPED`, `agent_keys`, `org_keys`, `org_keys_compact`), `crates/duohive-tui/src/render/agent_pane.rs` (`STOPPED`), `crates/duohive-tui/src/keymap.rs` (label `Stop`), `crates/duohive-tui/src/input/menu.rs` (rows), `crates/duohive-tui/src/render/help.rs` (the `r` row reads `start / resume`)
- Test: `crates/duohive-tui/src/render/pane_tests.rs`, `crates/duohive-tui/src/render/org_pane_tests.rs`, `crates/duohive-tui/src/render/menu_tests.rs`, `crates/duohive-tui/src/input/menu_tests.rs`, `crates/duohive-tui/src/input/keymap_tests.rs`, the insta snapshots

- [ ] **Step 1: Write the failing tests.**
  - Footer: a stopped or errored agent (and a stopped Duo) in Selected mode reads `enter start · z zoom · space give work` with no `r resume`; the org footer shows `enter start` after `↑↓ move` on a stopped or errored agent and still `enter type` on a running one, absent on a team or role, kept whole at 80×24.
  - Pane text `○ stopped · enter to start · space to give work`.
  - Menu: rows in the order Give work, `Start…` (key `enter`), Stop, …; `Start…` is disabled with `stop it first` on a running agent; no `Resume…` row; a stopped Duo's menu has `Start…`.
  - Keys screen and `?` popup: the action reads `Stop`; the conflict note reads `s is already Stop · rebind that first`; the `r` row reads `start / resume`.
- [ ] **Step 2: Run** `cargo test -p duohive-tui` — Expected: FAIL on the copy.
- [ ] **Step 3: Implement** the copy from Global Constraints, in the constants where the old copy lives (no new strings inline).
- [ ] **Step 4: Run** `cargo test -p duohive-tui`, then `cargo insta review` and accept only the footer, pane, menu and help changes — Expected: PASS.
- [ ] **Step 5: Commit** `feat: footer, pane and menu say enter start; the key action is Stop`.

### Task ESR.5: Close out

**Files:**
- Modify: this plan's `State`, `docs/plans/status.md`, `CHANGELOG.md`, `docs/guide.md`

- [ ] **Step 1:** Add an `### Changed` entry under `[Unreleased]` in `CHANGELOG.md`: `enter` on a stopped or errored agent starts a new session or resumes an old one, from a picker whose first row is `＋ New session` (an agent with no sessions starts at once); `s` only stops; `r` is kept as an alias.
- [ ] **Step 2:** In `docs/guide.md`, the `enter` row reads `type into the selected agent; start or resume it when it is stopped` and the `s` · `r` · `z` row reads `s` · `z` with `stop · zoom` (the guide describes the build, so it changes here, not before).
- [ ] **Step 3:** Run `make check` — Expected: exit 0 (retry `cargo deny` once if the advisory-db fetch fails on the network).
- [ ] **Step 4 (author's hand check):** in a real session, with a stopped agent that has history and one that has none, in iTerm2 at 80×24 and 120×36: `enter` on the first opens the picker on New and `enter enter` starts a fresh session; `↓ enter` resumes the latest; `enter` on the second starts at once; `s` on a stopped agent shows the note; `s` on a running one asks first; a stopped Duo starts on `enter`; a click on a stopped agent's row only selects; the right-click menu shows `Start…`.
- [ ] **Step 5:** Set the `State` line to `Built: tasks ESR.1 to ESR.4 on the branch feat/enter-starts-or-resumes, not released` and the `status.md` row the same, keeping the hand check as the open item; check every relative link resolves.
- [ ] **Step 6: Commit** `docs: enter start plan built; changelog`.
