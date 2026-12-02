# The org pane as one inline tree — Implementation Plan

**State:** Shipped in 0.1.0-alpha.6 (#81) · the 100-agent benchmark gate and the hand check are not recorded as done

**History:** Plan, 2026-11-29. The design was approved by the author on 2026-11-29 and is written into the three living documents on `docs/org-inline-tree`. Built on `feat/org-tree` (2026-11-29), not merged. It supersedes [org-boxes-plan](org-boxes-plan.md): the boxes, the Manager card, the wordmark, the classic connector tree and the Org layout setting are removed; the team colour (OB.1 to OB.3a, OB.8) stays.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox syntax. The specs land first: the author merges `docs/org-inline-tree`. Then work on a branch `feat/org-tree` from `main`, one commit per task.

**Goal:** The org pane is one inline tree at every size: a line per team, role and agent, folded with `▾` `▸`, a rule in the team's colour after each team's name, and each agent's glyph, name, time and last reply on one line. Selecting a row never changes any row's height.

**Architecture:** The existing row builder `tree_rows` (`tree.rs`) and painter (`render/org_pane.rs`) are kept and reshaped; the boxes code and the layout setting are deleted first (OIT.0 to OIT.2), so every commit is green and the pane is the old tree until OIT.3 changes its look. Hit-testing, scrolling and the wheel keep reading the one row list. `TeamColour` and the palette tokens stay.

**Tech Stack:** Rust 1.99.0 (edition 2024), ratatui and crossterm (pinned with `=`), serde and toml, insta snapshots (existing).

**Specs (the plan argues from these; they hold every rule, value and message text):** [UI/UX §2.1, §2.2, §2.3, §3, §4.1, §4.1.1, §4.1.3, §4.1.5, §4.3, §4.4.1, §4.10, §4.11, §4.12, §6](../ux/ui-spec.md) · [PRD: *One screen*, *Org pane*, the *Org pane shape* decision](../product/prd.md) · [TD §6.5 *The org tree*, §7](../design/technical-design.md)

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints) apply. In particular:

- `make check` (format check, clippy, tests, `cargo deny`, `typos`) passes before every commit. Conventional commits, no `Co-Authored-By`, never push.
- Toolchain 1.99.0, edition 2024. No `unwrap`/`expect` outside tests. No `unsafe`.
- `duohive-core` does no I/O. `duohive-tui` and `duohive-store` depend only on `duohive-core`.
- Test first, except deletions.
- Every text colour meets 4.5:1 on `dark` and `light` (UI §6). Colour is never the only signal. No hover: pointer motion is not read.
- Under `auto` and `NO_COLOR` no background is painted: a selected row keeps its `▌` and bold name, the typing row is reverse video.
- Pane widths: 50 columns at 100 wide or more, 32 below (UI §3). Inner width is the pane width minus 4; the `▌` sits in the padding cell.
- New `*_tests` modules are declared by hand: `render/mod.rs` lists every render test module, and `lib.rs` the others.

## Decisions

| # | Decision |
|---|---|
| OIT-D1 | **Delete first.** OIT.0 to OIT.2 remove the setting, the key and the boxes while the old tree is still drawn, so each commit passes `make check` and the redesign is a reshaping of one drawer. |
| OIT-D2 | **`tree_rows` stays the one pure row builder** (TD §6.5). A row's height never depends on selection; the `Reply` row kind goes (the reply is a field of the agent row) and a `Notice` kind replaces its other use. |
| OIT-D3 | **Columns are computed by the painter, not the builder:** the name column is as wide as the longest visible `name + ✉ n`, at most 18 cells; the reply gets what is left, and is dropped under 8 cells. `compact` (Layout) now only means the 32-column pane: no replies. |
| OIT-D4 | **A legacy `org_layout` is tolerated, never refused or reported:** in `settings.toml` (any value) and in `[keys]`. It is not written back. |
| OIT-D5 | **Hit-testing returns where on the row:** `render::org_hit(l, m, replies, at) -> Option<OrgHit>`, with `OrgHit { key: NodeKey, on_mark: bool }`; `key_at` is removed. |

## Review Focus

