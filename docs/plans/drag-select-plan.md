# Select text past the edge of the agent pane — Implementation Plan

**State:** Planned

**History:** Plan, 2027-01-01.
The author reported that text taller than the agent pane cannot be selected and copied.
They chose to let the agent's own app select (approach A below).

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A drag in the agent pane scrolls at the edge and copies the whole passage, however long.

**Architecture:** DuoHive passes the drag to an agent's CLI that takes drags, as it already passes the wheel and clicks; the CLI highlights, scrolls and copies.
For a CLI that does not take the mouse, DuoHive selects in the scrollback snapshot it already has.

**Tech Stack:** Rust 1.99.0, Ratatui, crossterm, tmux control mode, `vt100`.

**Spec (already updated; the plan argues from it):** [UI §4.1.2 *Selecting text*, §5](../ux/ui-spec.md) · [TD §3.1, §4.3](../design/technical-design.md)

## Why it fails today

- `input/select.rs` keeps a selection as screen cells, holds it inside the pane, and copies from the drawn frame. Text that is not on screen cannot be in it.
- A wheel tick during a drag scrolls the agent but not the selection.
- Claude Code and OpenCode run full screen, so neither tmux nor DuoHive has their history.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Pass the drag to the CLI | Only the CLI has the whole text. The highlight and the copy are the CLI's |
| B | DuoHive scrolls the CLI and joins the screens | The same for every CLI, but loses or repeats lines while the agent writes |
| C | A key that copies the last reply | Reliable, but cannot copy a part |

## Evidence

Measured 2027-01-01 on macOS with tmux 3.8, in 100×30 windows on a throwaway socket, with SGR mouse bytes sent by `send-keys -H`.

| Check | Claude Code 2.1.358 (full screen) | OpenCode 2.2.5 |
|---|---|---|
| Drag inside the screen | Copied | Copied |
| Drag to the top edge, hold 3 s | Scrolled; 86 line breaks copied | Scrolled; 32 lines copied |
| Drag to the bottom, hold | Scrolled; 53 line breaks copied (last row, 3 s) | Scrolled; 85 lines copied (last row of the conversation, 2 s) |
| How it copies | `pbcopy` and a tmux buffer | The macOS clipboard directly, and OSC 52 inside tmux's passthrough |

Two limits seen in OpenCode: holding over its input box, below the conversation, did not keep scrolling, and one drag that started near the top copied nothing.
Not measured: Linux, SSH, Claude Code's classic renderer, and a drag over a permission prompt.

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; test first; no `unwrap`/`expect` outside tests; conventional commits; never push.

- A plain click behaves exactly as today: sent once, on release, and it starts Typing.
- A drag never starts Typing.
- Every press sent to a CLI is followed by exactly one release.
- The chat and Needs you keep DuoHive's own selection.
- Real-CLI checks use a throwaway tmux socket and data directory, never `duohive`. OpenCode writes to the real clipboard, so save it first and put it back.

## Review Focus

Each has a test or a check in the task named.

- A drag that starts on a permission prompt's option: it must not answer the prompt (Task 1, step 8).
- A key or a dialog while the button is held: the CLI still gets its release (Task 1).
- The stream closed or replaced while the button is held: the CLI still gets its release (Task 1, DRS-D5).
- The release outside the pane or outside the window: the cell is clamped to the terminal (Task 1).
- An agent opened after its CLI turned on the mouse: drags still go to it (Task 1, `first_frame`).
- DuoHive running over SSH: copying still reaches the user's own computer (Task 1, DRS-D4).

## Decisions

- **DRS-D1:** a drag on the live terminal goes to a CLI that takes drags. This replaces "a drag sends nothing" in [wide-forms](wide-forms-plan.md) Task 5.
- **DRS-D2:** the press is sent with the first movement to another cell, not when the button goes down. A click stays one command, and DuoHive never has to take a press back.
- **DRS-D3:** "takes drags" means mouse mode 1002 or 1003. With only mode 1000 a CLI never hears the movement, so DuoHive's own selection stays.
- **DRS-D4:** over SSH (`SSH_CONNECTION` is set) drags stay with DuoHive. The CLI would copy on the remote machine, and its OSC 52 does not pass through DuoHive, while DuoHive's own copy does reach the user's terminal.
- **DRS-D5:** the tmux view's worker guarantees the release, not the TUI.
  The worker chooses between queued input and a dropped stream in no fixed order, so a release queued just before the drop can be discarded.
  Remembering the held cell in the worker covers every way a stream closes, and needs no acknowledgement.
- **DRS-D6:** a drag whose press X10 can't name (past column or row 223, without SGR) is DuoHive's own selection from start to end.

**Open question, with its default:**

