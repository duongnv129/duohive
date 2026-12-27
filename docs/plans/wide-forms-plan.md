# Forms as wide as the window allows — Implementation Plan

**State:** Built · the hand check (Task 3 step 3) is open

**History:** Plan, 2026-12-27.
The author chose a wider form over a two-column form on wide screens, and approved the UI and TD edits first.
It replaces the 80-column limit of the [prompt editor plan](prompt-editor-plan.md).

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A long prompt wraps less on a large monitor, so its form is shorter.

**Architecture:** One function of the screen gives every form's width, and the layout functions that drawing, keys and the mouse already share call it.
The fields keep their 80-column layout; `Directory` and `Flags` take the cells beyond it.

**Tech Stack:** Rust 1.99.0, Ratatui, `insta`.

**Spec (already updated; the plan argues from it):** [UI §4.4.1 *Width*, §4.3, §4.4.3, §4.6](../ux/ui-spec.md) · [TD, *Text editor*](../design/technical-design.md)

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; test first; no `unwrap`/`expect` outside tests; conventional commits; never push.

- form width = `min(columns - 4, 120)`: 76 at 80 columns, 96 at 100, 120 from 124 up;
- it applies to the org, team, role and agent forms, Give work, and the Agent Squad step of first-run setup;
- it never depends on the text;
- `Directory` and `Flags` grow; every other field keeps its size and place;
- the `New` list, confirmations, cards (66), Settings and the other setup steps keep their widths.

## Review Focus

Each has a test in the task named.

- A resize while writing a prompt: the cursor stays at the same place in the text (Task 1).
- A click in the prompt's box beyond column 80: it lands on the character under the pointer (Task 1).
- A long path in `Directory`: it shows in full, and its `✓ git repo` note stays inside the border (Task 1).
- 80×24: every form still shows its fields, buttons and hint (the existing 80×24 snapshots, Task 1).
- The folder popup in the wide setup step: still under its field and inside the screen (Task 2).

## Decisions

- **WF-D1:** the limit is 120 columns, so prompt lines stay readable on a very wide screen.
- **WF-D2:** the team and role forms lose their own 72-column layout and use the 80-column one, so `Form::width` goes away.
  Their drawings in UI §4.4.1 are redrawn 80 wide.

## Tasks

### Task 1: The forms and Give work

**Files:**
- Modify: `crates/duohive-tui/src/render/{form,form_layout,give_work}.rs`, `crates/duohive-tui/src/forms/{mod,agent,org,role}.rs`
- Modify: `docs/ux/ui-spec.md` (team and role drawings), `docs/guide.md`, `CHANGELOG.md`
- Test: `crates/duohive-tui/src/forms/tests/width.rs` (new), `forms/tests/mod.rs`, snapshots

**Interfaces:**
- Produces, in `render/form.rs`: `const FORM_BASE: u16 = 80`, `const FORM_MAX: u16 = 120`, and `pub(super) fn form_width(screen: Rect) -> u16`.
- Removes `Form::width`, the `width` argument of `Form::build`, and the `WIDTH` constants of `agent.rs`, `org.rs`, `role.rs` and `render/give_work.rs`.

- [x] **Step 1: Write the failing tests** in `forms/tests/width.rs`:
  - `forms_follow_the_window`: for each of the org, team, role and agent forms and Give work, the frame is 76, 96, 120 and 120 cells wide at 80×24, 100×30, 124×40 and 265×51, and centred.
  - `typing_never_changes_the_width`: at 265×51 the frame's `x` and `width` are the same before and after pasting 2,000 characters.
  - `a_long_prompt_makes_a_shorter_form`: a 900-character prompt needs fewer rows at 124×51 than at 84×51.
  - `directory_and_flags_take_the_extra_width`: at 124×40 the agent form's Directory holds 28 + 40 cells and Flags 30 + 40; Name holds 20, and Effort's label starts at the same column as at 84×40.
  - `a_long_directory_keeps_its_note_inside`: a 60-character path at 124×40 shows in full, followed by `✓ git repo`, before the border.
  - `a_resize_keeps_the_cursor_in_the_text`: with the cursor mid-prompt, going from 265×51 to 100×30 and typing `X` inserts it at that place.
  - `a_click_past_column_80_lands_on_its_character`: at 265×51, a click on the prompt's 90th text cell puts the cursor at 90.
- [x] **Step 2: Run them.** `cargo test -p duohive-tui --lib forms::tests::width` · Expected: FAIL; the frames are 80 and 72 wide.
- [x] **Step 3: Implement `form_width`**, and call it from `form_layout::layout` and `give_work::layout` in place of `f.width` and `WIDTH`.
  In `form.rs`, a Directory or Flags control is `look.inner + (frame width - FORM_BASE)` cells, never less than `look.inner`.
  The button margin is 8 for every form.