1. A `settings.toml` from #79 with `org_layout = "boxes"`, `"tree"` or `"grid"`, and a `[keys]` entry `org_layout = "x"`, loads with no error and no notice (OIT.0, OIT.1).
2. An agent name of 40 characters with `✉ 12` at 32 columns: cut in the middle, time still right-aligned, no overflow (OIT.5).
3. A problem under an agent at 32 columns wraps to at most 3 lines and keeps its fix hint; selecting the agent changes no row's height (OIT.5, OIT.6).
4. A pane shorter than the rows: the selected row and its problem lines stay on screen; the wheel scrolls without moving the selection (OIT.6).
5. The filter with folded groups, an org with only a role directly under Duo, and an empty org: no crash, the rule and roll-up draw, `no agent is <state>` shows (OIT.3, OIT.4).

## File structure

- Modify: `crates/duohive-core/src/{settings,command}.rs`, `engine/{mod,create_org}.rs` (OIT.0); `crates/duohive-store/tests/settings_file.rs`.
- Modify: `crates/duohive-tui/src/{keymap,input,model,lib}.rs`, `forms/settings.rs`, `input/{settings,panes,mouse}.rs`, `render/{first_run,help,header,settings,form,needs_you,mod,org_pane}.rs`, `tree.rs`, `theme.rs`, `fixtures.rs`.
- Delete: `boxes.rs`, `boxes_tests.rs`, `wordmark.rs`, `render/{org_boxes,org_boxes_tests,manager_card}.rs` and their snapshots.
- Docs (OIT.8): `docs/plans/{status,org-boxes-plan}.md`, `docs/README.md`, `docs/design/technical-design.md`, `CHANGELOG.md`.

### Task OIT.0: Remove `OrgLayout` from the core

**Files:** `settings.rs`, `command.rs`, `engine/mod.rs`, `engine/create_org.rs` (+ `create_org/tests.rs`), `crates/duohive-store/tests/settings_file.rs`, `crates/duohive/tests/app.rs`, `crates/duohive-tui/src/{input.rs,first_run/mod.rs}` (call sites only, to compile).

**Interfaces:** Produces: `Settings` without `org_layout`; `Command::CreateOrg { template, your_name, duo_cli }` without `org_layout`.

- [ ] **Step 1: Tests.** In `settings.rs`: `a_legacy_org_layout_line_loads_and_is_not_written_back` (for `boxes`, `tree` and `grid`: `toml::from_str::<Settings>` is `Ok`, and `toml::to_string` of it has no `org_layout`). In the store test, a file with `org_layout = "boxes"` and a changed `theme` loads, saves, and the saved file has no `org_layout` and keeps the theme. Delete the three old org-layout tests.
- [ ] **Step 2: Run** `cargo test -p duohive-core settings` — Expected: FAIL (compile or the `grid` case refused).
- [ ] **Step 3: Delete** the `OrgLayout` enum, the field and the `CreateOrg` field with its engine plumbing. Accept a legacy key with a skipped-on-serialize field that ignores any value (`serde::de::IgnoredAny` under `#[serde(rename = "org_layout", default, skip_serializing)]`, or the simplest type that compiles with the derives).
- [ ] **Step 4: Fix call sites** (`input.rs:425-427` sets `m.settings.org_layout` after `CreateOrg`: delete; the wizard stops passing the field). TUI code that still reads the setting is removed in OIT.1, so leave it compiling with the smallest edit.
- [ ] **Step 5: Run** `make check` — Expected: PASS. Commit `refactor: remove the org layout setting from the core`.

### Task OIT.1: Remove the layout choice from the TUI

**Files:** `keymap.rs`, `input.rs` (`CycleLayout`, line ~316 and ~999), `input/{settings.rs,settings_tests.rs,tests.rs,menu_tests.rs}`, `forms/settings.rs` (+ tests), `render/{settings,first_run,help,header}.rs` (+ tests), `first_run/{mod.rs,tests.rs}`, `model.rs:~298`.

**Interfaces:** Consumes: OIT.0. Produces: no `ActionId::OrgLayout`, no `SettingsRow::OrgLayout`, no first-run layout row; `Keymap::from_settings` ignores the id `org_layout` without a notice.

- [ ] **Step 1: Tests.** `keymap.rs`: `a_legacy_org_layout_binding_is_ignored_without_a_notice` (`from_settings` with `org_layout = "x"` gives no notice and `x` stays unbound), and `l` is free (no default binding on `l`). `forms/settings.rs`: `SettingsRow::Theme.next()` is `SettingsRow::LastReply`. First-run: the Step 1 focus cycle has no layout row (the controls count drops by one) and `CreateOrg` is sent without it.
- [ ] **Step 2: Run** `cargo test -p duohive-tui keymap`, then `forms`, then `first_run` (one filter per command) — Expected: FAIL.
- [ ] **Step 3: Delete** the action, its default, its `NEW_DEFAULTS` entry (the array and `yield_new_default` stay for `Resume`), the row, `other_layout`, the first-run row and hint, the help pair, `Action::CycleLayout`, the settings-row key hint, and the `org_scroll` clearing on a layout change in `model.rs`. Skip `org_layout` in `from_settings` before the unknown-id notice.
- [ ] **Step 4: Run** `make check`; re-accept the first-run and settings snapshots after reading each diff (`cargo insta review`). Commit `refactor: remove the org layout choice from the TUI`.

