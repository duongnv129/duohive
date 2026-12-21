# Eight team colours — Implementation Plan

**State:** Shipped in 0.1.0-alpha.8 (#89) · the hand check (TC.4) is open

**History:** Plan, 2026-12-04. Approved by the author 2026-12-04 (UI, PRD and TD edits approved first): the team palette grows from four hues to eight, so five or six sibling teams stop repeating a colour and the Colour list offers more to choose from.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** `rose`, `moss`, `ice` and `clay` join `teal`, `violet`, `slate` and `orchid` as team colours.

**Architecture:** `TeamColour` gains four variants appended to `ALL`, so existing orgs keep their colours; the wrap moves from the fifth sibling to the ninth. The theme maps each new hue to a shade (`dark`, `light`) or to an existing hue's ANSI colour (`auto`). The form's Colour row takes two lines of four names, because eight radio entries do not fit the 72 to 80 column forms.

**Specs (already updated; the plan argues from them):** [UI §2.3, §4.4.1, §6](../ux/ui-spec.md) · [TD §7 *Team colour*](../design/technical-design.md) · [PRD *Colour*](../product/prd.md)

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; conventional commits, no `Co-Authored-By`, no trace of Claude or Anthropic, never push; no `unwrap`/`expect` outside tests; `duohive-core` does no I/O; test first.

- hues, in `ALL` order: `teal`, `violet`, `slate`, `orchid`, `rose`, `moss`, `ice`, `clay`;
- `dark` / `light`: rose #EDB6BD / #D31756, moss #95BF40 / #517915, ice #198DE6 / #1577C1, clay #B9785B / #834321;
- `auto`: rose → 256-colour 168, moss → 106, ice → 74, clay → 130 (the older four keep their ANSI colours);
- no two hues look alike: every pair on `dark` and `light` is at least ΔE 25 apart (CIE76 in L*a*b*), and no two share a colour under `auto`;
- the unknown-colour error: `unknown colour "tael" · teal, violet, slate, orchid, rose, moss, ice or clay`;
- name contrast on `bg` (dark, light): rose 10.80 / 5.00, moss 8.81 / 4.91, ice 5.38 / 4.53, clay 5.30 / 7.21.

## Review Focus

- A hand-edited `org.toml` with no `color` and five or more siblings: the fifth sibling now takes `rose`, not `teal`, and the first save writes every effective colour.
- An `org.toml` that names a new hue, opened by a build with four: refused (TD §7 says so); no test here, noted in the guide.
- The Colour row on a narrow terminal: all eight names stay reachable by `←` `→` and by click.
- `NO_COLOR` (mono): the four new hues draw with no colour, as the old four.

## Tasks

### Task 1: Core palette

**Files:** `crates/duohive-core/src/colour.rs`, `crates/duohive-core/src/engine/org_edit/tests/colours.rs`

**Interfaces:** Produces `TeamColour::{Rose, Moss, Ice, Clay}`, `TeamColour::ALL: [TeamColour; 8]`; `next_free` and `at` wrap modulo `ALL.len()`.

- [ ] Update the tests first: `parse_accepts_the_eight_names_and_refuses_others` (the new error text); `next_free_takes_the_first_unused_then_wraps` (all eight used gives `Teal`, nine used gives `Violet`); `colour_of_derives_from_position_when_unset` (the fifth sibling is `Rose`); serde round-trips `"clay"`. Run them: they fail.
- [ ] Add the variants, extend `ALL` and the `name` match, and replace the literal `4` and the message text. Run `cargo test -p duohive-core`: pass.
- [ ] Fix any org-edit colour test whose expectation was the old wrap.

### Task 2: Theme shades

**Files:** `crates/duohive-tui/src/theme.rs`, `crates/duohive-tui/src/render/colour_tests.rs`

**Interfaces:** Consumes Task 1. `Palette::hue(TeamColour)` returns the Global Constraints value for each look; mono stays `Color::Reset`.

- [ ] Extend `team_hues_meet_the_contrast_floor` with the eight ratios above (dark and light), `auto_maps_hues_to_ansi` with the four `auto` mappings and add `no_two_hues_look_alike`; `mono_has_no_colour` already runs over `ALL`. Run: fail.
- [ ] Extend the `dark` and `light` tables to eight entries and the `auto` match. Check `lowest_on_wash` and the typing-row tests still pass with the new hues in the loop (their lowest hue is still `teal`); if a figure moves, the spec's §6 row is wrong and is fixed with it.
- [ ] `cargo test -p duohive-tui colour`: pass.

### Task 3: The Colour row on two lines

**Files:** `crates/duohive-tui/src/forms/field.rs` (`Field::height`), `crates/duohive-tui/src/render/form.rs` (`draw_colours`, the `Row::Cont` arm), `crates/duohive-tui/src/forms/role.rs` (doc comment), `crates/duohive-tui/src/forms/tests/colours.rs`

**Interfaces:** Consumes Task 1. `Field::height()` is 2 for `FieldId::Colour`; `draw_colours` draws names `0..4` on the field's line and `4..8` on its continuation row, both aligned at the same column, with the same click targets (`→` once per name to go).

- [ ] Update tests: `new_team_form_starts_on_the_next_free_colour` lists eight names; `the_colour_row_shows_all_eight_names_each_in_its_hue` finds `rose` to `clay` on the line below `Colour`, each in its hue, and the chosen one bold with `(•)`; a click on `clay` selects it; no name is drawn past the border at the form's width. Run: fail.
- [ ] Give the Colour field height 2, split `draw_colours` by a name range, and call it from the `Row::Cont` arm for a Colour field.
- [ ] Run the forms tests and refresh any snapshot under `forms/tests/snapshots` that shows the Colour row; read each diff before accepting it.

### Task 4: Docs, guide and acceptance

**Files:** `docs/ux/ui-spec.md` (§4.4.1 mock to the two-line radio row), `docs/plans/status.md`, `CHANGELOG.md`

- [ ] Redraw the §4.4.1 mock as two lines of radio marks; add the plan to `status.md` (v1.1) and an Unreleased changelog line. The guide never names the hues, so it is unchanged.
- [ ] `make check` passes.
- [ ] **TC.4, hand check (author):** open the New team form and an org of eight or more teams in `auto`, `dark` and `light`, and look at `moss` beside the green `status.done`, `ice` beside the blue accent and `rose` beside `status.error`.