- **DRS-Q1:** should DuoHive pass on a CLI's OSC 52 copy, so that long selections work over SSH too? Default: no. Any program in a pane could then write to the clipboard, so it needs its own decision.

## Security and business risk

- **A drag could press a button in the CLI.** Clicks already can; step 8 checks that a drag over a permission prompt does not answer it, and stops the work if it does.
- **Clipboard:** the CLI writes to it, as it does in any terminal. DuoHive gains no new access, and logs no selected text.
- No new dependency, permission, stored data or cost.

## Order

Task 2 builds on Task 1 and edits the same files, so they run one after the other, each on its own branch.
Task 1 alone fixes the reported problem.

## Tasks

### Task 1: Pass the drag to the agent's CLI

Branch `feat/drag-to-agent`.

**Files:**
- Modify: `crates/duohive-core/src/view.rs`
- Modify: `crates/duohive-tmux/src/view.rs`, `crates/duohive-tmux/src/view/commands.rs`
- Modify: `crates/duohive-tui/src/{term_view,model,live,input,app}.rs`, `crates/duohive-tui/src/input/mouse.rs`
- Modify: `crates/duohive/src/{startup,bench/mod}.rs` (the new `AppConfig` field)
- Modify: `docs/guide.md`, `CHANGELOG.md`
- Test: `view/commands.rs`, the tmux view's integration tests, `term_view.rs`, `input/mouse_tests.rs`, `input/select_tests.rs`, `app/mouse_tests.rs`

**Interfaces (produces):**
- Core: `enum DragStep { Press, Move, Release }` and `PaneInput::Drag { step: DragStep, col: u16, row: u16, sgr: bool }`, cells from 1. `X10_MAX` (223) moves from `view/commands.rs` to `view.rs` here, so the TUI can use it.
- `MouseMode::On { sgr: bool, drag: bool }`; `drag` is true for `ButtonMotion` and `AnyMotion`.
- `UiEffect::Drag { agent: AgentName, step: DragStep, col: u16, row: u16 }`.
- `UiModel::drag_reach: Option<u16>`, set by `Live::publish_live_agent`: the last column and row a drag for the CLI can start on, `u16::MAX` with SGR and `X10_MAX` without. `None` unless an agent is shown live, with no snapshot, its mode has `drag`, and not over SSH.
- `UiModel::agent_drag: Option<AgentDrag>` with `AgentDrag { agent: AgentName, last: Position }`, `last` in screen cells; cleared, as the click is, when the stream goes away.
- `Live::drag(&mut self, agent: &AgentName, step: DragStep, col: u16, row: u16)`.
- In the tmux worker's `Live`: `held: Option<(u16, u16, bool)>`, the last cell sent and its `sgr`; set by `Press` and `Move`, cleared by `Release`.
- `AppConfig::over_ssh: bool`, read once by `startup.rs`.

- [ ] **Step 1: Failing tests for the bytes and the mode.**
  - `drag_steps_are_encoded`: at cell 5,7 SGR gives `\x1b[<0;5;7M`, `\x1b[<32;5;7M`, `\x1b[<0;5;7m`; X10 gives `\x1b[M %'`, `\x1b[M@%'`, `\x1b[M#%'`.
  - `an_x10_drag_is_clamped_after_its_press`: after a press inside 223, a move and a release past it are clamped.
  - `the_first_frame_replays_the_drag_mode`: `mouse_button_flag` gives `?1002h`, `mouse_all_flag` gives `?1003h`, neither gives `?1000h`.
  - `closing_a_stream_mid_drag_releases` (integration, throwaway socket): a pane that records its input gets press, move and exactly one release when the stream is dropped, when another agent is opened, and when `Release` was queued just before the drop (repeat this one 50 times, since the order varies).
  - `mouse_mode_knows_drags`: false after `?1000h`, true after `?1002h` and `?1003h`, and the same after a resize.
- [ ] **Step 2: Run them.** `cargo test -p duohive-tmux -p duohive-tui --lib` · Expected: FAIL to compile, `DragStep` is missing.
- [ ] **Step 3: Implement** the core type, the encoding, and `#{mouse_button_flag} #{mouse_all_flag}` at the end of `CURSOR_FORMAT`.
  `close_live` sends the release for `held` to the pane, as `Pending::Ignore`, before it lets the stream go. Run step 2 again · Expected: PASS.
