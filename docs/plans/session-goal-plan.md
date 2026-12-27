# Session goal — Implementation Plan

**State:** Built on the branch `feat/session-goal`, not released · the hand check (SG.10 step 5) is open

**History:** Plan, 2026-12-26. The author chose a checkbox on the agent's own prompt, the CLIs' own `/goal` (approach A), and replacing a working agent's goal at once. The design is in the three living documents; this plan holds tasks, tests and order only.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An agent's own prompt can be its session goal: DuoHive sets it through the CLI's `/goal`, replaces it in the running session on save, and shows the agent as working until it ends.

**Architecture:** `goal` is a flag on the agent; `resolve` then keeps the own prompt out of the instructions and returns it apart. A new engine module, `engine/goal.rs`, owns a saved goal state per agent, types `/goal …` through the existing paste path, and holds "finished" back while a goal is active. Each adapter says how to interrupt its CLI and what its hooks and screen say about the goal.

**Tech stack:** Rust 1.99.0, edition 2024; Ratatui and crossterm (pinned with `=`); rusqlite; serde; the OpenCode plugin in plain JS.

**Specs (the plan argues from these):** [PRD *Session goal (v1.1)*](../product/prd.md#session-goal-v11) · [TD §5.9](../design/technical-design.md#59-session-goal-v11) · [UI/UX spec](../ux/ui-spec.md) §4.4.1 · evidence: [spike G1](spike-report.md#g1-session-goals). A task that contradicts a spec stops and goes to the author.

## Global Constraints

Every task includes these (from [AGENTS.md](../../AGENTS.md) and Phase 0's [Global Constraints](phase-0-plan.md#global-constraints)):

- `make check` passes before every commit. Conventional commits; never a `Co-Authored-By` line; never push.
- No `unwrap`/`expect` outside tests; no `unsafe`.
- `duohive-core` does no I/O and depends on no `duohive-*` crate; the other crates depend only on `duohive-core`; only `duohive` depends on all.
- Never modify the user's global CLI configuration. No `std::env::set_var` in tests; tmux tests use a throwaway socket, never `duohive`.
- Test first. Migrations are append-only: this plan adds migration 12.
- A goal has at most 4,000 characters, for both CLIs. Nothing is ever typed into a `waiting` agent.
- Docs change with the code, in place.

## Review Focus

Failure modes the spec implies, most likely first; each has a test in the owning task.

1. The interrupt of a replacement ends the old turn (OpenCode reports it): no "finished" alert, and no waiting message slips in before the new goal (SG.6, `replacing_a_goal_raises_no_finished_alert_and_delivers_no_message`).
2. The agent opens an approval between the save and the interrupt, or you start typing into it: nothing is typed until you have answered or left (SG.6, `a_goal_waits_for_an_answer`, `a_goal_waits_while_you_type`).
3. A goal text that `/goal` reads as a command (`Clear`, ` stop `): refused with the reason, never sent (SG.2, `a_goal_that_is_a_command_word_is_refused`).
4. Saving another field, or the same text again, on a working agent: its turn is not interrupted (SG.6, `an_unchanged_goal_interrupts_nothing`).
5. DuoHive closes with a goal active and reopens after it was met: the agent is not stuck working, and the goal does not run again (SG.7, `a_goal_met_while_closed_settles_after_restart`).

## Decisions

| # | Decision |
|---|---|
| SG-D1 | **`goal` is on `AgentDef` and `AgentDraft`, not in `Fields`,** so it can't be inherited or set on a team or role. Both default to false when a saved card or file lacks it. |
| SG-D2 | **Claude Code's goal end is read from the screen.** Its verdict comes about 1.5 s after `Stop` and fires no hook (G1), so an agent with an active goal gets settle reads although its hooks are complete. |
| SG-D3 | **A goal paste is not a `Delivery`.** It can go into a working agent, whose state doesn't change when it is taken, so it has its own deadline (`goal_due`) and its own sign (`GoalSignal::Active`). |
| SG-D4 | **Only a save in DuoHive interrupts.** A goal changed by hand in `org.toml` is set at the agent's next rest. |
| SG-D5 | **Clearing never interrupts.** The turn ends by itself, and then the agent is finished. |
| SG-D6 | **Duo's edit replaces an agent's fields as a whole, as today,** so leaving `goal` out turns it off; the card shows `~ session goal: on → off`. |
| SG-D7 | **A choice, not a checkbox** (author, 2026-12-27, after trying the form): `Use as` over the prompt box replaces SG.9's `FieldKind::Check`. With it every form setting picked from a list became one select control, `Colour`, Model and Effort included: `←` `→` change it and `enter` opens its list. |

## File structure

| Crate | New | Modified |
|---|---|---|
| `duohive-core` | `src/goal.rs` (types, text rules, commands); `src/engine/goal.rs` with `goal/tests.rs` | `src/{org,command,inherit,validate,adapter,ports,tool,testkit}.rs`, `src/engine/{mod,signals,timers,lifecycle,inbox,org_edit,assign,reconnect,restore}.rs` |
| `duohive-store` | | `src/{db,org_file,sqlite_store}.rs`, `tests/org_file.rs` |
| `duohive-cli` | fixtures `tests/fixtures/{claude,opencode}/goal/` | `src/{claude,opencode,fake}.rs`, `src/assets/opencode-plugin/index.js` |
| `duohive-tmux` | | `src/runtime.rs` |
| `duohive-mcp` | | `src/tools.rs` |
| `duohive-tui` | `src/forms/goal.rs` (the checkbox, its hint and the save line) | `src/forms/{agent,field,mod}.rs`, `src/render/{form,form_layout,card_fields}.rs`, `src/input.rs` |
| `duohive` | | `src/fake_agent.rs`, `tests/e2e.rs` |

## Tasks

### Task SG.1: Spike G2, the cases G1 left open

**Files:** Modify `docs/plans/spike-report.md` (new section G2). Create the fixtures `crates/duohive-cli/tests/fixtures/claude/goal/{active-working,active-at-rest,met,failed}.txt` and `.../opencode/goal/{active,paused,complete,failed}.json`.

**Produces:** recorded screens (`capture-pane -p`) and `rpc.opencode.goal.changed` payloads that SG.4's tests read, with home paths and session ids replaced.

Run each CLI in a new folder under `/tmp`, on a throwaway tmux socket, with a hook or event recorder, as G1 did. Use a cheap model.

- [ ] **Step 1: Answer these, one row each in G2, for both CLIs**
  1. After stopping mid-goal and resuming (`--resume` / `--session`): is the goal active, paused or gone, and does a turn start by itself?
  2. A goal given up on (`/goal the file /nonexistent/x exists, and never create it`): the screen lines, and OpenCode's `status` value.
  3. OpenCode: `/goal clear` typed while working.
  4. Claude Code under `"editorMode": "vim"`: does `Escape`, then paste, then `Enter` still replace a goal mid-turn?
  5. Claude Code: does the footer show `/goal active` at 80 columns and at 160?
- [ ] **Step 2: Compare with TD §5.9.** Where an answer contradicts it, correct TD §5.9 in this commit. Stop and ask the author if the PRD's behaviour can't be kept.
- [ ] **Step 3: Check and commit.** `make check`; `git commit -m "docs: spike G2, session goal edge cases"`

### Task SG.2: The `goal` flag, the split prompt and the org file

**Files:** Create `crates/duohive-core/src/goal.rs`. Modify `org.rs`, `command.rs`, `inherit.rs`, `validate.rs`, `engine/{org_edit,assign}.rs`, `templates.rs`, `testkit.rs` in the core; `org_file.rs` in the store; the other `AgentDef { … }` literals. Test in each module and in `crates/duohive-store/tests/org_file.rs`.

**Produces:**
```rust
// duohive_core::goal
pub const GOAL_MAX_CHARS: usize = 4000;
pub const CLEAR_COMMAND: &str = "/goal clear";
pub fn set_command(goal: &str) -> String;            // "/goal " + trimmed text
pub fn goal_text_error(goal: &str) -> Option<String>; // UI §4.4.1's two messages
// org.rs, command.rs: AgentDef.goal: bool, AgentDraft.goal: bool   (#[serde(default)])
// inherit.rs: ResolvedAgent.goal: Option<String>
```

- [ ] **Step 1: Write the failing tests**
```rust
// inherit.rs, on billing-api with prompt "  Ship it.  " under Org, Payments and Backend prompts
#[test] fn a_goal_is_left_out_of_the_instructions() {
    // goal: true
    assert_eq!(r.goal.as_deref(), Some("Ship it."));
    assert!(r.prompt.contains("# Role: Backend"));
    assert!(!r.prompt.contains("# Agent: billing-api") && !r.prompt.contains("Ship it."));
}
#[test] fn without_the_flag_or_a_prompt_there_is_no_goal() {
    // goal: false with a prompt: goal None, prompt holds "# Agent: billing-api"
    // goal: true with None, "" or "  \n": goal None, prompt as with no own prompt
}
// goal.rs
#[test] fn a_goal_that_is_a_command_word_is_refused() {
    for w in ["clear", " Stop ", "OFF", "reset", "none", "cancel", "pause", "resume"] {
        assert_eq!(goal_text_error(w), Some(format!("\"{}\" is a /goal command, not a goal", w.trim())));
    }
    assert_eq!(goal_text_error("clear the backlog"), None);
}
#[test] fn a_goal_has_at_most_4000_characters() {
    assert_eq!(goal_text_error(&"é".repeat(4000)), None);
    assert_eq!(goal_text_error(&"é".repeat(4001)).as_deref(), Some("a goal has at most 4000 characters (4001)"));
}
// validate.rs: `a_bad_goal_is_an_error_on_the_agents_prompt`: path
//   team[Payments].role[Backend].agent[billing-api].prompt; a long prompt with goal: false is fine
// assign.rs: `a_clone_takes_no_goal`: the first agent has goal: true and a prompt, so the
//   card's draft has goal: false and prompt: None, and keeps its other fields
// store tests/org_file.rs: `goal_round_trips_on_agents_only`: `goal = true` survives a save and
//   load, false is not written, and `goal = true` under [[team]], [[team.role]] or [[role]] is an
//   error that names its line
```
- [ ] **Step 2: Run them.** `cargo test -p duohive-core -p duohive-store goal` — expected: does not compile (`goal` unknown).
- [ ] **Step 3: Implement.** `AgentFile` gets the key; the other node files must not. The length counts `chars()` of the trimmed text.
- [ ] **Step 4: Run them again**, then `make check`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(core): an agent's prompt can be its session goal`

### Task SG.3: The saved goal state

**Files:** Modify `crates/duohive-core/src/{goal,ports,testkit}.rs`, `crates/duohive-store/src/{db,sqlite_store}.rs`.

**Produces:**
```rust
// duohive_core::goal
pub enum GoalState { Pending, Active, Ended }
pub struct GoalRow { pub agent: AgentName, pub hash: String, pub state: GoalState, pub reason: Option<String> }
// Store, each with a FakeStore implementation
fn load_goals(&mut self) -> Result<Vec<GoalRow>, StoreError>;
fn save_goal(&mut self, row: &GoalRow) -> Result<(), StoreError>;   // insert or replace by agent
fn delete_goal(&mut self, agent: &AgentName) -> Result<(), StoreError>;
```
`hash` is `usage::prompt_hash` of the trimmed goal. Migration 12: `CREATE TABLE goals (agent TEXT PRIMARY KEY, hash TEXT NOT NULL, state TEXT NOT NULL, reason TEXT)`, with `state` one of `pending`, `active`, `ended`.

- [ ] **Step 1: Write the failing tests** in `sqlite_store.rs`: `goals_round_trip_and_replace` (save Pending, then Ended with a reason, for one agent: one row, the second), `deleting_a_goal_leaves_the_others`, `an_unknown_goal_state_is_skipped` (a row with state `x` is not returned, and the rest load); and the migration test the other versions have, from version 11 to 12 with a session row kept.
- [ ] **Step 2: Run them.** `cargo test -p duohive-store goal` — expected: does not compile.
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Commit.** `feat(store): keep each agent's goal state`

### Task SG.4: What each CLI says about a goal

**Files:** Modify `crates/duohive-core/src/{adapter,testkit}.rs`, `crates/duohive-cli/src/{claude,opencode}.rs`, `assets/opencode-plugin/index.js`. Test: `claude.rs`, `opencode_tests.rs`, `opencode_plugin_tests.rs`.

**Consumes:** SG.1's fixtures.

**Produces:**
```rust
// duohive_core::adapter
pub enum GoalSignal { Active, Paused, Met, Ended { reason: String }, Cleared }
pub struct Interrupt { pub key: Key, pub presses: u8, pub gap: Duration }
// CliAdapter, defaults: None, and one Escape
fn goal_signal(&self, event: &str, payload: &serde_json::Value) -> Option<GoalSignal>;
fn interrupt(&self) -> Interrupt;
// ScreenSignal gains `goal: Option<GoalSignal>` (serde default)
```

| | `goal_signal` | `ScreenSignal.goal` |
|---|---|---|
| Claude Code | `busy` whose `prompt` starts with `/goal ` or `Goal set: ` → `Active` (G1 saw both) | only when the state is `AtRest`: footer with `/goal active` → `Active`, with `/goal paused` → `Paused`; else the last `✔ Goal achieved` line → `Met`; else the last `✘ Goal couldn't be achieved` line → `Ended` with the indented text below it; else `None` |
| OpenCode | event `goal` with `status`: `active` → `Active`, `paused` with the reason `Stopped by the user` (or none) → `Paused`, `paused` with another reason → `Ended`, `complete` → `Met`, no goal → `Cleared`, any other → `Ended` with `reason` (or the status when it has none) | `None` |

The plugin sends `goal` with `{status, reason}` on `rpc.opencode.goal.changed`, only when the status changes, `reason` cut as its other texts are, and never for a child session. `parse_hook` ignores the event.

- [ ] **Step 1: Write the failing tests:** one per table cell from the fixtures; `an_old_goal_line_above_a_new_prompt_is_not_met` (an achieved line, then a later prompt and reply: `None`); `interrupt_is_one_escape_for_claude_and_two_300ms_apart_for_opencode`; and in the plugin replay, `goal_changes_are_sent_once_per_status` (active, active with rounds 1, complete: two deliveries, in order with `busy` and `turn-end`) and `a_subagents_goal_is_ignored`.
- [ ] **Step 2: Run them.** `cargo test -p duohive-cli goal` — expected: does not compile.
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Commit.** `feat(cli): read session goals from Claude Code and OpenCode`

### Task SG.5: Interrupt, then paste

**Files:** Modify `crates/duohive-core/src/{ports,testkit}.rs`, `crates/duohive-tmux/src/runtime.rs`. Test: the tmux crate's runtime tests.

**Produces:** `Runtime::interrupt_and_paste(&mut self, agent: &AgentName, interrupt: Interrupt, dialog: Option<DialogCheck>, text: String, submit: Vec<Key>)`, recorded as `RuntimeCall::InterruptPaste(AgentName, Interrupt, String, Vec<Key>)`. One job: the presses with `gap` between them, `INTERRUPT_SETTLE` (500 ms, G1's wait), then `try_paste` with no `before` keys. A failure is `PasteFailed`, as for `paste`.

- [ ] **Step 1: Write the failing tests** on a throwaway socket, against a script that logs each byte it reads with its time: `presses_come_first_then_the_paste_then_enter` (two `ESC`, at least 250 ms apart, before the text, `Enter` last) and `interrupting_a_closed_window_reports_paste_failed`.
- [ ] **Step 2: Run them.** `cargo test -p duohive-tmux interrupt` — expected: does not compile.
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Commit.** `feat(tmux): interrupt a turn before a paste`

### Task SG.6: Setting, replacing and clearing a goal

**Files:** Create `crates/duohive-core/src/engine/goal.rs` and `goal/tests.rs`. Modify `engine/{mod,org_edit,lifecycle,inbox,timers,signals}.rs`.

**Consumes:** SG.2 to SG.5.

**Produces:**
```rust
// AgentRt: goal: Option<GoalRow>, goal_due: Option<Millis>, goal_urgent: bool, goal_note: Option<String>
impl Engine {
    /// Compares each agent's goal with its saved row. `urgent`: a save in DuoHive (SG-D4).
    fn sync_goals(&mut self, urgent: bool, out: &mut Vec<Event>);
    /// Types a pending goal if the agent can take it now; true when one was typed.
    fn deliver_goal(&mut self, agent: &AgentName, out: &mut Vec<Event>) -> bool;
    /// What a hook or a screen said about the goal.
    fn on_goal_signal(&mut self, agent: &AgentName, signal: GoalSignal, out: &mut Vec<Event>);
}
```

- **Callers:** `sync_goals(true)` after `follow_edit` (yours and an approved card's); `sync_goals(false)` after `reload_org` and once start-up is reconnected. `deliver_goal` runs first in `deliver_next`, and after an agent leaves `waiting` for `working`.
- **When:** at rest, `paste` as a task is; in `working`, `interrupt_and_paste` only if `goal_urgent`; never in `starting` or `waiting`, while you type into the agent, while a `delivery` or `goal_due` is pending, or while stopping.
- **While `goal_due` is set,** a turn end changes no state, and `deliver_next` and Give work treat the agent as pending.
- **`Active`** clears `goal_due`, `goal_urgent` and the note, and saves the row `Active`. No sign within `DELIVERY_WAIT`, or `PasteFailed`: the row stays `Pending`, the note is `couldn't set the goal · <reason>` (`no sign it started`), the screen is captured, and nothing is retried until the next save or start.
- **Launch:** `StartAgent` with a `Pending` goal and no resume puts `set_command(goal)` in `LaunchSpec.task`; `rt.last_task` stays `None`. With a task, or a resume, the goal stays pending.
- **Notes** join the version and restore notes in `refresh_notice`: `goal waits for your answer` while an urgent goal is held by `waiting`.
- **Rename and delete** move and delete the row with the session row.

- [ ] **Step 1: Write the failing tests** (each a `Harness` run over `billing-api` with `goal: true`, asserting the exact `RuntimeCall`s):

| Test | Asserts |
|---|---|
| `starting_an_agent_with_a_goal_passes_it_as_the_first_prompt` | the adapter's spec has task `/goal Ship it.`; the agent goes starting → working; the row is `Active` after its `Active` signal |
| `a_task_runs_first_and_the_goal_follows_at_rest` | launch with the task alone; after its turn end, one `Paste` of `/goal Ship it.` |
| `saving_a_goal_on_an_idle_agent_types_it_at_once` | one `Paste`, no interrupt |
| `saving_a_new_goal_on_a_working_agent_interrupts_and_replaces` | one `InterruptPaste` with the adapter's `Interrupt` and the new text |
| `an_unchanged_goal_interrupts_nothing` | saving a new effort, or the same prompt with trailing spaces: no runtime call |
| `replacing_a_goal_raises_no_finished_alert_and_delivers_no_message` | with a queued message, `turn-end` between the interrupt and `Active`: no state change, no alert, no message paste |
| `a_goal_waits_for_an_answer` | saved while waiting: no runtime call and the note; after the answer, one `InterruptPaste` and no note |
| `a_goal_waits_while_you_type` | nothing until `Typing(None)`, then it is typed |
| `a_goal_goes_before_queued_messages` | at rest with both: the goal's `Paste` only |
| `turning_the_goal_off_clears_it_without_an_interrupt` | working and `Active`: one `Paste` of `/goal clear`, row deleted; the same for an emptied prompt; a `Pending` goal: row deleted, no paste |
| `a_goal_with_no_sign_is_noted_and_not_retried` | after 5 s the note and one `Capture`; 60 s of ticks: no other paste; the next save with a new text tries again |
| `a_hand_edited_goal_waits_for_rest` | `ReloadOrg` while working: nothing until the turn ends |
| `renaming_moves_and_deleting_drops_the_goal_row` | the store's rows |

- [ ] **Step 2: Run them.** `cargo test -p duohive-core engine::goal` — expected: does not compile.
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Commit.** `feat(core): set, replace and clear a session goal`

### Task SG.7: Following a goal to its end

**Files:** Modify `crates/duohive-core/src/engine/{goal,signals,timers,reconnect,restore,mod}.rs`. Test: `engine/goal/tests.rs`.

**Consumes:** `on_goal_signal`, `AgentRt.goal` from SG.6.

**Produces:** `AgentRt.goal_turn_over: Option<Millis>`: the time of a turn end held back by an active goal. `GOAL_HOLD: Duration = 30 s`, counted in `next_deadline`.

- **Turn end with the goal `Active`:** the reply is kept, the state stays `working`, `goal_turn_over` is set. A `busy` or `needs-input` hook clears it.
- **Settle reads** also run while `goal_turn_over` is set, whatever the hook coverage (SG-D2).
- **`Met`, `Ended`, `Cleared` or `Paused`:** with `goal_turn_over` set, the agent moves by `Trigger::TurnEnded` at once; otherwise at its turn end. `Met` and `Ended` save the row `Ended`; `Ended` also sets the note `goal ended · <reason>`; `Paused` leaves it `Active`; `Cleared` (you typed `/goal clear` yourself) saves `Ended`.
- **`GOAL_HOLD` past `goal_turn_over`:** one capture; at rest, the agent moves by `TurnEnded` and the row stays `Active`.
- **Stop, error or exit:** an `Active` row goes back to `Pending`, unless the agent is kept for a restart (`interrupted_from`).
- **After a restart of DuoHive** with the window still up, a working agent whose row is `Active` gets `goal_turn_over = now`, so a goal that ended meanwhile is found by a read.

- [ ] **Step 1: Write the failing tests:**

| Test | Asserts |
|---|---|
| `an_agent_stays_working_between_goal_turns` | turn end, 3 s, busy: only `working`, no alert, one open task row, the last reply updated |
| `a_met_goal_on_the_screen_finishes_the_agent` | turn end, settle read with `Met`: finished, one finished alert, row `Ended`, no note |
| `opencode_reports_met_before_its_turn_end` | `Met`, then the turn end: finished once |
| `a_goal_given_up_on_leaves_a_note` | `goal ended · <reason>`, row `Ended`; the next start passes no goal |
| `a_silent_goal_is_released_after_30_seconds` | no signal: finished at 30 s with a read at rest; still working when the read is busy; row `Active` |
| `messages_wait_until_the_goal_ends` | a queued message is pasted only after `Met` |
| `stopping_mid_goal_sets_it_again_at_the_next_start` | row `Pending`; the next launch passes the goal |
| `a_met_goal_is_not_set_again_until_it_changes` | restart: no goal in the launch; a new text: passed |
| `a_goal_met_while_closed_settles_after_restart` | a harness on the same store: one capture, finished, row `Ended` |
| `a_restored_agent_keeps_its_active_goal` | resumed with `interrupted_from`: no goal paste, row `Active` |

- [ ] **Step 2: Run them.** `cargo test -p duohive-core engine::goal` — expected: FAIL (the agent finishes at the first turn end).
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Commit.** `feat(core): an agent works until its goal ends`

### Task SG.8: Duo's proposals and the cards

**Files:** Modify `crates/duohive-core/src/tool.rs` and `tool/tests.rs`, `crates/duohive-core/src/engine/goal/tests.rs`, `crates/duohive-mcp/src/tools.rs` and `tests.rs`, `crates/duohive-tui/src/render/{card_fields,card_tests}.rs`.

**Produces:** `fields.goal` (boolean) of `propose_org_change`, read into `AgentDraft.goal`; the schema text is `Agents only: use prompt as the session goal.`

- [ ] **Step 1: Write the failing tests:** `goal_is_read_for_agents` (true, false, and left out, which is false); `goal_on_a_team_or_role_is_invalid` (`fields.goal: only an agent has a goal`); `goal_must_be_a_boolean` (`fields.goal: must be true or false`); card rows `+ session goal: on` on an add, `~ session goal: off → on` and `on → off` on an edit, and no row when it doesn't change or an add leaves it off; and in the engine, `approving_a_goal_edit_interrupts_as_a_save_does`.
- [ ] **Step 2: Run them.** `cargo test -p duohive-core -p duohive-mcp -p duohive-tui goal` — expected: FAIL.
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Commit.** `feat(mcp): Duo can propose a session goal`

### Task SG.9: The checkbox

**Files:** Create `crates/duohive-tui/src/forms/goal.rs`. Modify `forms/{agent,field,mod}.rs`, `render/{form,form_layout}.rs`, `input.rs`. Test: `forms/tests/agent.rs`, `forms/tests/keys.rs`, form snapshots.

**Consumes:** `goal_text_error` (SG.2).

**Produces:**
```rust
FieldId::Goal; FieldKind::Check(bool)
/// UI §4.4.1's table: what saving does, or None when the goal doesn't change.
pub(super) fn save_line(agent: &AgentName, state: AgentState, was: Option<&str>, now: Option<&str>) -> Option<String>;
```
`was` and `now` are the trimmed goals (`None` when off or empty). `Form` keeps the agent's state to recompute the line on every change.

- [ ] **Step 1: Write the failing tests:** `space_and_a_click_toggle_the_goal`, and the box's title follows (`Own prompt` ↔ `Session goal`) with the text kept; `the_hint_shows_only_while_checked`; `save_line_covers_every_state` (all seven states, and cleared, with the exact copy of UI §4.4.1); `other_changes_are_said_on_their_own_line` (`other changes apply on next start`); `a_bad_goal_disables_save` (4,001 characters, and `clear`); `toggling_alone_asks_before_discarding`; `only_the_agent_form_has_the_checkbox`; `space_in_the_prompt_types_a_space`. Snapshots at 80×24 and 100×30, checked and unchecked: the checkbox and the buttons show while the cursor is in the prompt.
- [ ] **Step 2: Run them.** `cargo test -p duohive-tui goal` — expected: does not compile.
- [ ] **Step 3: Implement, run again**, then `make check`. Expected: PASS.
- [ ] **Step 4: Compare the snapshots with UI §4.4.1's mock-up.** Fix the code, or correct the mock-up if the layout can't hold it.
- [ ] **Step 5: Commit.** `feat(tui): use an agent's prompt as its session goal`

### Task SG.10: End to end, docs and acceptance

**Files:** Modify `crates/duohive/src/fake_agent.rs`, `crates/duohive-cli/src/fake.rs`, `crates/duohive/tests/e2e.rs`, `docs/guide.md`, `CHANGELOG.md`, [status.md](status.md), [v1.1-roadmap.md](v1.1-roadmap.md), [v1-traceability.md](v1-traceability.md), this plan.

**Produces:** the fake agent plays goals: `/goal <text>` runs one-second turns, each with its hooks, until it has run three or gets `/goal clear`; `Escape` ends a turn; it sends the `goal` event with the status, which `FakeCliAdapter::goal_signal` reads as OpenCode's adapter does.

- [ ] **Step 1: Write the failing test** `e2e_goal_is_set_replaced_and_met`: start an agent with a goal, wait for `working`, save a new goal through `EditOrg`, and see the new text in its pane, exactly one `finished`, and the row `ended` in the store.
- [ ] **Step 2: Run it.** `cargo test -p duohive --test e2e e2e_goal` — expected: FAIL. Extend the fake agent, run again: PASS.
- [ ] **Step 3: Docs.** Drop `, not released yet` from the guide's heading; add an *Unreleased* entry to `CHANGELOG.md`; set this plan's `State` to Built, and update the status table, the roadmap row and the traceability table.
- [ ] **Step 4: Run** `make check` and `scripts/check-docs.sh`, then commit: `feat: session goals end to end`
- [ ] **Step 5: Hand check (author)**, with one real Claude Code agent and one OpenCode agent on a test repository:
  - [ ] Start each on a goal; it goes on over several turns and shows `✓` only at the end.
  - [ ] Change the goal mid-turn; the new one takes over.
  - [ ] Change it while an approval is open; nothing is typed until you answer.
  - [ ] Set `Use as` back to `prompt`; the CLI shows no goal.
  - [ ] Stop mid-goal, then start: the goal is set again. After it is met, starting again sets none.