### Task OIT.2: Delete the boxes, the Manager card and the wordmark

**Files:** delete `boxes.rs`, `boxes_tests.rs`, `wordmark.rs`, `render/org_boxes.rs`, `render/org_boxes_tests.rs`, `render/manager_card.rs`, their snapshots; modify `lib.rs`, `render/{mod,org_pane,needs_you,form}.rs`, `theme.rs`, `render/{colour_tests,pane_tests,a11y_tests}.rs`.

**Interfaces:** Produces: `org_pane::draw` always draws the tree; `org_replies` is `settings.show_last_reply && shows_replies(area)` (unchanged for now); `Palette` without `pill`, `Pill` and the chip tokens (keep `hue`, `tint`, `tint_manager`, `emphasis`, `selected`).

- [ ] **Step 1: Delete** the files and module lines; collapse `drawn_layout`, `key_at` and `wheel` dispatch to the tree functions (`key_at_tree`, `wheel_tree` become `key_at`, `wheel` until OIT.6 replaces `key_at`); drop the Edit-org wordmark rows in `form.rs` (~180, ~280); drop `draw_boxes_row` and the `boxes` branch in `needs_you.rs`; drop the manager-pill tests in `colour_tests.rs`.
- [ ] **Step 2: Run** `make check` — Expected: PASS. Pane snapshots that were boxes are deleted; tree snapshots are unchanged.
- [ ] **Step 3: Commit** `refactor: remove the org boxes, the Manager card and the wordmark`.

### Task OIT.3: The row model

**Files:** `tree.rs`, `fixtures.rs`.

**Interfaces:** Produces (consumed by OIT.4 to OIT.6):
- `TreeRow { kind, key, prefix, label, right, inbox, time: String, reply: Option<String> }`; `TreeRowKind::{Duo, Team, Role, Agent, Notice, Problem, EmptyRole, EmptyOrg, FilterEmpty}` (`Reply` removed).
- `pub fn tree_rows(m: &UiModel, compact: bool, show_replies: bool, now: Millis) -> Vec<TreeRow>` — same signature; `prefix` is indent only (never connectors): team and root role `""`, role in a team `"  "`, an agent `"   "` under a role in a team and `" "` under a root role; problem, notice and empty-role lines are indented to the agent's name column (agent prefix + 2).
- Group `label` is `▾ name` or `▸ name` (no `▣` `◇`); `right` is the roll-up, or `(n)` for a folded group with no roll-up (the `group_right` state-glyph fallback goes). A role in a team has an empty `right` while unfolded.
- Duo's `label` is `⬢ name`, `right` is `<n> need you` or `nothing needs you`, `n` being the header's need-you count (reuse the function the header calls).
- An agent row: `label` is the name, `time` the age (`2m`), `reply` the one-line reply when `show_replies && !compact` and the agent has no problem. The agent's glyph and Duo's state are painted from the model at draw time (spinner), as `draw_state` does.