- [ ] **Step 4: Failing tests for the routing.**
  - `a_drag_goes_to_an_agent_that_takes_it`: press, two moves, release give `Press` at the first cell, `Move`, `Move`, `Release`; no `CopySelection`, no reversed cells, and Typing does not start. The same when zoomed, and while Typing.
  - `moves_within_a_cell_are_sent_once`.
  - `a_drag_outside_the_terminal_is_clamped`: a move and a release above, below and beside the terminal give its edge cells.
  - `a_release_is_sent_after_a_key_or_a_dialog`: press a key, then open a dialog, mid-drag; the button's release still gives `Release`.
  - `leaving_the_agent_mid_drag_ends_it`: another agent is selected; later moves and the release are sent to neither agent.
  - `a_new_press_ends_a_drag_whose_release_was_lost`: `Release`, then the new press acts as usual.
  - `a_press_x10_cannot_name_stays_local`: without SGR, a drag that starts at column 224 gives `CopySelection` and sends no `Drag`; one that starts at 223 goes to the CLI.
  - `the_wheel_mid_drag_goes_to_the_agent`, and the drag goes on.
  - `duohive_still_selects`: with mode 1000 only, with no mouse reporting, while scrolled back, over SSH, and in the chat and Needs you, a drag gives `CopySelection` and sends no `Drag`.
  - `a_click_is_unchanged`: the existing click tests pass untouched.
- [ ] **Step 5: Run them.** `cargo test -p duohive-tui --lib mouse_tests` · Expected: FAIL, no `Drag` is sent.
- [ ] **Step 6: Implement.**
  In `on_mouse`, handle `agent_drag` before the screen, menu and dialog checks, so its release is never lost.
  On the first move to another cell, when the press was on the live terminal (`ClickIntent::on_terminal`) and its cell is within `drag_reach`, clear `selection`, set `agent_drag`, and send `Press` at the pressed cell and `Move` at the current one, both clamped to `areas.live`.
  `update` leaves `agent_drag` alone.
- [ ] **Step 7: Run step 5 again, then `cargo test -p duohive-tui -p duohive-tmux`.** Expected: PASS.
- [ ] **Step 8: Check with the real CLIs,** in the built app on a throwaway socket and data directory. Write the results under *Evidence*.
  - In each CLI, drag up and down over 200 numbered lines and hold at the conversation's first and last row. Expected: every line from start to end is copied once, in order.
  - In each CLI, ask for a command that needs approval, press on an option, drag away and release. Expected: the prompt is still open and nothing ran. **If it is answered, stop and take it to the author.**
- [ ] **Step 9: Guide and changelog.**
  In the guide replace "Drag over text in the agent pane, the chat or Needs you to copy it." with what a drag does now: hold at the top or bottom edge of the conversation to keep scrolling; the agent's own app shows what it copied; over SSH only the visible text is copied.
  In `CHANGELOG.md` under *Unreleased*, *Fixed*: long text can be selected and copied. Correct the *Clicks reach the agent* entry, which says a drag still selects in DuoHive.
  The README's "Drag to select and copy text" stays true.
- [ ] **Step 10:** Set `State` here and on the [status board](status.md) to `In progress`. Run `make check` · Expected: PASS. Commit `fix(tui): select and copy text past the edge of the agent pane`.

**Done when (QA):**
1. In Claude Code and in OpenCode, a reply three screens long can be copied whole with one drag, upwards and downwards.
2. A click, the wheel, and dragging an org row or the chat's edge work as before.
3. A drag never answers a permission prompt, never starts Typing, and never leaves the CLI selecting after the button is up.

### Task 2: Select past the edge in DuoHive's own snapshot

For CLIs without mouse reporting, such as Claude Code's classic renderer.
Branch `feat/drag-in-snapshot`, after Task 1 is merged.
An outline: write its steps in full once Task 1's code exists.

**Files:** `crates/duohive-tui/src/{live,term_view,model,app}.rs`, `crates/duohive-tui/src/input/select.rs`, and their tests.

- The first movement of a drag on a live terminal freezes the snapshot, so new output cannot move the text being selected.
- The selection is kept in snapshot lines, not screen cells, and its text is read from the snapshot, not the frame.
- Holding the pointer on the first or last row scrolls one line every 50 ms; a wheel tick scrolls 3; both extend the selection.
- The release copies with the `copied N characters` note. A pane at the bottom of its snapshot returns to live; otherwise it stays scrolled.
- Limit: the 2 000 lines of the snapshot.

**Done when (QA):** in Claude Code after `/tui default`, a passage three screens long can be copied whole while the agent keeps writing, with no line lost or repeated.

### Task 3: Acceptance

- [ ] **Step 1:** Set `State` here and on the status board to `Built`, and add the hand check below to the board.
- [ ] **Step 2 (author, hand check):** in iTerm2, copy a long reply from Claude Code and one from OpenCode, and paste each into an editor.
- [ ] **Step 3 (agent):** repeat Task 1 step 8 on Linux with `wl-copy` or `xclip`, or record here that it was not done.
