# Resume picker height — Implementation Plan

**State:** Shipped in 0.1.0-alpha.8 (#90) · the hand check (Task 2 step 3) is open

**History:** Plan, 2026-12-04. Approved by the author 2026-12-04 (UI edit approved first): the Start picker stops filling the terminal; `＋ New session` plus 5 sessions at most, New pinned on top, a steady height while searching.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** The Start picker is at most 24 rows tall however big the terminal is, with `＋ New session` always visible above the scrolling sessions.

**Architecture:** One layout change in `crates/duohive-tui/src/render/resume.rs`. Today the New row is entry 0 of a window that fills the screen, so it scrolls away and the box grows with the terminal. The window now covers sessions only, under a pinned New row, and its size comes from one function. Input, hit areas and the engine are untouched.

**Spec (already updated; the plan argues from it):** [UI §4.13](../ux/ui-spec.md#413-resume-an-old-session-v11), the *Height* bullet. The technical design says nothing about the layout, so it is unchanged.

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; conventional commits, no `Co-Authored-By`, no trace of Claude or Anthropic, never push; no `unwrap`/`expect` outside tests; test first; `duohive-tui` only; files under 800 lines. Work on the branch `fix/resume-picker-height`, never on `main`. Values are exact:

- at most 6 entries: `＋ New session` and 5 sessions; each entry is 3 rows and the chrome 4, so the box is at most 24 rows with its border;
- a screen too short for that shows as many as fit (the existing `area.height - 8` over 3 rows), never fewer than New and 1 session;
- the box is `min(5, sessions the CLI has)` session slots tall, whatever the search; a search leaves at least 1 slot for `No sessions match`;
- `↓ more` shows while sessions lie below the window; copy is unchanged.

## Review Focus

- A search that leaves fewer matches than slots, or none: the box keeps its height, blank rows under the matches, `No sessions match` in the first session slot.
- 1 to 5 sessions: the box shrinks to fit, as today, and does not jump when the cursor moves.
- A very short terminal (14 rows): New and 1 session show, and the cursor can still reach every session.
- A click on the pinned New row while the window is scrolled down: it starts a new session (the click keys come from the row's offset from the highlight).

## Tasks

### Task 1: Pinned New row and the 6-entry cap

**Files:**
- Modify: `crates/duohive-tui/src/render/resume.rs` (`draw`, constants)
- Test: `crates/duohive-tui/src/render/resume_tests.rs`; snapshot `resume_capped_160x48`

**Interfaces:**
- Produces: `const MAX_SESSION_SLOTS: usize = 5;` and `fn session_slots(screen_rows: u16, sessions: usize, searching: bool) -> usize` in `resume.rs`: the screen's limit is `(screen_rows - CHROME_ROWS - SCREEN_MARGIN - ENTRY_ROWS) / ENTRY_ROWS` rows of sessions (New takes one entry), at least 1; the result is that limit capped at `MAX_SESSION_SLOTS` and at `sessions`, and at least 1 when `searching`.

- [ ] **Step 1: Write the failing tests** in `resume_tests.rs`, over 30 sessions as in `a_long_list_scrolls_with_more_at_the_foot`, at 160x48. A helper `box_rows(t: &str) -> usize` counts the lines from the one with `┌` to the one with `└`.
  - `a_long_list_is_capped_at_six_entries`: `box_rows == 24`; the text holds `＋ New session`, `Session 00` … `Session 04` and not `Session 05`; it holds `↓ more`.
  - `new_stays_pinned_when_the_window_scrolls`: with `at_new = false` and `cursor = 29`, the text holds `＋ New session` and `Session 29` and `Session 25`, and not `Session 24`; no `↓ more`.
  - `a_search_keeps_the_height`: typing `Session 0` (10 matches), `Session 00` (1 match) and `zzz` (none) each give `box_rows == 24`; for `zzz` the text holds `No sessions match`.
  - `few_sessions_shrink_the_box`: `three_sessions()` give `box_rows == 18`, and the same after one `p.step(true)`.
  - `a_short_screen_still_shows_new_and_one_session`: 80x14 holds `＋ New session` and `Session 00`.
  - `a_click_on_new_works_while_scrolled`: with `cursor = 29`, the keys for a click on the `＋ New session` row (found as in the existing prompt and Colour click tests) move the highlight to New.
  - `snapshots` gains `resume_capped_160x48` over the 30 sessions at the top.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p duohive-tui resume -- --nocapture`
Expected: the cap, pin, search-height and short-screen tests FAIL; `few_sessions_shrink_the_box` passes.

- [ ] **Step 3: Implement `session_slots` and rework `draw`** in `resume.rs`. Draw New at `r.y + 3` always; the sessions window shows `slots` sessions starting at `first = if on_new { 0 } else { (cursor + 1).saturating_sub(slots) }`, at `r.y + 3 + 3 * (1 + k)`; the box is `CHROME_ROWS + ENTRY_ROWS * (1 + slots)` tall; `draw_foot`'s `more` is `first + slots < visible.len()`. `No sessions match` goes in the first session slot when the search keeps nothing. Keep the hit areas with the same `row_keys(delta)` offsets, New's being `-(highlight position)`, where the highlight position is 0 on New and `cursor + 1` on a session.

- [ ] **Step 4: Run the tests and the snapshots**

Run: `cargo test -p duohive-tui resume && cargo insta review`
Expected: PASS; only `resume_capped_160x48` is new, and no existing `resume_*` snapshot changes, except `resume_no_match_80x24` if its height moves (review it: three sessions, so it should not).

- [ ] **Step 5: Commit**

```bash
git add crates/duohive-tui/src/render docs/ux/ui-spec.md docs/plans/picker-height-plan.md
git commit -m "fix: cap the resume picker at six entries with New pinned on top"
```

### Task 2: Tracking and the gate

**Files:**
- Modify: `docs/plans/status.md`, `CHANGELOG.md`, this plan's `State`

- [ ] **Step 1:** add the row to `docs/plans/status.md` under v1.1 (`Built`, open: the hand check below) and a `### Changed` line under `[Unreleased]` in `CHANGELOG.md`: `The Start picker shows at most 6 entries and stays 24 rows tall, with ＋ New session pinned on top, instead of filling the terminal.`
- [ ] **Step 2:** `make check` passes; every relative link in the docs resolves.
- [ ] **Step 3: Hand check (open for the author)**: 63 sessions at 100x30 and 160x48 shows New plus 5, `↓ more`, New staying put while scrolling to the last session; a search for a rare word keeps the height; a click on New while scrolled starts a session.
- [ ] **Step 4: Commit**

```bash
git add docs CHANGELOG.md
git commit -m "docs: track the picker height change"
```