- [ ] **Step 1: Tests** (replace the two in `tree.rs`, on `spec_model()` at `NOW`): `rows_have_indent_prefixes_and_no_connectors` (kinds `[Duo, Team, Role, Agent, Agent, Role, Agent, Team, Role, Agent, Agent, Agent]`, `rows[3].prefix == "   "`, `rows[1].label == "▾ Payments"`, `rows[1].right == " ● 1 ◆ 1"`, `rows[0].right == "2 need you"`), `an_agents_reply_and_time_are_fields_of_its_row` (`rows[3].time == "2m"`, `rows[3].reply.as_deref() == Some("Running go test ./...")`), `replies_are_dropped_when_off_or_compact`, `a_folded_group_without_a_roll_up_shows_its_count` (`▸ QA` with `right == "(1)"`), `a_problem_line_is_indented_under_the_name_and_hides_the_reply`, `a_role_directly_under_duo_is_a_top_level_row_with_a_roll_up`, `the_filter_keeps_duo_and_matching_groups_only`, `an_empty_org_is_duo_alone` (the message is the agent pane's, UI §4.12).
- [ ] **Step 2: Run** `cargo test -p duohive-tui tree::` — Expected: FAIL.
- [ ] **Step 3: Implement** by editing `Ctx` (`branch`, `detail_prefix`, `group_label`, `role`, `detail`, `duo`) as above; delete `TEE/ELBOW/PIPE/GAP`.
- [ ] **Step 4:** `org_pane.rs` compiles against the new rows with the smallest edit (it will look wrong until OIT.5). Update in this task the pane tests and snapshots that assert connectors or `Reply` rows (`pane_tests.rs`, `a11y_tests.rs`, `filter_tests.rs`, `live_tests.rs`, `tests.rs`), so `make check` passes at this commit; OIT.4 and OIT.5 re-accept what they change again. Run `make check` — Expected: PASS. Commit `feat: the org rows are an indented tree with the reply on the agent's row`.

### Task OIT.4: Draw Duo, team and role rows

**Files:** `render/org_pane.rs` (+ `render/org_pane_tests.rs`, declared in `render/mod.rs`), `theme.rs`.

**Interfaces:** Consumes OIT.3. Produces `fn draw_group_row`, `fn draw_duo_row` and the shared `fn row_wash(p, org, key, typed) -> Option<Style>` used by OIT.5.

- [ ] **Step 1: Tests** (a `TestBackend` buffer at 50×30, `dark`): the Payments row reads `▾ Payments` then `─` cells in `hue(teal)` blended 65% over `bg`, then the roll-up right-aligned with one space before the border cell; a folded team shows `(2)`; the name is bold in the hue; a selected team has `▌` in the hue, a 30% wash across the inner width, the name bold in `emphasis()`, the fold mark and roll-up text `fg`; Duo's row is `⬢ Duo` bold, `◦ idle` (glyph by state colour, word muted), `2 need you` muted at the right edge, wash `manager` at 26% when selected; a role in a team has no rule; a root role has a rule. Under `Look::Auto` no cell has a background but the selected row keeps `▌` and bold.
- [ ] **Step 2: Run** — Expected: FAIL.
- [ ] **Step 3: Implement** the three drawers; the rule is `─` filling from one cell after the name to one cell before the roll-up (to the edge when there is none). `draw_roll_up` is reused unchanged.
- [ ] **Step 4: Run** the tests — PASS. Commit `feat: draw Duo, team and role rows of the inline tree`.

### Task OIT.5: Draw agent rows

**Files:** `render/org_pane.rs`, `render/{pane_tests,a11y_tests,filter_tests,live_tests,tests}.rs` snapshots.

**Interfaces:** Consumes OIT.3, OIT.4. Produces `fn draw_agent_row(buf, slot, row, cols: AgentCols, m, ctx, (selected, typed))` and `struct AgentCols { name: usize }`, with `fn agent_cols(rows: &[TreeRow], width: usize) -> AgentCols` (OIT-D3).

- [ ] **Step 1: Tests:** `an_agent_row_is_glyph_name_inbox_time_reply` (50×30: glyph at column 3 of the content, name at 5, `✉1` after the name, time right-aligned in 4 cells after the name column, then two spaces and the reply in `fg_muted` cut with `…`); `names_and_times_line_up_across_agents`; `the_reply_is_dropped_under_eight_cells` and never at the 32-column pane; `a_long_name_is_cut_in_the_middle` (40 chars + `✉ 12` at 32 columns: row ends at the pane edge, time intact); `the_selected_agent_row_is_one_line_with_wash_bar_and_bold_name` and the rows below are at the same `y` as unselected; `the_typed_row_is_solid_in_the_hue_with_bg_text_and_a_reverse_video_row_under_auto`; `a_problem_line_wraps_to_three_lines_keeping_the_hint` (`wrap_problems` kept, prefix = name column); `a_long_notice_wraps_to_three_lines_in_muted` (`wrap_problems` wraps `Notice` rows as well as `Problem` rows, UI §4.1.5); the spinner glyph cycles for a working agent and is `●` with Reduce motion.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** `draw_agent_row` replacing `TreeRowKind::Agent`/`Reply` branches and `draw_state`; the glyph keeps `state_color` and the `~` marker; on a selected row every text is `fg` (UI §4.1.5). Remove `WIDE_RIGHT`/`COMPACT_RIGHT`.
- [ ] **Step 4: Run** `make check`; read each re-accepted snapshot against the spec's mocks (UI §4.1, §4.1.5, §4.12), then `cargo insta accept`. Commit `feat: one line per agent in the org tree`.

### Task OIT.6: Scrolling, hit-testing and the fold keys

**Files:** `render/{org_pane,hits,mod}.rs`, `input/{mouse,panes}.rs` (+ their tests).

**Interfaces:** Produces `pub(crate) struct OrgHit { pub key: NodeKey, pub on_mark: bool }` and `pub(super) fn org_hit(l: &Layout, m: &UiModel, replies: bool, at: Position) -> Option<OrgHit>` (OIT-D5); `panes::fold` and `panes::unfold` with the new rules.

- [ ] **Step 1: Tests:** `a_click_on_the_fold_mark_folds_and_selects` and `a_click_elsewhere_on_a_group_only_selects` (the mark is the first two cells of the row's label, `▾ `/`▸ `, in column terms of the row's prefix); `a_click_on_a_problem_line_selects_its_agent`; `left_on_an_unfolded_group_folds_it`, `left_on_a_folded_group_or_an_agent_selects_the_parent` (a role's parent is its team; a root role's and a team's is Duo), `right_on_a_folded_group_unfolds_it`, `right_on_an_unfolded_group_selects_its_first_child`, `right_on_an_agent_does_nothing`; the selected row and its problem lines stay on screen in a pane shorter than the rows; the wheel moves `org_scroll` and not the selection.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** `org_hit` over the same row list the painter uses (so heights cannot disagree), calling `input::mouse` to fold on `on_mark` before selecting; rewrite `fold`/`unfold` in `panes.rs`.
- [ ] **Step 4: Run** `make check`. Commit `feat: fold marks, ←/→ through the tree and hit-testing the inline rows`.

### Task OIT.7: Needs you, the narrow pane, the filter and the chrome

**Files:** `render/{needs_you,header,mod}.rs`, tests and snapshots (`pane_tests`, `filter_tests`, `screen_tests`, `live_tests`).

- [ ] **Step 1: Tests:** at 100×30 and 120×36 Needs you rows are glyph, name, word, time and reason; at 80×24 glyph, name and time; `org_replies` is `settings.show_last_reply && !compact` (no 120×36 threshold: replies show at 100×30); the org footer reads `tab pane · ↑↓ move · ←→ fold · enter type · space give work · ? help` where `enter type` is as before; a filter keeps Duo's row (`no agent is <state> · esc clears the filter` when nothing matches); the main-screen snapshots at 120×36 and 80×24 match UI §4.1's mocks.
- [ ] **Step 2: Run** — FAIL where the expectation changed.
- [ ] **Step 3: Implement** the `org_replies` change in `render/mod.rs` and drop `shows_replies` if nothing else uses it; adjust the footer text.
- [ ] **Step 4: Run** `make check`; review and accept snapshots. Commit `feat: needs you, the narrow pane and the filter on the inline tree`.

### Task OIT.8: Accessibility, docs sync and the gate

**Files:** `render/{colour_tests,a11y_tests}.rs`, `docs/design/technical-design.md`, `docs/plans/{status,org-boxes-plan}.md`, `docs/README.md`, `CHANGELOG.md`, `README.md`.

- [ ] **Step 1: Tests:** the contrast rows of UI §6 for the new colours (a team's name on `bg`: teal 7.92/4.91, violet 6.53/6.88, slate 6.13/7.00, orchid 7.36/5.83; the selected row's bold name and `fg` on the lowest 30% wash: 7.26/8.89; Duo's selected row 6.16/9.57) hold in `colour_tests`; with `NO_COLOR` the selected and typed rows are still distinguishable by `▌`, bold and reverse video.
- [ ] **Step 2: Docs.** `CHANGELOG.md` `[Unreleased]`: `### Changed` the org pane is one inline tree; `### Removed` the boxes, the Manager card, the Org layout setting and `l`. `org-boxes-plan.md` status: superseded by this plan. Add this plan to `docs/README.md`'s plans row and to `status.md` (Later v1.1: built on `feat/org-tree`, not merged), and correct its org-boxes entry.
- [ ] **Step 3: Run** `make check` — PASS; then `duohive bench --gate` is the author's step.
- [ ] **Step 4: Commit** `docs: the org tree plan, status and changelog`.

**Hand check (the author):** `duohive bench --gate`; the inline tree at 100×30, 120×36 and 80×24 in `dark`, `light`, `auto` and `NO_COLOR`; a click on a `▾`; `←` `→` through a team.