- [x] **Step 4: Redraw the specs' team and role drawings** 80 wide, and draw the drawing tests at 84 columns, where a form is exactly 80.
- [x] **Step 5: Run them again**, then `cargo test -p duohive-tui`.
  Expected: PASS once each changed snapshot has been read and accepted: only widths, wrapping and centring may differ.
  A card's snapshot must not change.
- [x] **Step 6: Guide and changelog.** In the guide's *Change the org*, under *In a form*: "A form widens with your window, up to 120 columns, so long prompts and paths are easier to read." In `CHANGELOG.md` under *Unreleased*, *Changed*: the same, naming Give work.
- [x] **Step 7: `make check`, then commit:** `feat(tui): widen forms with the window`.
  It includes the UI, TD and plan edits.

### Task 2: The Agent Squad step

**Files:** `crates/duohive-tui/src/render/{first_run,role_prompt}.rs` · Test: `crates/duohive-tui/src/first_run/prompt_tests.rs`, snapshots

**Interfaces:** Consumes `form_width(screen)`.
`place` takes the wizard, `place(area, w: &FirstRun, rows)`, and picks `form_width` on the Agent Squad form step, else 72; `frame` takes the width, so the "needs an agent CLI" box stays 72.

- [x] **Step 1: Write the failing tests:**
  - `the_squad_step_follows_the_window`: 76, 96 and 120 wide at 80×24, 100×30 and 265×51; the You, Template, Product Team and Engineering Org steps are 72 at 265×51.
  - `the_squad_directory_grows`: at 124×40 its box is 48 cells wider than in a 72-wide step; Agents is unchanged.
  - `the_folder_popup_stays_under_its_field`: at 265×51 the popup's left edge is the Directory box's, and it ends inside the screen.
  - `a_click_in_the_wide_role_prompt_lands`: at 265×51 a click on the text's 90th cell puts the cursor at 90.
- [x] **Step 2: Run them.** `cargo test -p duohive-tui --lib first_run` · Expected: FAIL; the step is 72 wide.
- [x] **Step 3: Implement** as in Interfaces.
- [x] **Step 4: Run them again.** Expected: PASS; only the Agent Squad step's snapshots change.
- [x] **Step 5: Changelog and commit.** Add the setup step to Task 1's entry; `make check`; `feat(tui): widen the Agent Squad setup step with the window`.

### Task 3: Acceptance

- [x] **Step 1:** Run the built app on a throwaway tmux socket and data directory at 265×51 and at 80×24: open each form with a 900-character prompt, and compare with UI §4.4.1.
- [x] **Step 2:** Set `State` here and on the [status board](status.md) to `Built`; commit `docs: wide forms are built`.
- [ ] **Step 3 (author, hand check):** in your own terminal, edit a team with a long prompt and resize the window while the form is open.

### Task 4: The word count

Asked for by the author on 2026-12-27, for the same text box (UI §4.4.3 *Counter*).

**Files:** `crates/duohive-tui/src/text_editor.rs` (`TextEditor::words(&self) -> usize`), `crates/duohive-tui/src/render/text_box.rs` · Test: `forms/tests/prompt.rs`

- [x] **Step 1:** Failing tests: `the_counter_says_how_many_words`, `the_words_follow_typing`.
- [x] **Step 2:** Implement; redraw the UI drawings; guide and changelog in the same commit.

### Task 5: Clicks for the agent

Asked for by the author on 2026-12-27: Claude Code's "Jump to bottom (click)" did nothing, because only the wheel was passed on (UI §4.1.2 *Clicks*).

**Files:** `crates/duohive-core/src/view.rs` (`PaneInput::Click`), `crates/duohive-tmux/src/view/commands.rs`, `crates/duohive-tui/src/{model,live,app,input}.rs`, `crates/duohive-tui/src/input/mouse.rs` · Test: `input/mouse_tests.rs`, `app/mouse_tests.rs`, `view/commands.rs`

- [x] **Step 1:** Failing tests: a click goes to the CLI on release, zoomed too; a drag, a border click, a resized terminal, a scrolled-back pane or a CLI without mouse reporting sends nothing; the bytes are right in SGR and X10.
- [x] **Step 2:** Implement; UI, TD, guide and changelog in the same commit.
- [x] **Step 3 (review):** a click is dropped if its press came before the terminal showed, if the terminal reconnected before the release, or if X10 bytes can't name its cell.
