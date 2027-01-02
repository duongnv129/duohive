# DuoHive — UI/UX Spec

**Owns:** what every screen looks like and how it behaves: layout, copy, keys, colours, states and errors as the user sees them.
**Does not own:** what DuoHive does and why (the [PRD](../product/prd.md)), how it is built (the [technical design](../design/technical-design.md)), or build status ([plans/status.md](../plans/status.md)).
Living document, edited in place; see [where each kind of fact lives](../README.md#where-each-kind-of-fact-lives).

---

## 1. Design direction

| | |
|---|---|
| **Purpose** | Steer a team of AI agents from one screen |
| **Audience** | A manager who glances at it many times a day; the first question is always *who needs me?* |
| **Tone** | A dense, calm, technical control room. Quiet by default; loud only when someone needs you |
| **Memorable detail** | **Amber means "needs you."** It is the hive's honey colour, and it colours only the glyphs of states that need you (focus is the one UI accent; a team's hue and Duo's Manager colour are the only others, §2.3), so the eye goes straight to what is waiting. Duo's glyph is a honeycomb cell, `⬢`. |
| **Constraints** | 80×24 minimum. Colour is never the only signal. Every action works by key and by mouse. The same key does the same thing in every pane. |

**Anti-patterns:**

- **No decoration:** no borders inside borders, no ASCII art, no banners. One stated exception: the `@` / `/` suggestion popup.
- **No motion except the working spinner.**
- **No feature descriptions on screen:** the controls and the `?` map speak for themselves.

## 2. Visual language

### 2.1 Status

Each state has a glyph and a word, so it reads without colour.
In the org tree (§4.1.5) a row carries the glyph and the time, not the word; Needs you rows use the short word ("waiting"); definitions and help use the full one ("waiting on you").

| Glyph | State | Meaning | Colour token | In Needs you |
|---|---|---|---|---|
| `○` | stopped | No live session | `fg.muted` | no |
| `◌` | starting | The CLI is launching | `fg.muted` | no |
| `●` | working | Running a turn. Animated as a spinner (below) | `status.working` (`fg`: no colour) | no |
| `◆` | waiting (on you) | The CLI is asking you something | `status.attention` (amber) | yes |
| `✓` | finished | The turn just ended and you haven't looked. Selecting the agent makes it idle | `status.done` | no (desktop alert) |
| `◦` | idle | At rest with a live session and nothing new | `fg.muted` | no |
| `✕` | errored | Failed to launch, or exited unexpectedly; the reason is on the line under its row (§4.1.5) | `status.error` | yes |
| `◷` | quiet | Overlay: a working or starting agent with no output and no hook for the quiet threshold. Replaces the working glyph | `status.attention` (amber) | yes |
| `~` | marker before the glyph | The state was read from the screen, not reported by the CLI (`~● working`) | none; glyph only | – |

- **Duo:** goes straight to idle after a turn; it is never shown as finished.
- **Working spinner:** the `●` cycles `◐◓◑◒` at 4 frames a second, only on rows on screen. The word stays fixed. With **Reduce motion** on (Settings), it stays `●`. Mock-ups draw the static `●`.
- **State cell:** in the org tree (§4.1.5) the `~` marker (or a space) and the glyph lead the row and the time follows the name, right-aligned in 4 cells (`2m`, `4h`, `3d`).
  A Needs you row (§4.1.3) keeps the word: glyph, name, the word padded to 9 cells, then the time (`billing-api  waiting    4m`).

### 2.2 Tree glyphs

| Glyph | Node |
|---|---|
| `⬢` | Duo: the first row of the org tree (§4.1.5) |
| (none) | Agent: just its name |
| `▾` `▸` | Unfolded / folded group. Used for folding only |
| `───` | The rule after a team's or top-level role's name, filling the row up to its roll-up: the divider between teams (§4.1.5) |
| `▌` | The selected row of the org pane: a bar in its team's hue, plus a wash across the row (§4.1.5) |
| `✉1` | Messages waiting for this agent |

- **Focused pane:** always drawn with a heavy border (`┏━┓`); other panes use a light one (`┌─┐`).
  Both are `border`; the focused pane's title takes the accent (`border.focus`), which is added, never relied on.
  While the org pane or Needs you has focus, the Needs you separator and its highlighted row's `▌` take the accent too, and so does the `▌` of the chat's suggestion list.

### 2.3 Colour tokens

The screen exists to show the agents' code, so DuoHive's own chrome stays quiet:

- **One UI accent, for focus only.**
  `border.focus` colours the focused pane's title, the Needs you separator and highlighted row while those have focus, and the chat suggestion list's `▌`.
  Nothing else uses it. Duo's row in the tree and in the chat title is bold, not coloured.
  The only other colours are a team's hue and the Manager colour (below), which find a team, or Duo, at a glance and never mean a state: amber, green and red stay reserved for status, and the palette keeps clear of them and of the blue accent.
- **Colour only where you're needed.**
  `status.attention`, `status.error` and `status.done` colour their glyph, never the word or the time (which are `fg.muted`).
  Working, starting, idle and stopped carry no colour: the spinner already says "working".
- **Neutral lines.** Every pane border, focused or not, is `border`; a team's rule in the org tree takes its hue (§4.1.5).
  Focus is the heavy border shape (§2.2) and the accent title.
  There is one surface colour: `bg.panel` is `bg`.
- **Restrained colour.** One neutral family per theme; accents below 80% saturation.

There are three themes:

- **`auto`, the default, follows the terminal.**
  DuoHive paints no background: the screen, the focused pane and the selected row show the terminal's own background, and text is the terminal's own foreground.
  The other tokens are the terminal's ANSI colours, so the terminal's theme decides their exact shades and DuoHive never clashes with it.
  The selected row is its `▌` bar and bold text, with no background.
- **`dark` and `light`** paint their own palettes. Every text token meets 4.5:1 on `bg` and `selection` in both (§6 lists the ratios).

| Token | Use | `auto` (default) | `dark` | `light` |
|---|---|---|---|---|
| `fg` / `fg.muted` | Text / secondary text, status words and times, inherited values, worktree states | terminal foreground / terminal foreground, dim | #D4D4D8 / #8E8E99 | #27272A / #5E5E68 |
| `bg` / `bg.panel` | Screen / focused pane (the same) | terminal background (not painted) | #111113 | #FAFAFA |
| `border` | Every pane border, focused or not | terminal foreground, dim | #2A2A2E | #E4E4E7 |
| `border.focus` | The accent: the focused pane's title, and the Needs you separator and `▌` while focused | ANSI blue | #7DA3E0 | #2F5BB8 |
| `status.working` | ● (no colour of its own) | `fg` | `fg` | `fg` |
| `status.attention` | ◆ ◷ glyphs, Needs you, approval cards | **ANSI yellow** | **#D9A94E** (amber) | **#835B10** |
| `status.done` | ✓ glyph | ANSI green | #6DB585 | #2A6E43 |
| `status.error` | ✕ glyph, error lines, the `org.toml` banner | ANSI red | #E07A7A | #A8323A |
| Duo (tree row at either size, chat title) | ⬢ and Duo's name | bold `fg` | bold `fg` | bold `fg` |
| `manager` | Duo's row: the wash and bar when selected, the solid fill when typed into (§4.1.5) | terminal foreground | #EDE6D6 | #5C5646 |
| `selection` | Selected row background in lists other than the org pane (the org pane uses the hue washes below) | none: `▌` and bold | #1F2430 | #ECEFF5 |

**Team hues.** A team, or a role directly under Duo, has one hue from this palette, and the roles inside a team use their team's.
The teams and the roles directly under Duo (the *siblings*) take the colours in turn, teams first and each kind in file order: the first takes `teal`, the next `violet`, then `slate`, `orchid`, `rose`, `moss`, `ice` and `clay`, and the ninth wraps to `teal` again.
A new team or top-level role takes the first colour no sibling uses, or, when all eight are used, the colour at index `n` of the palette, counted round from `teal`, where `n` is the number of siblings it joins (the ninth sibling takes `teal`, the tenth `violet`, and so on round the palette, wherever it sorts).
`org.toml` can set one (`color`, TD §7).
Every use of a hue is derived from it:

| Use | How it is drawn |
|---|---|
| Name (a team's or a role's) and its `▾` `▸` mark | the hue, bold |
| Rule after a team's or top-level role's name | the hue at 65% over `bg` (never relied on: the name and the roll-up say the same) |
| Selected row (§4.1.5; an agent's, a team's, a role's or Duo's) | `▌` in the hue and the hue at 30% over `bg` across the row (Duo's row: `manager` at 26%). The name is bold (white on `dark`; Duo's is bold `fg`) and the glyph and every other text on it is `fg`, never the hue, `fg.muted` or a status colour: they would fall below 4.5:1 on the wash (§6) |
| Typing row | white text on the hue (on `dark` the hue deepened to 45% over `bg`, Duo's `manager` to 30%, so white keeps 4.5:1; on `light` the hue itself), the state glyph included: it keeps its shape but takes the white, with no cell of its own |

| Hue | `dark` | `light` | `auto` (the terminal's colour, and reverse video for solid rows) |
|---|---|---|---|
| `teal` | #4fb8b0 | #1F7A74 | ANSI cyan |
| `violet` | #a08ae6 | #5B45B0 | ANSI magenta |
| `slate` | #8b93a7 | #4F566B | `fg.muted` |
| `orchid` | #d48ac0 | #9B3F86 | ANSI bright magenta |
| `rose` | #EDB6BD | #D31756 | 256-colour 168 |
| `moss` | #95BF40 | #517915 | 256-colour 106 |
| `ice` | #198DE6 | #1577C1 | 256-colour 74 |
| `clay` | #B9785B | #834321 | 256-colour 130 |

No two hues may look alike, so the eight are spread round the colour wheel, away from the status colours and `manager`: `moss` is a green-yellow, not the green of `status.done`; `ice` a blue, not the accent; `rose` a pink, not the red of `status.error`.
On `dark` and `light` every two hues are at least 25 apart in CIE L*a*b* (ΔE), and a test fails if a change brings two closer.
Under `auto` the four newer hues are fixed 256-colour shades, because the sixteen ANSI colours have no spare one, so the terminal's own theme does not recolour them; no two hues ever ask for the same colour.
Under `auto` DuoHive paints no background, so the 65% rule, the wash and the white text on a hue are not available: a rule is the hue's ANSI colour, the wash is dropped (the bar and the bold name remain), and a solid row is the colour reversed.

**The Manager colour.** Duo is not a team, so it takes no team hue: it has its own warm neutral, `manager`, `#EDE6D6` (ivory) on `dark` and `#5C5646` on `light`, and the terminal's foreground under `auto`.
It is used for Duo's row only: the wash (26%) and bar when it is selected and the solid fill (30% over `bg` on `dark`, the colour itself on `light`) when you type to Duo; a team or top-level role with no colour of its own is washed with it too.
It is kept apart from the status colours, so ivory never reads as amber.


### 2.4 Text

- **Names:** agent names are monospace identifiers (`auth-service`), never title-cased.
- **Times:** short form (`2m`, `4h`, `3d`); absolute times only in chat (`10:05`).
- **Last reply:** shown in `fg.muted`, without quotes, at the end of the agent's row in the org tree (§4.1.5) while the last-reply setting is on and the row has room; a problem or notice line comes under the row.
- **After a restart:** an agent resumed by DuoHive shows the notice line `resumed after restart · was working` (or `waiting`, `starting`) under its row until its next turn starts, so you know it needs telling to continue; DuoHive sends nothing.
  One whose session is gone, or could not be listed or used, is `stopped` with `couldn't resume · <reason>` there until you act on it (`enter`).
  One whose launch fails is `errored` with the reason, as for any start (§4.12).
- **Labels:** sentence case everywhere ("Needs you", "Give work").
- **Inherited values:** always `inherit: <value>`, in `fg.muted`.
- **Truncation:**
  - names are cut in the middle with `…` (`billing-…-worker`);
  - pane titles and breadcrumbs are cut from the left (`… › Backend › billing-api`);
  - last replies are cut at the pane edge with `…`;
  - chat lines wrap with a hanging indent under the message text;
  - when the newest chat entry is taller than the history, its first lines show (friction entry 13).

## 3. Layout

The main screen has three panes (§4.1): the org pane (with Needs you pinned at its bottom), the agent pane, and the chat pane.

| Width × height | Org pane | Agent pane | Chat pane |
|---|---|---|---|
| ≥ 120 × 36 | 50 cols, the org tree with last replies (§4.1.5) | rest | 6 rows, grows to 12 while typing |
| 100–119 × 30 | 50 cols, the org tree with last replies | rest | 6 rows |
| 80–99 × 24 | 32 cols, the org tree without last replies | rest | 4 rows |
| < 80 × 24 | — | — | — |

Below 80×24, DuoHive shows only "Make the window at least 80×24" and the current Needs you count.

**Chat hidden (the default):** the chat column above is 0 rows and the agent pane takes its rows. `c` shows or hides the chat, and the choice is saved (`show_chat`, TD §7).
While it is hidden, `tab` moves org → Needs you → agent, `ctrl+↑` / `ctrl+↓` do nothing, and the footer ends with `c chat`.
Each of Duo's `→` action lines shows once in the footer for 4 seconds.
**By mouse:** a click on the footer's `c chat` shows the chat, and, while it is shown, a click on `c hide` at the right end of its title bar hides it.
Showing the chat again restores its history and its draft.

**Mixed sizes:** width and height each pick a row, and the smaller row applies: 130×30 uses the 100–119 × 30 row, and 110×24 the 80–99 × 24 row. Below 80 wide or 24 tall, the too-small screen shows.

- **Shrink order:** on a small terminal, the agent pane loses detail first; below 100 columns the org pane narrows to 32 columns and its rows lose the last reply (it is the first thing to go; the glyph, name, `✉` and time stay).
  Needs you and the chat input never go.
- **Focus:** the focused pane has a heavy border and is named in the footer. `tab` moves focus: org → Needs you → agent → chat.
- **Padding:** 1 cell inside every pane border. In the org tree the selected-row bar `▌` sits in that cell.
- **Resizing:** drag the chat pane's top edge, or use `ctrl+↑` / `ctrl+↓`.

## 4. Screens

### 4.1 Main screen

Five agents plus Duo, drawn in the `dark` theme.
The agent pane has focus (Typing), and auth-service is the agent being typed into.
The org pane is the org tree (§4.1.5): Duo's row, then a line per team, role and agent, each agent with its state, time and last reply on its own line.

```
 DuoHive   5 agents · ● 2 working · ◆ 2 need you
┌─ Org ──────────────────────────────────────────┐┏━ auth-service · Claude · worktree retry-loop · TYPING ━━━━━━━━━━━━━┓
│ ⬢ Duo  ◦ idle                       2 need you │┃  > add exponential backoff to the retry loop, max 5 attempts       ┃
│ ▾ Payments ─────────────────────────── ● 1 ◆ 1 │┃                                                                    ┃
│   ▾ Backend                                    │┃  ● I'll add backoff in retry/loop.go and cover it with tests.      ┃
│▌   ● auth-service ✉1   2m  Running go test ./… │┃                                                                    ┃
│    ◆ billing-api       4m  Allow edit to api.… │┃  ● Update(internal/retry/loop.go)                                  ┃
│   ▾ QA                                         │┃    ⎿  Added 14 lines, removed 3 lines                              ┃
│    ○ pay-qa            1d                      │┃                                                                    ┃
│ ▾ Platform ─────────────────────────────── ● 1 │┃                                                                    ┃
│   ▾ Infra                                      │┃  ● Bash(go test ./internal/retry/...)                              ┃
│    ✓ infra-1           1h  Deployed v2         │┃    ⎿  ok  github.com/acme/pay/internal/retry  0.412s               ┃
│    ● infra-2           9m  Applying plan…      │┃                                                                    ┃
│                                                │┃  ✓ go test ./... (14 passed)                                       ┃
│                                                │┃  ✓ Ready for review · 3 files changed                              ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
│                                                │┃                                                                    ┃
├─ Needs you (2) ────────────────────────────────┤┃                                                                    ┃
│ ◆ billing-api  waiting    4m  "Allow edit to…" │┃ ❯ now add jitter█                                                  ┃
│ ◆ Duo          approval   2m  Add pay-web      │┃                                                                    ┃
└────────────────────────────────────────────────┘┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
┌─ ⬢ Duo · ◦ idle ─────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ 10:05 you   what's blocking the Payments team?                                                                       │
│ 10:05 Duo   billing-api is waiting on a file-edit approval; auth-service is mid-test.                                │
│             → @auth-service "run the tests again"        queued (auth-service is working)                            │
│ ❯                                                                                                                    │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 TYPING · every key goes to auth-service, ctrl+c too · ctrl+q stop typing
```

The diagram is plain text; the colours and the fills that mark selection and Typing are in §4.1.5.

- **Header:**
  - the agent count and the counts by state; the "need you" count always equals the Needs you list;
  - clicking a count filters the tree to that state (same as `f`);
  - `? help` opens the key map.
- **Org pane:**
  - **the org tree** (§4.1.5): Duo's row, then a line per team, role and agent, folded with `▾` `▸`.
    An agent's row is its state glyph, name, `✉n`, the time in that state and, while there is room and the last-reply setting is on, its last reply; selecting a row never changes the height of any row (Needs you carries the reasons);
  - **roll-ups** on every team's and top-level role's line, and on a folded role's, with a non-zero working or attention count (attention = waiting `◆`, quiet `◷` or errored `✕`; `● 1 ◆ 1`); a `~` leads the roll-up when any counted state is read from the screen (`~● 1 ◷ 1`);
  - **Needs you** is pinned at the bottom of the pane (§4.1.3).
- **Agent pane:** the selected node's content (§4.1.2).
- **Chat pane (Duo):** §4.6 and §4.7.
- **Footer:** the keys for the focused pane.
  The org footer shows `enter type` after `↑↓ move` while `enter` on the selected row would start Typing (a running agent or Duo), and `enter start` while it would start or resume a stopped or errored agent (§4.13); on a team or a role it shows neither.

**Narrow layout (80×24):** the pane is 32 columns and draws the same tree, without last replies (no room), and the chat shrinks to 4 rows.
Duo's row, the rules, the hues and the selection are as at 50 columns.

```
 DuoHive  ● 2 · ◆ 2 · ? help
┏━ Org ━━━━━━━━━━━━━━━━━━━━━━━━┓┌─ auth-service · Claude ──────────────────────┐
┃ ⬢ Duo  ◦ idle     2 need you ┃│ ✓ go test ./... (14 passed)                  │
┃ ▾ Payments ───────── ● 1 ◆ 1 ┃│ ✓ Ready for review                           │
┃   ▾ Backend                  ┃│                                              │
┃▌   ● auth-service ✉1      2m ┃│ ❯                                            │
┃    ◆ billing-api          4m ┃│                                              │
┃   ▸ QA (1)                   ┃│                                              │
┃ ▾ Generalist ────── ~● 1 ◷ 1 ┃│                                              │
┃ ~● squad-1                1m ┃│                                              │
┃  ✓ squad-2                3m ┃│                                              │
┃  ◷ squad-3                6m ┃│                                              │
┣━ Needs you (2) ━━━━━━━━━━━━━━┫│                                              │
┃ ◷ squad-3            6m      ┃│                                              │
┃ ◆ billing-api        4m      ┃│                                              │
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛└──────────────────────────────────────────────┘
┌─ ⬢ Duo · ◦ idle ─────────────────────────────────────────────────────────────┐
│ 10:05 Duo  billing-api is waiting on approval.                               │
│ ❯ _                                                                          │
└──────────────────────────────────────────────────────────────────────────────┘
 tab pane · ↑↓ move · enter type · space give work
```

#### 4.1.1 Filter

`f` cycles a filter by state (◆ need you, ● working, ✓ finished, off).
The org tree keeps only matching agents and their parents, and a chip shows in the header.
`esc` in the org pane clears it.
Clicking a header count sets the same filter; the header has counts for working and need you, so finished is reached by `f` only.

- **What matches:** ◆ need you matches the agents that are waiting, quiet or errored; ● working and ✓ finished match that state.
  The header's `need you` count also includes pending approval cards, which are not agents: the filter never hides a card, and the chip shows no count.
  The Needs you list and the chat are not filtered.
- **Nothing matches:** the tree shows `no agent is <state> · esc clears the filter` in `fg.muted`, and the chip stays.
- **The selected row is filtered out:** the selection moves to the first remaining match (the agent pane follows), and returns to nothing special when the filter clears.
- **Width:** the chip is `filtered: ◆ · esc clears` at 100 columns and wider; below that it is `filter ◆`; the counts and `? help` are never dropped.

At 80×24 the header uses the compact counts (§4.1) and the chip:

```
 DuoHive  ● 2 · ◆ 2   filter ◆ · ? help
```

```
 DuoHive   6 agents · ● 2 working · ◆ 2 need you   filtered: ◆ · esc clears · ? help
┏━ Org ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ ⬢ Duo  ◦ idle                       2 need you ┃
┃ ▾ Payments ─────────────────────────── ● 1 ◆ 1 ┃
┃   ▾ Backend                                    ┃
┃    ◆ billing-api   4m  Allow edit to api.go?   ┃
┃ ▾ Generalist ──────────────────────── ~● 1 ◷ 1 ┃
┃  ◷ squad-3         6m                          ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

The filter keeps Duo's row, which is never filtered out, the matching agents and the groups that hold them, with the same header chip and `esc` to clear it; a group with no matching agent is left out, and when nothing matches the pane shows the same one line.

#### 4.1.2 Agent pane

The agent pane has two modes.

| Mode | Enter / leave | Keys |
|---|---|---|
| **Selected** | The pane has focus without typing: reached with `tab`, by a click on any agent's row (org pane or Needs you; the pane clicked keeps focus), and by a click on a stopped or errored agent | DuoHive's keys work: `z` zoom, `tab`, `space` Give work, `PgUp` / `PgDn` or the wheel scroll the agent's scrollback, `enter` starts typing (for a stopped or errored agent it starts or resumes it instead, §4.13), `esc` goes back to the org pane |
| **Typing** | `enter` in the pane, `enter` on a running agent's row, or one click inside the pane while it shows a running agent starts it; `ctrl+q` leaves it and moves focus to the org pane with the agent still selected, so `↑` `↓` pick another agent (a click on an agent's row only selects it, so `↑` `↓` keep moving the selection) | Every key goes to the agent, `ctrl+c` included (it interrupts the agent), except while scrolled back (below). The wheel still scrolls. The title shows `TYPING` and the border is heavy |

The new-line key (`shift+enter`, or `alt+enter`; §4.10) adds a line in the agent's own input box instead of sending it; the box and its editing are the CLI's.
A key you bind to New line therefore no longer reaches the agent as itself.

To zoom while typing, press `ctrl+q`, then `z`. Zoomed, `ctrl+q` stops typing and keeps focus in the zoomed pane, since the org pane is not on screen.

**Scrolling back:** the wheel (a touchpad's two-finger scroll) goes to the pane under the pointer, without moving focus or changing mode.

- **When the agent's CLI turns on mouse reporting** (Claude Code full-screen does), the wheel and `PgUp` / `PgDn` go to the agent, in Selected and Typing modes alike, and the CLI scrolls its own view.
  DuoHive takes no snapshot of it.
- **Otherwise,** the wheel, or `PgUp` in Selected mode, freezes a snapshot of the agent's scrollback (up to 2 000 lines), 3 lines per wheel tick, and the title gains `· scrolled`; the agent keeps running.
  `PgDn` or the wheel past the bottom, or `enter` to type, returns to the live terminal.
- **Scrolled while typing** (snapshot only): Typing stays, and the title reads `· TYPING · scrolled`.
  `PgUp` / `PgDn` page the snapshot, `ctrl+q` leaves Typing (focus to the org pane) and the pane stays scrolled, the wheel or `PgDn` past the bottom returns to live (Typing stays), and any other key returns to live and goes to the agent.
- **A stopped agent, or one not shown live yet:** the wheel does nothing. A horizontal wheel does nothing anywhere.

**Right-click in Typing mode** is ignored, and so is dragging a node or the chat's edge; the wheel, clicks and selecting text are as described here.

**Clicks:** a click on an agent's row (org pane or Needs you) only selects it and keeps that pane's focus, so `↑` `↓`, `e`, `s`, `space` and the rest of the pane's keys work at once;
a finished agent is marked seen, a team or role is not folded (unless the click is on its `▾` `▸` mark, §4.1.5), and the footer shows `enter type` (§4.1) for a running agent.
People click a row to look around or to pick an agent to edit or give work to; `enter` types.
A click inside the agent pane while it shows an agent, unless the agent is stopped or errored, focuses the pane and starts Typing.
It takes effect when the button is released, and only if the press did not become a drag (a text selection), so that still works.
Inside the pane a stopped or errored agent's click focuses it in Selected mode; a click that starts Typing keeps a scrolled-back snapshot (`TYPING · scrolled`), where `enter` returns to live; a finished agent takes input, so a click in its pane starts Typing (and marks it seen).
If the agent's live terminal isn't showing yet, Typing starts when it appears (about half a second at most).
Until then the typed keys that would otherwise be DuoHive's (`space`, `z`, `r` and the like, `q` and `ctrl+c` included) are ignored rather than buffered, so a fast typist cannot give work or zoom by accident, and the footer says `opening <agent>…`.
This wait applies to `enter` on a row and to a click in the pane.
`esc`, `tab`, `shift+tab`, the arrows (`←` `→` too), any new mouse press, a dialog or a menu cancel the request instead, and it is dropped at once when nothing can open (the stream is blocked, or DuoHive is reconnecting).
The agent pane's own `enter` does not wait: with the terminal not ready it says `<agent> isn't ready yet`, and a second `enter` types; zoom cannot be pressed in that window (`z` is ignored), but a zoom by other means cancels it.
While typing, a click inside the pane keeps Typing, and a click elsewhere leaves Typing (as `ctrl+q`), then acts, so a click on another agent's row leaves Typing and selects that agent, and `↑` `↓` then move the selection.
`tab`, `shift+tab`, the arrow keys and a click on a row never start Typing, and a key pressed while the button is held cancels the click.
The Worktrees list's `enter` (open in agent) goes to the agent in Selected mode.
**Clicks for the agent:** when the agent's CLI turns on mouse reporting, a left click on its live terminal also goes to it when the button is released, so its own buttons work (Claude Code's "Jump to bottom").
The click that starts Typing is sent too, so one click is enough.
A right-click is never sent, nor is a click while the pane is scrolled back, on the pane's border, or one whose press moved or resized the terminal (leaving a grown chat does).
Nor is a click pressed before the terminal shows, or one held while the terminal reconnects.
Zoomed, a click on the terminal still goes to the agent and does nothing else.

**Selecting text:** a drag in the agent pane selects text and the release copies it, zoomed and in Typing mode too.
Unless DuoHive selects only what is on screen (below), holding the pointer at the top or bottom edge of the conversation keeps scrolling, so the text can be longer than the screen.
A drag never starts Typing.

- **In Claude Code full-screen, unless it waits for you,** the drag goes to the CLI, from the cell pressed to the release, and the CLI highlights, scrolls, copies and says so in its own way.
  Only the state when the drag starts counts.
  A pointer outside the terminal counts as on its nearest cell.
  Whatever else happens while the button is held, the CLI always gets the release.
- **In OpenCode, and while a full-screen Claude Code waits for you,** DuoHive selects, and only what is on screen: a full-screen CLI leaves no scrollback.
  Why a drag never goes to OpenCode: [technical design §3.1](../design/technical-design.md#31-layers).
- **When DuoHive has no record of the CLI a session was started on,** as for an agent running since before DuoHive kept one, DuoHive selects as it does for OpenCode, until the agent is restarted.
- **Otherwise,** DuoHive selects in the scrollback snapshot (up to 2 000 lines), which the drag freezes, draws the selection reversed, and shows `copied N characters`.
  The release returns to the live terminal if the snapshot is at its bottom; if not, the pane stays scrolled.
- **Over SSH,** Claude Code would copy to the remote machine's clipboard, so DuoHive selects instead, and only what is on screen.

The mouse, wheel included, does nothing on the too-small screen.
While a dialog, a confirmation, Settings or Worktrees is open, the wheel does nothing; clicks there do what their key does (§5).
Right-click and drag come with §4.4.2.

```
┏━ auth-service · Claude · worktree retry-loop · TYPING ━━━━━━━━━━━━━━━┓
┃ ✓ go test ./... (14 passed)                                          ┃
┃ ✓ Ready for review · 3 files changed                                 ┃
┃                                                                      ┃
┃ ❯ also add a test for the third retry_                               ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 TYPING · every key goes to auth-service, ctrl+c too · ctrl+q stop typing
```

**Footer in Selected mode** fits what the pane shows:

- a running agent: `enter type · z zoom · PgUp/PgDn scroll · space give work`;
- a stopped or errored agent: `enter start · z zoom · space give work`;
- a team or role: `tab pane · esc back`.

**What the pane shows** depends on the selection:

- **A running agent:** its live terminal (§4.1).
- **Duo:** Duo's own live terminal. When Duo's CLI asks a question, Duo is waiting and joins Needs you; you answer here.
- **A pending approval card:** nothing is drawn over the pane; the card waits in Needs you until you open it (§4.6).

```
┌─ ⬢ Duo · OpenCode · your manager agent ──────────────────────────────────────────────────────────┐
│ opencode · ready                                                                                 │
│ ❯                                                                                                │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
┌─ ⬢ Duo · ● working ──────────────────────────────────────────────────────────────────────────────┐
│ 10:15 Duo   squad-1 has been quiet 12m. Proposed: stop it.                                       │
│             → approved: stop squad-1                                 10:16                       │
│ 10:21 Duo   PAY-88 splits into 3 subtasks. No Frontend agent in Payments yet.                    │
│             → give work pay-qa "PAY-88c QA: retry cases"                started                  │
│ ❯ _                                                                                              │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- **A Claude agent waiting on its folder-trust dialog** (a new worktree path): its live terminal, with the pane's bottom edge saying how to answer.
  `No, exit` is highlighted, so `enter` alone ends the agent.
  The hint clears when the agent's state changes; narrow panes get `To trust: ↓ then enter · enter alone exits`.

```
┌─ billing-api · Claude · worktree retry-loop ──────────────────────────────────────┐
│  Quick safety check: Is this a project you created or one you trust?              │
│                                                                                   │
│  ❯ No, exit                                                                       │
│    Yes, I trust this folder                                                       │
│                                                                                   │
│  Enter to confirm · Esc to cancel                                                 │
└─ Claude asks to trust this folder · choose Yes (↓ then enter) · enter alone exits ┘
```

- **A team or role:** a summary of its agents, defaults and prompt. Its title is `▣ <team>`, `◇ <role> · in <team>` or, for a role directly under Duo, `◇ <role>`.

```
┌─ ◇ Backend · in Payments ────────────────────────────────┐
│ 2 agents · ● 1 working · ◆ 1 waiting                     │
│ Defaults  CLI Claude Code · model inherit: sonnet        │
│           worktrees inherit: off                         │
│ Prompt    API URLs use hyphens. Run make test bef…       │
│                                                          │
│ space give work to this role · e edit                    │
└──────────────────────────────────────────────────────────┘
```

When `Defaults` doesn't fit on one line, `model` goes on its own line under `CLI`, with the same indent as `worktrees`. A value that still doesn't fit is cut with `…`.

**A stopped agent:**

```
┌─ pay-qa · Claude · ~/code/pay-qa ────────────────────────┐
│                                                          │
│   ○ stopped · enter to start · space to give work        │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

- **An empty org:**

```
┌──────────────────────────────────────────────────────────┐
│                                                          │
│   Your org is empty · n to add a team, role or agent,    │
│   or ask Duo to set one up                               │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

- **At start-up,** while DuoHive reattaches to running agents:

```
┌──────────────────────────────────────────────────────────┐
│                                                          │
│   Reconnecting to 6 agents…                              │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

- **After a restart,** while DuoHive resumes the agents that were working, waiting or starting (PRD *Pick up where you left off*): the same box, `Resuming 6 agents… 3 done`, counting up; it goes when the last one is resumed or refused.
  The org pane is already drawn behind it, each agent `stopped` until its turn comes, then `starting`, then at rest.

#### 4.1.3 Needs you

- **Holds:** every waiting, quiet and errored agent, and every pending approval card (`◆ Duo  approval  1m  Add pay-web`, §4.6) and review card (`◆ Duo  review  1m  20 tasks`, §4.14).
- **Order:** oldest first, by time since entering the state.
- **Keys:** it is a `tab` stop; `↑↓` move.
  - `enter` on an agent row selects the agent and starts Typing in the agent pane; on a stopped or errored agent it starts or resumes it instead (§4.13), and focus stays in Needs you.
    A click on an agent row selects the agent, unfolds its team and role, and keeps focus in Needs you, so `↑` `↓` keep moving; it starts no Typing.
    A click elsewhere in the pane focuses it.
  - On a card row, `enter` or a click opens that card's dialog (§4.6). The selection does not change.

#### 4.1.4 Desktop alerts

- **When:** an agent becomes waiting, quiet or errored; an approval card is raised; an agent other than Duo finishes. Each kind can be turned off in Settings.
- **Content:** the title is "<agent> needs you" (or "<agent> finished"); the body is the last reply.
  A card's alert follows the `needs you` toggle; its title is "Duo needs you" and its body the card's summary.
- **Click:** selects the agent, where the system's notifier reports clicks (Linux `notify-send --action`). It doesn't raise the terminal window: neither notifier can name the window DuoHive runs in.
- **Once:** one alert per agent per state change.
- **Unavailable:** when the system has no notifier, the footer says "desktop alerts unavailable" once per session.

#### 4.1.5 The org tree

The org is a hierarchy, and the pane draws it as a tree you fold: one line per team, role and agent, indented, with no boxes and no connector lines.
Each team has a hue (§2.3) that finds it at a glance.
It is the only org layout, at every size (§3). auth-service is selected and Design is folded:

```
┌─ Org ──────────────────────────────────────────┐
│ ⬢ Duo  ◦ idle                       2 need you │
│ ▾ Payments ─────────────────────────── ● 1 ◆ 1 │
│   ▾ Backend                                    │
│▌   ● auth-service ✉1   2m  Running go test ./… │
│    ◆ billing-api       4m  Allow edit to api.… │
│   ▾ QA                                         │
│    ○ pay-qa         1d                         │
│ ▾ Platform ─────────────────────────────── ● 1 │
│   ▾ Infra                                      │
│    ✓ infra-1           1h  Deployed v2         │
│    ● infra-2           9m  Applying plan…      │
│ ▸ Design ───────────────────────────────── (2) │
└────────────────────────────────────────────────┘
```

- **Rows** (the inner width is the pane's width minus 4: 46 at 50 columns, 28 at 32; the cell inside the border is the padding of §3):
  - **Duo** is the first row: `⬢ Duo` in bold, its state (`◦ idle`: the glyph in its colour of §2.1, the short word in `fg.muted`; a `~` leads the glyph when the state is read from the screen) and, at the right edge, `<n> need you` in `fg.muted` (`1 needs you` for one, `nothing needs you` when `n` is zero; it is left out when the pane is too narrow to hold it after the name and the state), where `n` is the header's need-you count.
    Duo never shows `finished`.
    When Duo is errored the row reads `✕ errored` and a line under it carries the reason and the fix (`opencode not found (code 127) · e Edit org`), as an agent's problem line does (§4.12).
  - **A team** is `▾ Payments`, the name bold in its hue, then a **rule** `─` in the hue at 65%, then its roll-up at the right edge.
    The rule is the divider between teams: it costs no row, and the first team's sits right under Duo's row.
    A folded team is `▸ Design`; with nothing to roll up it shows its agent count in the roll-up's place, `(2)`.
  - **A role** inside a team is `▾ Backend`, indented 2, the name bold in the team's hue, with no rule and no roll-up (its team's covers it) while it is unfolded; folded (`▸ QA`) it shows its own roll-up, or its agent count `(1)`, at the right edge.
    A **role directly under Duo** is drawn like a team: at the left edge, with a rule and a roll-up, and its own hue.
  - **An agent** is indented to put its state glyph (with a `~` before it when the state is read from the screen) one cell right of its role's fold mark, then its name (cut in the middle with `…` when too long, §2.4), `✉n` when messages wait, the time in that state right-aligned in 4 cells (`2m`, `1h`, `1d`), and the last reply in `fg.muted` filling the rest of the row, without quotes and cut with `…`.
    The name and the `✉n` share a column as wide as the longest of them among the visible agents (at most 18 cells), so the times and replies line up.
    The reply is left out when the last-reply setting `v` is off (§4.11), always in the 32-column pane (§3), when fewer than 8 cells are left for it, when the agent has no reply, and when the agent has a problem.
  - **A problem** (an error, a missing directory, a failed worktree) or a notice (an untested CLI version) is a line under the agent's row, indented under its name, in `status.error` (`fg.muted` for a notice), wrapped at the pane's edge onto up to three lines with the last cut by `…` so the fix hint is kept (§4.12).
    It is there whether or not the agent is selected, so selecting never moves a row.
  - **A waiting task** (§4.5) is a line like a notice, after any other: `task waiting · space to try again`, or `2 tasks waiting · space to try again`.
    A folded team or role has it under its own row, as `task waiting for billing-api` or `2 tasks waiting`.
- **Time and reply columns.**
  With room for a reply (the setting on and at least 8 cells left after the time) the time sits right after the name column, which is shared by every visible agent, so rows without a reply keep it there too.
  Without room (the setting off, the 32-column pane, or a very long name column) the time moves to the right edge of the row.
- **A tall tree** scrolls: the wheel moves the list by 3 rows and the selection stays where it is; a selection made by key or click scrolls so its row and its problem lines are on screen.
  A click on a problem or notice line selects the agent above it.
- **Selection.** One row is selected at a time, and every level has the same single signal: a `▌` bar in the padding cell in the row's hue, a **wash** across the row (30% of the hue; Duo's row `manager` at 26%), the name in bold (white on `dark`, `fg` on `light`) and every other text on the row in `fg`: never the hue, `fg.muted` or a status colour, which would fall below 4.5:1 on the wash (§6).
  A selected row is still one line, so nothing below it moves.
- **Typing.** The row of the agent you are typing into (or Duo's) is **solid**: the hue as the background (on `dark`, the hue at 45% over `bg`, and `manager` at 30% for Duo, so white keeps 4.5:1) and **white** as the text, the `▌` and the state glyph in white too (the glyph's shape still says the state), and the agent pane takes the heavy border.
  It is the only solid row on the screen, so you can see where your keystrokes go.
- **Without colour:** the solid row is reverse video; the `▌` bar and the bold name always show. Under `auto` the washes are not painted (§2.3), leaving those.
- **Folding:** `enter` on a team or role folds and unfolds it.
  `←` folds an unfolded team or role, or moves to the parent from a folded one or from an agent (the parent of a team, or of a role directly under Duo, is Duo's row); `→` unfolds a folded one, or moves to the first child of an unfolded one.
  A click on a row's `▾` `▸` mark folds or unfolds it and selects the row; a click elsewhere on a row only selects it (§4.1.2, Clicks).
  A folded group still unfolds when a click or `enter` in Needs you selects one of its agents.
  Which groups are folded, and which row is selected, are saved as they change and come back on the next start (TD §5.7); a team, role or agent the org no longer has is ignored, and a gone selection falls back to Duo.
- **Needs you** (§4.1.3) shows glyph, name, word, time and reason at 50 columns, and glyph, name and time at 32.
  It takes a third of the pane's height at most (fewer rows when it has fewer items); beyond that a last row reads `… n more`, and the wheel over it moves the list.
  Names take 12 to 20 cells at 50 columns and 16 at 32.
- **Filter, drag and drop and the right-click menu** work on the rows as before (§4.1.1, §4.4.2).
- **No hover.** DuoHive does not follow the pointer (pointer motion is not read); the only mouse actions are clicks, drags and the wheel.

### 4.2 Zoomed agent

`z` on an agent: its terminal fills the screen, in the same place it runs in the main screen, and the footer still shows the Needs you count.
`z` or `esc` restores. `z` zooms an agent whatever its state; a stopped agent's zoomed pane shows its stopped line, and the footer reads `z restore · space give work`.
On a team or role, `z` does nothing and the footer says "z zooms an agent".

```
 DuoHive › auth-service (zoomed)                                                         z restore 
┏━ auth-service · Claude · worktree retry-loop ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ (full-screen live terminal of the agent)                                                         ┃
┃                                                                                                  ┃
┃ ✓ go test ./... (14 passed)                                                                      ┃
┃ ✓ Ready for review · 3 files changed                                                             ┃
┃                                                                                                  ┃
┃ ❯                                                                                                ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 enter type · z restore · PgUp/PgDn scroll · ◆ 2 need you (squad-3, billing-api)
```

### 4.3 First-run setup

Three steps, shown once, when no org exists. Every field has a sensible default; `enter` on the last field moves to Next. `esc` on step 1 asks whether to quit; on later steps it goes back.

**Step 1: you and Duo.** DuoHive lists the supported CLIs it found (Claude Code and OpenCode in v1) and their versions. A CLI that isn't installed has its radio disabled, `(-)`.

```
┌─ Welcome to DuoHive · step 1 of 3 ───────────────────────────────────┐
│                                                                      │
│  DuoHive runs your AI coding agents as a team.                       │
│  Duo, your manager agent, helps you steer it.                        │
│                                                                      │
│▌ Your name     [Duong                       ]                        │
│  Duo runs on   (•) Claude Code   (-) OpenCode                        │
│  found: claude 2.1.0 · opencode not found                            │
│                                                                      │
│  enter next · esc quit (asks first)       [ Next → ]   [ Quit ]      │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

**No CLI at all:** a blocking screen, like the tmux one (§4.12).

**Blank** has no form on step 3: the step shows `You and Duo only. Add teams, roles and agents later with n.`, and its first control is `Create org` (there are no fields, so `enter` creates the org rather than going back).

**What Create org writes:** `[org] cli` is Duo's CLI from step 1 and no other org default; `[duo]` is `Duo` on the same CLI.
The template's CLI, directory and worktree choices go on the teams or the Generalist role it creates (TD §7).
The app starts its agents only after Create org.

**Replace mode** (Settings → Org → `New org from template…`): the same steps 2 and 3, titled `step 1 of 2` and `step 2 of 2`, with no step 1 (you and Duo are kept).
`[ Quit ]` reads `[ Cancel ]`; `[ ← Back ]` is hidden on the template step and returns from the form to the template step; `esc` does what Back does, and from the template step cancels back to Settings.
`Create org` opens `Replace your org?` (§4.8) instead of writing at once.
If an agent can't be stopped, nothing is written and a banner says `<agent> would not stop · org not replaced`.

**Step 3 errors** (shown under the field, `Create org` disabled until fixed): Agent Squad's directory missing, or not a git repo while worktrees are on (the radio is disabled with the reason, as in §4.4.1);
the same for each of Product Team's three directories;
a squad size outside 1–100; a duplicate team name or agent name;
Engineering Org with no non-empty row (`add at least one team`);
a directory that doesn't exist, on that row.
A failed write shows `couldn't write org.toml · <reason>` and keeps the dialog open.

```
┌─ DuoHive needs an agent CLI ─────────────────────────────────────────┐
│                                                                      │
│  Neither Claude Code nor OpenCode was found on your PATH.            │
│                                                                      │
│    Claude Code  claude.ai/code                                       │
│    OpenCode     opencode.ai                                          │
│                                                                      │
│  Install at least one, then run duohive again.                       │
│                                                  [ q Quit ]          │
└──────────────────────────────────────────────────────────────────────┘
```

**Step 2: choose a template.** The preview updates as you move.

```
┌─ Choose a starting org · step 2 of 3 ────────────────────────────────┐
│                                                                      │
│▌Agent Squad      a Generalist role; any free agent takes a task      │
│ Product Team     Backend · Frontend · QA, one agent each             │
│ Engineering Org  several teams, each Backend + QA                    │
│ Blank            just you and Duo; build it yourself                 │
│                                                                      │
│  ┄ Preview ┄                                                         │
│  ⬢ Duo                                                               │
│  └─ ◇ Generalist                                                     │
│     ├─ squad-1                                                       │
│     ├─ squad-2                                                       │
│     └─ squad-3                                                       │
│  ↑↓ choose · enter · esc     [ ← Back ]   [ Next → ]   [ Quit ]      │
└──────────────────────────────────────────────────────────────────────┘
```

**Step 3: fill in the template.** It asks only what the template needs.

Agent Squad (worktrees default to on; 1–100 agents):

```
┌─ Set up Agent Squad · step 3 of 3 ───────────────────────────────────┐
│                                                                      │
│▌ Agents        [3                           ]                        │
│  Directory     [~/code/app                  ] ✓ git repo             │
│  CLI           (•) Claude Code   (-) OpenCode                        │
│  Worktrees     [x] own worktree per task                             │
│  ┌─ Role prompt ──────────────────────────────────────────────────┐  │
│  │ You are a careful engineer. Keep changes small, and run the    │  │
│  │ tests before you say you are done.                             │  │
│  │                                                                │  │
│  └─────────────────────────────────────────────────── 18 words ───┘  │
│                                                                      │
│  You can change all of this later.                                   │
│  tab · enter · esc       [ ← Back ]   [ Create org ]   [ Quit ]      │
└──────────────────────────────────────────────────────────────────────┘
```

This step is as wide as a form (§4.4.1); the other steps stay at 72 columns.
The Role prompt is the text box of the forms (§4.4.3), with the same keys; `ctrl+s` in it does what `Create org` does, and `esc` goes back a step and keeps the text.
With it focused the hint says `enter new line · tab`.
A focused field too long for its box scrolls to keep the cursor in view; an unfocused one shows the text's start. A squad size outside 1–100 shows `✕ agents must be 1–100` after the field.

Product Team:

```
┌─ Set up Product Team · step 3 of 3 ──────────────────────────────────┐
│                                                                      │
│▌ Team name     [Product                     ]                        │
│  CLI           (•) Claude Code   (-) OpenCode                        │
│  Backend dir   [~/code/app                  ] ✓ git repo             │
│  Frontend dir  [                            ] ✕ required             │
│  QA dir        [                            ] ✕ required             │
│  Worktrees     [ ] own worktree per task                             │
│                                                                      │
│  Each role gets one agent and a starter prompt you can edit.         │
│  tab · enter · esc       [ ← Back ]   [ Create org ]   [ Quit ]      │
└──────────────────────────────────────────────────────────────────────┘
```

Engineering Org (one "team name + repo" row per team):

```
┌─ Set up Engineering Org · step 3 of 3 ───────────────────────────────┐
│                                                                      │
│▌ CLI           (•) Claude Code   (-) OpenCode                        │
│  name                 repo                                           │
│  [Payments          ] [~/code/app              ] ✓ git repo          │
│  [Web               ] [~/code/plain            ] ✓ found             │
│    [ + Add team ]  empty rows are ignored                            │
│  Worktrees     [ ] own worktree per task                             │
│                                                                      │
│  Each team gets Backend and QA roles with one agent each.            │
│  tab · enter · esc       [ ← Back ]   [ Create org ]   [ Quit ]      │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

Starting with no teams, the form shows one row; `+ Add team` appends another, and a row with both fields empty is ignored (so is its error).

### 4.4 Org editing

#### 4.4.1 Forms

Opened with `n` (new) or `e` (edit), or from the right-click menu.

- **Inherited values:** shown as `inherit: <value>` in `fg.muted`; typing overrides them, and clearing a field restores inheritance.
- **Stacked prompts:** the prompts this agent stacks under are shown read-only above its own prompt, one line per level; empty levels show "(none)".
- **Moving:** `tab` / `shift+tab` and `↑` / `↓` move to the next and previous field, then `Save`, then `Cancel` (read-only fields are skipped).
  On the `Save` / `Cancel` row `←` and `→` move between the two.
  In a text field `←` / `→` move the cursor and in a select they change its value, so they never leave the field; inside an open list `↑↓` move in it.
  The same keys move between the buttons of a confirmation and of a card (§4.6).
- **Prompts:** the prompt of the org, a team, a role or an agent is a text box inside its form (§4.4.3): `tab`, `↑↓` or a click puts the cursor in it, and typing and pasting work at once.
- **Width:** a form is as wide as the terminal less 4 columns, up to 120.
  The org, team, role and agent forms, Give work (§4.5) and the Agent Squad step of first-run setup (§4.3) share this rule; the drawings show narrower forms.
  The width depends only on the terminal, so it never changes while you type, and it follows a resize at once.
  The extra width goes to the prompt's box and to `Directory` and `Flags`; the other fields keep their size and place.
  The `New` list, confirmations, cards (§4.6) and Settings keep their own fixed widths.
- **Small windows:** a form taller than the screen scrolls so that the focused field shows; its `Save` / `Cancel` row always shows.
  While you write a prompt its box keeps at least 10 rows of text, so in a small window the fields above it scroll out of view, and come back when you leave it.
- **Cancel:** `esc` and `Cancel` close the form at once, unless the prompt or what it is used as has changed.
  Then the form asks `Discard your changes?  y discard · n keep editing` in place of its buttons; `esc` keeps editing too, and other keys do nothing until it is answered.
- **Validation:** checked as you type, with an error line under the field. `Save` stays disabled until the form is valid.
- **Flags:** error under Flags: `--dangerously-skip-permissions is never allowed` (or the `--allow-…` twin); the form can't be saved.
- **Renaming:** only while the agent is stopped and has no worktrees; otherwise the name field is read-only with the reason under it.
- **Selects:** every setting picked from a list (CLI, Model, Effort, Worktrees, `Use as`, `Colour`, Duo's `Runs on`) is the same control, `[ value ▾ ]`, with the same keys (below).
- **Colour:** the team form, and the form of a role directly under Duo, has a `Colour` row: a select of the eight hue names (§2.3), each drawn in its own hue, in the field and in its list.
  A new team or top-level role starts on the next colour no sibling uses.
  A role inside a team has no `Colour` row: it takes its team's.
  Changing it takes effect when the form is saved, and the Org pane redraws.
- **Running agents:** edits are saved now and apply on the agent's next start; a session goal applies at once (below).

```
┌─ Edit agent · Payments › Backend › billing-api ──────────────────────────────┐
│                                                                              │
│  Name        [ billing-api_________ ]                                        │
│              rename only while stopped with no worktrees                     │
│  CLI         [ inherit: Claude Code ▾ ]                                      │
│  Directory   [ ~/code/billing______________ ]  ✓ git repo                    │
│  Model       [ inherit: sonnet ▾ ]          Effort  [ inherit: high ▾ ]      │
│  Flags       [ ______________________________ ]                              │
│  Worktrees   [ inherit: off ▾ ]                                              │
│                                                                              │
│  Prompt  (stacks under: Org › Payments › Backend)                            │
│  ┊ Org       Ask before you delete anything.                                 │
│  ┊ Payments  (none)                                                          │
│  ┊ Backend   API URLs use hyphens. Run make test before done.                │
│  Use as      [ prompt ▾ ]                                                    │
│  ┌─ Own prompt ───────────────────────────────────────────────────────────┐  │
│  │ Owns the billing service; invoices and retries.                        │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └──────────────────────────────────────────────────────────── 7 words ───┘  │
│                                                                              │
│  billing-api is running: changes apply on next start                         │
│  tab next field · ctrl+s save · esc cancel       [ Save ]  [ Cancel ]        │
└──────────────────────────────────────────────────────────────────────────────┘
```

**Session goal.** The agent form has a select over its prompt, `Use as`: `prompt`, the default, or `session goal`; no other form has it.

```
│  Prompt  (stacks under: Org › Payments › Backend)                            │
│  ┊ Org       Ask before you delete anything.                                 │
│  ┊ Payments  One repo; make test must pass before every commit.              │
│  ┊ Backend   You are the backend engineer. Write the test first.             │
│  Use as      [ session goal ▾ ]                                              │
│              say when it is done, and a limit: "or stop after 20 turns"      │
│  ┌─ Session goal ─────────────────────────────────────────────────────────┐  │
│  │ Failed payments retry up to 3 times. Done when the retry tests and     │  │
│  │ make test pass, or stop after 20 turns.                                │  │
│  └─────────────────────────────────────────────────────────── 21 words ───┘  │
│                                                                              │
│  billing-api is working: saving stops its turn and sets this goal            │
│  tab next field · ctrl+s save · esc cancel       [ Save ]  [ Cancel ]        │
```

- **Choosing:** the box's title changes at once between `Own prompt` and `Session goal`; its text stays.
  The hint under the select shows only for `session goal`.
- **The stacked prompts above** are the agent's instructions; the goal is not added to them.
- **What saving does** is said on the line above the buttons when the goal is new, changed or cleared:

| The agent is | Line |
|---|---|
| stopped, errored | `<agent> starts on this goal at its next start` |
| finished, idle | `<agent> is idle: saving starts it on this goal` (`finished` when finished) |
| starting | `<agent> is starting: this goal is set when it is ready` |
| working | `<agent> is working: saving stops its turn and sets this goal` |
| waiting | `<agent> is waiting on you: this goal is set after you answer` |
| running, and the goal was turned off or emptied | `saving clears <agent>'s goal` |

  When a running agent's other fields changed too, `other changes apply on next start` follows on its own line.
- **Errors under the box:** `a goal has at most 4000 characters (<n>)`, and `"<word>" is a /goal command, not a goal` for a text that is only `clear`, `stop`, `off`, `reset`, `none`, `cancel`, `pause` or `resume`.
- **While a goal is active** the agent shows `●` working, also between turns; the CLI shows the goal in its own pane.
- **Row notes** (the line under the agent's row, §4.1.5): `goal waits for your answer`, `goal ended · <reason>` when the CLI gave up on it, and `couldn't set the goal · <reason>`. A goal that is met leaves no note: the agent is `✓` finished.
- **On a card** (§4.6) the use is one more field: `+ session goal: on`, or `~ session goal: off → on`.

**Selects.** `enter` or a click opens the list under the field, on the value it has.

```
  Colour   [ slate ▴ ]
           ┌────────────────────────────┐
           │ teal                       │
           │ violet                     │
           │▌slate                      │
           │ orchid                     │
           │ rose                       │
           │ moss                       │
           │ ice                        │
           │ clay                       │
           └────────────────────────────┘
           ↑↓ · enter choose · esc close
```

| Key | Closed | List open |
|---|---|---|
| `←` `→` | the previous or next value, round the list | (Model and Effort) move in the typed text |
| `enter`, click | opens the list | takes the highlighted or clicked row |
| `↑` `↓` | the previous or next field | move the highlight |
| `esc` | cancels the form | closes the list, the value unchanged |
| `tab` | the next field | the next field, without taking the highlighted row |

- **Hints:** with a select focused the form's hint is `←→ change · enter list · ctrl+s save`; an open list has its own under it.
- **Length:** a fixed list shows all its rows where the screen has room; the Model and Effort lists show at most 6.
- **The highlighted row** has `▌` and the selection's background; in the `Colour` list its `▌` is in the row's hue.

**Model and Effort** are selects that also take a typed name.

```
  Model    [ son___________________ ▴ ]
           ┌────────────────────────────────────┐
           │ inherit: sonnet                    │
           │▌sonnet                             │
           │ use "son" as typed                 │
           └────────────────────────────────────┘
           type to filter · ↑↓ · enter choose · esc close
```

- **Typing** opens the list and starts a new name; `backspace` edits the one that is there, and a paste replaces it.
  The list then shows only the names holding the typed text, with the highlight on that very name, or else on the first match.
  `tab` and `ctrl+s` keep the text as typed.
  A longer list scrolls (a `… N more` line).
  The first row is `inherit: <value>`; the last is `use "<typed>" as typed`, which sets a model that isn't listed (Claude Code's other models are typed, TD §5.2).
- **Which list:** the CLI the form resolves to, including an inherited one (a role under a team on OpenCode lists OpenCode's models).
- **Not installed:** a CLI that isn't installed reports `✕ couldn't list <cli>'s models`, so its fields stop saying `loading models…`.
- **Loading, empty and failed:** while loading the field reads `loading models…` and typing still works; an empty or failed list shows only the `inherit` and `use "<typed>" as typed` rows, and a failure adds the `✕ couldn't list <cli>'s models · type a name or keep inherit` line.
- **Effort:** the same popup, listing the chosen model's variants (OpenCode, when the CLI lists them; OpenCode 2.1.1 doesn't, so its Effort takes typed text) or the `--effort` choices (Claude Code).
  On OpenCode with a model of `inherit`, the list is the inherited model's variants when that model is known; when none is (no model set anywhere up the tree), effort is disabled with `OpenCode sets effort per model · choose a model`.
  Changing the model clears an effort the new model doesn't offer.
- **Role form agent naming:** the New role form's `Agents` field names agents `<team>-<role>-N` (above); first-run templates use their own names.

**Directory suggestions.**
Every Directory field (agent and role forms, first-run step 3 including Product Team's three directories and Engineering Org's repo column) opens a popup under it while you type a path that starts with `~` or `/`; a relative path gets none.

```
  Directory   [ ~/code/bi___________ ]  ✗ missing
              ┌──────────────────────────────┐
              │▌~/code/billing-api   git     │
              │ ~/code/billing-docs          │
              └──────────────────────────────┘
              ↑↓ · enter pick · tab into · esc close
```

- **List:** the folders inside the typed path's parent whose names start with the typed last segment, ignoring case, sorted by name; folders only, `git` in `fg.muted` after a git repo's name.
  At most 6 rows, then `… N more`.
  Hidden folders (`.name`) are listed only once the segment starts with `.`.
  No match, an unreadable folder or a missing parent: no popup and no error (the `✓` / `✕` note after the field is unchanged).
- **Keys:** the first row is highlighted.
  `↑↓` move the highlight. `enter` **picks** the highlighted folder: the path becomes `<parent>/<folder>` with no `/` after it, the popup closes, and it stays closed until the text changes again; type `/` to list what is inside (typing is how you go deeper).
  `tab` goes **into** it: the path becomes `<folder>/` and the popup lists that folder's subfolders, so you can go down a level at a time.
  `esc` closes the popup and keeps the text (the form's `esc` cancels only when no popup is open).
  With the popup closed, `tab` and `enter` move to the next field as in any text field, and `↑↓` as well.
  A click on a row picks it, as `enter` does.
- **Opens** only when the text changes (a typed key, a paste, backspace), never on focus alone; it closes when the field loses focus.

**Form errors:** a duplicate name; worktrees on a directory that isn't a git repo (`←` `→` skip `on`, its row in the list says `needs a git repo` and can't be chosen, and the reason is under the field); the model list failing (while it loads, the field shows "loading models…").

```
┌─ New agent · Payments › Backend ─────────────────────────────────────────────┐
│                                                                              │
│  Name        [ auth-service________ ]                                        │
│              ✕ an agent named auth-service already exists                    │
│  CLI         [ inherit: Claude Code ▾ ]                                      │
│  Directory   [ ~/notes_____________________ ]  ✓ found                       │
│  Worktrees   [ inherit: off ▾ ]                                              │
│              new worktree needs a git repo; ~/notes isn't one                │
│  Model       [ inherit: sonnet ▾ ]                                           │
│              ✕ couldn't list claude's models · type a name or keep inherit   │
│                                                                              │
│  fix 1 error to save                             [ Save ]  [ Cancel ]        │
└──────────────────────────────────────────────────────────────────────────────┘
```

```
┌─ New team ───────────────────────────────────────────────────────────────────┐
│                                                                              │
│  Name         [ Growth______________ ]                                       │
│  Colour       [ slate ▾ ]                                                    │
│  Defaults for its roles and agents (empty = inherit from the org)            │
│    CLI        [ inherit: Claude Code ▾ ]                                     │
│    Directory  [ ~/code/growth_______________ ]                               │
│    Worktrees  [ inherit: off ▾ ]                                             │
│  ┌─ Team prompt ──────────────────────────────────────────────────────────┐  │
│  │ Growth experiments. Ask before you ship.                               │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └──────────────────────────────────────────────────────────── 6 words ───┘  │
│                                                                              │
│  tab next field · ctrl+s save · esc cancel     [ Create ]  [ Cancel ]        │
└──────────────────────────────────────────────────────────────────────────────┘
```

The team form (and the form of a role directly under Duo) has the `Colour` row.

```
┌─ New role · in Payments ─────────────────────────────────────────────────────┐
│                                                                              │
│  Name         [ Frontend____________ ]                                       │
│  Defaults for its agents (empty = inherit from Payments)                     │
│    CLI        [ inherit: Claude Code ▾ ]                                     │
│    Directory  [ ~/code/web_______________ ]  ✓ git repo                      │
│    Worktrees  [ inherit: off ▾ ]                                             │
│  ┌─ Role prompt ──────────────────────────────────────────────────────────┐  │
│  │ You build React UI. Follow the design system.                          │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └──────────────────────────────────────────────────────────── 8 words ───┘  │
│  Agents       [ 1 ] create this many now (payments-frontend-1 …)             │
│                                                                              │
│  tab next field · ctrl+s save · esc cancel     [ Create ]  [ Cancel ]        │
└──────────────────────────────────────────────────────────────────────────────┘
```

**Edit org:** `e` on the Duo row.
It edits `org.toml`'s org-level defaults and Duo's name and CLI.
Changing Duo's CLI restarts Duo after a confirmation.
Duo's name follows the agent-name rules (ASCII letters, digits, `-` and `_`, 1 to 40 characters, not an existing agent's name), checked as you type, and it changes only while Duo is stopped, as any agent's does (*Renaming*, above; the field is read-only with the reason otherwise).

```
┌─ Edit org · saved to org.toml ───────────────────────────────────────────────┐
│                                                                              │
│  Duo                                                                         │
│    Name        [ Duo_________________ ]                                      │
│    Runs on     [ OpenCode ▾ ]   changing it restarts Duo (asks first)        │
│  Defaults for every agent                                                    │
│    CLI         [ Claude Code ▾ ]   Model [ sonnet ▾ ]   Effort [ high ▾ ]    │
│    Worktrees   [ off ▾ ]                                                     │
│  ┌─ Org prompt ───────────────────────────────────────────────────────────┐  │
│  │ Ask before you delete anything.                                        │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └──────────────────────────────────────────────────────────── 5 words ───┘  │
│                                                                              │
│  tab next field · ctrl+s save · esc cancel       [ Save ]  [ Cancel ]        │
└──────────────────────────────────────────────────────────────────────────────┘
```

#### 4.4.2 New, move, delete

- **`n`** opens a chooser of what can be created at the selection: on Duo, a team or a role; on a team, a role in it or a team next to it; on a role or an agent, an agent in that role.

```
┌─ New · Payments selected ────────────┐
│▌ Role in Payments                    │
│  Team next to Payments               │
│  Agent: select a role first          │
│                                      │
│ ↑↓ choose · enter open form · esc    │
└──────────────────────────────────────┘
```

- **Right-click** opens the node's menu (placed at the pointer, moved in to stay on screen; `esc`, a click elsewhere or an action closes it), listing every action with its key.
  Disabled actions show the reason (for example "Delete · stop it first").
  Duo's menu has Edit org; team and role menus have Give work (roles only), New here, Edit, Move to and Delete.

```
┌─ pay-qa ───────────────┐
│ Give work      space   │
│ Start          s       │
│ Edit           e       │
│ New here…      n       │
│ Move to…       m       │
│ Delete         d       │
│ Zoom           z       │
│ Worktrees      w       │
│ Hide reply     v       │
└────────────────────────┘
```

- **The `v` row** reads `Hide reply`, or `Show reply` while the reply is hidden.
- **`m`** opens "Move to…", listing valid targets. When the move changes inherited values, the picker lists them before you confirm.

```
┌─ Move pay-qa to… ────────────────────────────────────────┐
│                                                          │
│  Payments › Backend                                      │
│  Payments › QA          current                          │
│▌ Generalist                                              │
│                                                          │
│  Moving changes what pay-qa inherits:                    │
│    worktrees   off → on                                  │
│    role prompt QA → Generalist                           │
│                                                          │
│  ↑↓ choose · enter move · esc cancel                     │
└──────────────────────────────────────────────────────────┘
```

- **Nothing to move to:** when there is no valid target, `m` and the menu row are disabled with `no other place to move <name>`.
- **Collisions:** agent and team names are unique across the org and sibling roles are unique within a team, so a move can't repeat them; a role moved under a team that already has a role of that name is refused with `<team> already has a role <role>`.
- **On a team,** Move to… lists its positions among the teams (`before <team>` for each other team, and `at the end`); teams don't nest.
- **A role's colour on a move:** a role moved into a team loses its own `color` (it takes the team's); a role moved out to the top level takes the next free colour among the siblings (§2.3).
- **Drag and drop:** valid targets are highlighted while dragging (a `▹` in `fg` in the first cell of the target row, which is also filled with the `selection` colour).
  An invalid drop (an agent onto a team, a team onto a role) is refused with the reason in the footer.
  A drop that changes inherited values opens the same list as "Move to…" for confirmation.
- **`d`** deletes. It is disabled on any agent that isn't stopped, with the reason in the footer.
  Deleting a role or team lists every agent it removes, and is disabled while any of them is running (§4.8).

#### 4.4.3 Prompt editor

One **text box** is used wherever a prompt or a task is written: in the forms (§4.4.1), in Give work (§4.5) and for the Role prompt of first-run setup (§4.3).
It is part of the form it is in; nothing opens over the form.

```
┌─ Edit agent · Payments › Backend › billing-api ──────────────────────────────┐
│  Name        [ billing-api_________ ]                                        │
│  CLI         [ inherit: Claude Code ▾ ]                                      │
│  Directory   [ ~/code/billing______________ ]  ✓ git repo                    │
│  Worktrees   [ inherit: off ▾ ]                                              │
│                                                                              │
│  Prompt  (stacks under: Org › Payments › Backend)                            │
│  ┊ Backend   API URLs use hyphens. Run make test before done.                │
│ ▌┌─ Own prompt ───────────────────────────────────────────────────────────┐  │
│  │ Owns the billing service; invoices and retries.                        │  │
│  │ Run make test before you say you are done.                             │  │
│  │ █                                                                      │  │
│  └───────────────────────────────────────────── line 3 of 3 · 16 words ───┘  │
│                                                                              │
│  enter new line · tab next field · ctrl+s save   [ Save ]  [ Cancel ]        │
└──────────────────────────────────────────────────────────────────────────────┘
```

(Shortened: the form's other fields are in §4.4.1.)

- **Title:** what the text is: `Own prompt` (`Session goal` when it is used as one, §4.4.1), `Role prompt`, `Team prompt`, `Org prompt` or `Task`.
- **Width:** the text wraps at the box's width, at word boundaries; a word wider than the box breaks at its edge.
  The box follows the form, whose width follows the terminal (§4.4.1), and resizing keeps the cursor at the same place in the text.
  Wrapping is display only: the text holds only the line breaks you typed.
- **Height:** the box is at least 3 rows and grows with the text until its form fills the screen; then the text scrolls to keep the cursor in view.
- **Counter:** with the cursor in the box its bottom border says `line <n> of <total> · <n> words`, counting lines as shown, wrapped ones included.
  With focus elsewhere the box shows the text from its start, and the border says `<n> words`, or `… +<n> lines · <n> words` when there is more; an empty box says nothing.
  A word is anything between spaces or line breaks.
- **Keys:**

| Key | Does |
|---|---|
| `enter`, or the new-line key (`shift+enter`, §4.10) | New line |
| `←` `→` `↑` `↓` | Move the cursor; `↑` `↓` keep the column where they can. `↑` on the first line goes to the field above, if there is one, and `↓` on the last line to the field below |
| `Home` / `End` | Start / end of the line, as shown |
| `alt+←` / `alt+→` (or `ctrl`, or `alt+b` / `alt+f`) | Previous / next word |
| `PgUp` / `PgDn` | One box of text |
| `tab` / `shift+tab` | Next / previous field |
| `ctrl+s` | Save the form, give the work, or create the org |
| `esc` | Cancel the form or the dialog; it asks first when written text would be lost |

- **Mouse:** a click puts the cursor there from any field, and the wheel scrolls the text while the cursor is in it (the cursor stays in view).
- **Pasting** keeps line breaks; a tab becomes a space.

### 4.5 Give work

`space` on an agent or a role.
The dialog looks and works like a form (§4.4.1): the task is the same text box as a prompt (§4.4.3), `tab` moves on to the rows under it and to the buttons, and `ctrl+s` or `Give work` gives the work.
`enter` adds a line in the task, moves on from the other rows, and presses the focused button.
The rows under the task always show.
`Give work` is disabled while the task is empty.
`esc` and `Cancel` close the dialog at once when the task is empty or already sent; otherwise they ask before dropping it, as a form does (`esc` on a waiting task keeps it, below).
`space` on a team or on Duo does nothing, and the footer says "space gives work to an agent or a role".

What happens depends on the agent's state:

| State | Give work |
|---|---|
| stopped, errored | Starts a fresh session with the task. "Run" picks the agent's directory or a new worktree, pre-set from the agent's default |
| finished, idle | The task is typed in as the next turn of the existing session, which keeps its context. It runs where the session already runs |
| working, waiting | Refused. The dialog offers "Send as message instead"; the message is typed in when the agent is at rest |

**Delivery is confirmed.** A task typed into a finished or idle agent counts as taken only once the agent leaves rest (a busy hook, or a busy screen read). Until then, at most 5 s:

- a further Give work to that agent is refused with "<agent> is still taking the last task";
- if no sign comes, the footer says "<agent> didn't take the task: no sign it started" and Give work opens again with the task filled in (`ctrl+s to try again`).
  When a dialog or typing is already open, the footer says "· space to try again" instead, and the task waits;
- when its terminal shows a permission prompt or a question, DuoHive types nothing more and the task waits at once, with "<agent> has a question open" as the reason.
  Give work stays closed, since it would cover the agent you must answer.

**A waiting task** shows as a line under its agent's row (§4.1.5) until it is taken back.
`space` on the agent opens its oldest in Give work, and when Give work closes, the footer names the next one.
There `esc` puts the task back with your edits (`esc keep for later`), so you can still go and answer; `Cancel` asks before dropping it, as above.
A waiting task that is refused again waits again or opens again, by the same rules.
Waiting tasks are not saved: quitting loses them.

**A stopped agent** starts a fresh session with the task:

```
┌─ Give work · pay-qa · ○ stopped ─────────────────────────────────────────────┐
│ ▌┌─ Task ─────────────────────────────────────────────────────────────────┐  │
│  │ Add retry cases for PAY-88.                                            │  │
│  │ AC: 3 tries, jitter, no double charge.                                 │  │
│  │                                                                        │  │
│  └───────────────────────────────────────────── line 2 of 2 · 12 words ───┘  │
│  Run   ( ) new worktree   (•) ~/code/pay-qa       agent default: directory   │
│  enter new line · tab next field · ctrl+s give    [ Give work ]  [ Cancel ]  │
└──────────────────────────────────────────────────────────────────────────────┘
```

**A finished or idle agent:**

```
┌─ Give work · squad-2 · ✓ finished ───────────────────────────────────────────┐
│ ▌┌─ Task ─────────────────────────────────────────────────────────────────┐  │
│  │ Now make the date test run in UTC as well.                             │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └───────────────────────────────────────────── line 1 of 1 · 10 words ───┘  │
│  Run   in worktree flaky-date, as the next turn of squad-2's session         │
│  enter new line · tab next field · ctrl+s give    [ Give work ]  [ Cancel ]  │
└──────────────────────────────────────────────────────────────────────────────┘
```

**A busy agent:** the button sends the task as a message, and the hint, which has no room beside it, is in the footer.

```
┌─ Give work · auth-service · ● working ───────────────────────────────────────┐
│ ▌┌─ Task ─────────────────────────────────────────────────────────────────┐  │
│  │ Also cover the timeout path.                                           │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └────────────────────────────────────────────── line 1 of 1 · 5 words ───┘  │
│  auth-service is working. Give work when it is at rest, or send this as a    │
│  message: it is typed in when auth-service is at rest.                       │
│                                     [ Send as message instead ]  [ Cancel ]  │
└──────────────────────────────────────────────────────────────────────────────┘
```

**A role:** a free agent (stopped, finished or idle, and not still taking a task or getting a worktree ready) takes the task; the dialog shows which one, and `↑↓` in "Goes to" picks another (`tab` or a click moves there; until then the row says `tab to pick another`).

```
┌─ Give work · role Generalist (1 of 3 free) ──────────────────────────────────┐
│ ▌┌─ Task ─────────────────────────────────────────────────────────────────┐  │
│  │ Fix the flaky date test in billing/time_test.go                        │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └────────────────────────────────────────────── line 1 of 1 · 7 words ───┘  │
│  Goes to  squad-2 (finished 3m)                        tab to pick another   │
│  Run      in ~/code/my-app, as the next turn of squad-2's session            │
│  enter new line · tab next field · ctrl+s give    [ Give work ]  [ Cancel ]  │
└──────────────────────────────────────────────────────────────────────────────┘
```

The Run row follows the picked agent: radios, preset from its default, for a stopped or errored pick; the next-turn line for a finished or idle one.

**A role with no free agent:** the button proposes a new agent.
DuoHive raises an approval card from Duo that holds the task, even while Duo is stopped or busy; approving it creates the agent and gives it the task.

```
┌─ Give work · role Payments › Backend (0 of 2 free) ──────────────────────────┐
│ ▌┌─ Task ─────────────────────────────────────────────────────────────────┐  │
│  │ Add an idempotency key to POST /payments.                              │  │
│  │                                                                        │  │
│  │                                                                        │  │
│  └────────────────────────────────────────────── line 1 of 1 · 7 words ───┘  │
│  Goes to  No free agent · ctrl+s proposes one                                │
│           (the approval card holds the task)                                 │
│                                                 [ Propose one ]  [ Cancel ]  │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 4.6 Duo's approval cards and actions

When Duo proposes an org change, or wants to stop a starting, working or waiting agent, a card is raised.
It is answered in a **dialog**: the same centred box as a form (§4.4.1) with the same border, `border.focus` outline, button row and focus marker, so a card is answered the way a form is filled.
Its title starts with an amber `◆` (`status.attention`) and reads `◆ Stop billing-api · 1 of 3` (`· 1 of N` only when N is more than 1).

- **It never opens by itself.**
  A modal would take the keys you are typing to an agent.
  A raised card shows as a `◆` row in Needs you, in the header count and in the alert, and waits there.
  The dialog opens from `enter` or a click on the card's row in Needs you; the selection and the agent pane do not change.
- **The queue:** the dialog shows the card you opened; `1 of N` counts all pending cards, oldest first.
  Answering one shows the next oldest in the same dialog, so a queue is cleared without going back to Needs you.
  `esc` closes the dialog and every pending card stays pending.
- **Body:** the card's title line and its change rows (below), then the button row `[ Approve ]  [ Edit ]  [ Reject ]` with the keys beside each as `y`, `e`, `n`.
  The focused button has the form's focus marker.
  Focus starts on `Reject` so a second `enter` can't approve what you haven't read (a call of the plan, not the author's).
- **Keys:** `←` `→` and `↑` `↓` move between the buttons (the same as in a form's Save and Cancel row, §4.4.1); `enter` presses the focused one; `y`, `e` and `n` press theirs at once; `esc` closes the dialog.
  The keys are those of a dialog (§4.11); they are not rebindable here except `y` / `e` / `n`, which stay rebindable (card actions, §4.11).
  - **Approve** (`y`) applies the change and shows the next card, or closes the dialog when it was the last.
  - **Edit** (`e`) opens the form pre-filled.
    Save there approves the edited change and returns to the next card or the screen; `esc` in that form returns to the card, unanswered.
    On a stop card `e` is disabled and its button is dimmed; it is skipped by the arrow keys.
    On a new-agent card it opens the agent form; the task the card holds is kept unchanged, and the form shows it under the fields (`Task  <first line>`).
  - **Reject** (`n`) tells Duo it was declined.
- **Size:** centred, at most 66 cells wide, as tall as its rows, and clipped to the screen (first line, then the `flags` rows, then the rest, with `… <n> more rows`; the title and the button row always stay).
  A screen too small for the buttons draws the dialog anyway, since it is modal: `esc` always closes it.
- **Mouse:** a click on a button presses it; a click outside the box does nothing (as for a form).
- **While you are Typing:** a dialog, once opened, takes every key as a form does; Typing resumes when it closes.
- **What a change sets:** under its first line, an org-change card lists every field the change sets or changes, one row each, so nothing is approved unseen.
  An add shows `+ <field>: <value>` for each field it sets (`every field inherited` when none).
  Duo's proposals carry no colour (its tool has no such field): a team or top-level role it adds takes the next free colour when approved, and a card's Edit form has the `Colour` row of §4.4.1.
  An edit shows `~ <field>: <old> → <new>` for each field that differs, including a rename (`~ name: QA → Testing`); `inherit` stands for unset (`unset` for org defaults), unchanged fields are left out, and `no changes` stands alone.
  Editing the org defaults also lists Duo's name and CLI.
  A move shows `from <place> → <place>`; a remove shows what goes with it (`with 2 roles, 3 agents`).
  A prompt shows its first line and, when it has more, `(<n> lines)`.
  A `flags` row is drawn in `status.attention` and shown in full, wrapping inside the card; other long values are cut with `…`.
- **Several cards:** each is its own Needs you row, oldest first.
  A row's `enter` or click opens the dialog on that card, which may be a later one than the oldest; answering it shows the oldest pending card next.
- **Answered cards** become one `→` line in the chat with the result ("→ approved: stop squad-1").
  The line shows the answer's time at its right (`→ approved: stop squad-1   10:16`) and sits where the answer came in.
  The chat holds no pending card.
- **Duo isn't blocked:** Duo keeps working while a card waits; your answer reaches Duo later as a message from you. Each card is its own Needs you row.
- **Action lines:** each of Duo's tool calls shows as one `→` line with its result: `typed in`, `queued (… is working)`, `started`, `stopped`, `refused (…)` or `card raised`.
  Delivery stays visible through `message_status` and the `✉` count.
  Each action line is `→ <text>   <result>`, with three spaces before the result, in `fg.muted`.
  If the line wraps, it hangs under the text.

The mock shows the dialog, with focus on `Reject`, and Duo's chat, which holds only the results.

```
          ┌─ ◆ Proposed change · 1 of 2 ───────────────────────────────────┐
          │                                                                │
          │  + Add agent pay-web in Payments › Frontend (new role)         │
          │    + cli: Claude Code                                          │
          │    + directory: ~/code/web                                     │
          │    + worktree: on                                              │
          │                                                                │
          │            [ y Approve ]    [ e Edit ]   ▌[ n Reject ]         │
          └────────────────────────────────────────────────────────────────┘
┌─ ⬢ Duo · ● working ──────────────────────────────────────────────────────────────────────────────┐
│ 10:15 Duo   squad-1 has been quiet 12m. Proposed: stop it.                                       │
│             → approved: stop squad-1                                 10:16                       │
│ 10:21 Duo   PAY-88 splits into 3 subtasks. No Frontend agent in Payments yet.                    │
│             → give work pay-qa "PAY-88c QA: retry cases"                started                  │
│ ❯ _                                                                                              │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The card's row in Needs you:

```
┌─ Org ──────────────────────────────────────────┐
│ …                                              │
├─ Needs you (3) ────────────────────────────────┤
│ ◷ squad-3      quiet      6m                   │
│ ◆ billing-api  waiting    4m  "Allow edit to…" │
│ ◆ Duo          approval   2m  Add pay-web      │
└────────────────────────────────────────────────┘
```

### 4.7 Chat

The chat pane is hidden by default (§3).
Hidden, you reach Duo with `enter` on its row, which types into Duo's own session (§4.1.2); `@` and `/` need the pane.

- **Input:** always takes typed text. `enter` sends; the new-line key (`shift+enter`, §4.10) adds a line; `PgUp` / `PgDn` scroll the chat history.
- **Plain text** goes to Duo. While Duo is busy it waits, shown as queued, and is typed in when Duo is at rest.
- **`@agent text`** goes straight to that agent:
  - to an agent at rest, it is typed in at once;
  - to a working or waiting agent, it waits: the chat shows `→ … queued (pay-qa is working)` and the agent's row shows `✉1`;
  - to a stopped agent, it starts the agent with the message as its task.
- **Messages between agents** are not shown in the chat, only as `✉` on the recipient's row.

**Suggestions:** typing `@` or `/` opens a list above the input.
It filters as you type; `tab` or `enter` takes an item, and `esc` closes the list.
Agents show their state, so you can see who is free.
Items match by prefix, ignoring case (`@a` lists auth-service).
`↑`/`↓` move the highlight.
Taking an item adds a space after it.
`enter` on a command typed in full runs it.
`/help` prints the chat's keys and `/agents` lists every agent with its state cell; both are local lines, never stored.
`/x` gives `unknown command /x · /help lists them`, and `@nobody` gives `no agent named nobody`; in both cases the text stays in the input.

```
┌─ ⬢ Duo · ◦ idle ─────────────────────────────────────────────────────────────────────────────────┐
│   ┌──────────────────────────────────────────┐                                                   │
│   │▌@auth-service      ● working    2m       │                                                   │
│   │ @billing-api       ◆ waiting    4m       │                                                   │
│   │ @pay-qa            ○ stopped    1d       │                                                   │
│   └──────────────────────────────────────────┘                                                   │
│ ❯ @_                                                                                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

```
┌─ ⬢ Duo · ◦ idle ─────────────────────────────────────────────────────────────────────────────────┐
│   ┌──────────────────────────────────────────┐                                                   │
│   │▌/help     commands and keys              │                                                   │
│   │ /agents   every agent and its state      │                                                   │
│   └──────────────────────────────────────────┘                                                   │
│ ❯ /_                                                                                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 4.8 Confirmations

Asked only for actions that stop work, remove something or replace the org.
Every destructive dialog opens with focus on Cancel; `enter` acts on the focused button, `y` confirms, and `n` or `esc` cancels.

```
┌─ Stop agent? ────────────────────────────────────────────────┐
│                                                              │
│  Stop auth-service? It is working (2m) in a worktree.        │
│  The worktree and its branch are kept.                       │
│                                                              │
│                              [ y Stop ]   ▌[ n Cancel ]      │
└──────────────────────────────────────────────────────────────┘
```

```
┌─ Delete role? ───────────────────────────────────────────────┐
│                                                              │
│  Delete role QA in Payments? It removes 1 agent:             │
│    pay-qa (stopped)                                          │
│  Worktrees are kept and stay listed under w.                 │
│                                                              │
│                            [ y Delete ]   ▌[ n Cancel ]      │
└──────────────────────────────────────────────────────────────┘
```

```
┌─ Replace your org? ──────────────────────────────────────────┐
│                                                              │
│  A new org from Product Team replaces your teams, roles and  │
│  agents (6 agents). Duo and the org defaults are kept.       │
│  Running agents in it are stopped first.                     │
│  Your current org.toml is kept as a backup.                  │
│                                                              │
│                           [ y Replace ]   ▌[ n Cancel ]      │
└──────────────────────────────────────────────────────────────┘
```

### 4.9 Worktrees

`w` opens the list of DuoHive's worktrees. States are words in `fg.muted`, never status glyphs or amber.

- **Automatic removal:** a worktree is removed once its branch is merged (normal, squash or rebase) and it has no uncommitted changes.
- **Checked:** when its agent finishes, after start-up, when this list opens, and every 10 minutes, against `origin`'s default branch (or the local default branch when there is no remote).
- **By hand:** `d` removes a worktree; removing anything not merged and clean asks first. A worktree in use can't be removed: `d` says "<agent> is running in it · stop it first".
- **In use:** its agent is running and its current session was launched there. Once the agent stops, the next check decides.
- **Names:** agent names and branches are cut in the middle with `…` (§2.4).
- **Empty:** `No worktrees yet. An agent gets one when you give it work in a new worktree.`, cut with `…` when narrow, and `esc back`; no columns, check line or row keys.
- **States:** `not checked yet` until the first check; `in use`; `not merged · N files changed`; `merged · uncommitted changes, kept`; `merged · removing`; `couldn't check · <reason>` when git can't tell (never treated as merged).

```
┌─ Worktrees · 4 · removed automatically once merged and clean ────────────────────────────────────┐
│   Agent          Branch                             State                                        │
│▌  auth-service   duohive/auth-service/retry-loop    in use                                       │
│   pay-qa         duohive/pay-qa/retry-cases         merged · removing                            │
│   squad-2        duohive/squad-2/flaky-date         not merged · 2 files changed                 │
│   squad-1        duohive/squad-1/readme             merged · uncommitted changes, kept           │
│                                                                                                  │
│ checked 3m ago against origin/main                                                               │
│ enter open in agent · d remove (asks unless merged and clean) · esc back                         │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 4.10 Settings

`,` opens Settings. Settings are personal and saved to `settings.toml` as you change them.
Org-level defaults and Duo live in the org (Edit org, §4.4.1). "New org from template…" replaces the org's teams, roles and agents after a confirmation (§4.8), keeps Duo and the org defaults, and keeps a backup.

```
┌─ Settings · saved to settings.toml ──────────────────────────────────────┐
│                                                                          │
│  You                                                                     │
│    Your name          ▌[ Duong ]                                         │
│  Attention                                                               │
│    Quiet after         [ 5 ] minutes                                     │
│    Desktop alerts      [x] needs you   [x] finished                      │
│  Look                                                                    │
│    Theme               [ auto ▾ ]                                        │
│    Last reply [x]  Reduce motion [ ]                                     │
│  Restart                                                                 │
│    [x] Resume working, waiting or starting agents after a restart        │
│  Learn                                                                   │
│    [x] Record usage on this machine   [x] Offer a review every 20 tasks  │
│    [ Review now ]   [ Erase recorded data… ]                             │
│  Keys                  [ Edit key bindings → ]                           │
│  Org                   [ New org from template… ]                        │
│    org defaults and Duo: e on the Duo row (Edit org)                     │
│                                                                          │
│  changes save immediately · esc back                                     │
└──────────────────────────────────────────────────────────────────────────┘
```

The *Restart* row turns on resuming agents after a restart (PRD *Pick up where you left off*).

**Key bindings** (a phase 4 screen): a list of actions and their keys.

```
┌─ Key bindings ───────────────────────────────────────────────────────┐
│                                                                      │
│   Action                 Key                                         │
│▌  Give work              space                                       │
│   Stop                   s                                           │
│   New                    n                                           │
│   Edit                   e                                           │
│   Settings               ,                                           │
│   …                                                                  │
│                                                                      │
│  enter rebind (press the new key) · backspace default · esc back     │
└──────────────────────────────────────────────────────────────────────┘
```

- **Scrolling:** the list scrolls with `↑↓` and `PgUp/PgDn`, with `↓ more` at the foot when it doesn't fit.
- **Rebindable actions:** the single-key actions in §4.11 (Give work, Stop, Resume, Show chat, New, Edit, Move, Delete, Zoom, Last reply, Open org.toml, Settings, Worktrees, Filter, Key map, Approve / Edit / Reject card), and New line.
  Not rebindable (reserved: no action may take them, and the conflict check counts them): `tab`, `shift+tab`, `esc`, `ctrl+c`, `ctrl+q`, `q` (Quit), `ctrl+↑` / `ctrl+↓` (resize chat), arrows, `enter`, `PgUp/PgDn`, the chat's `enter` / `@` / `/`, and the keys of forms, dialogs and the text inputs.
- **New line** is `shift+enter` by default and works in every multi-line text: prompts, the Give work task, the chat, and an agent's own input box while you type to it (§4.1.2).
  It must be a key that types nothing: `enter` with a modifier, a function key, or a character with `ctrl` or `alt`; a key the text box uses (§4.4.3) is reserved.
  `alt+enter` always adds a line too, whatever the binding.
  Some terminals send `shift+enter`, `ctrl+enter` and `ctrl+m` as `enter`, `ctrl+i` as `tab`, `ctrl+[` as `esc`, and `ctrl+shift+<letter>` without the shift. There, the hints show `alt+enter` instead, and with New line selected the Keys screen says `this terminal sends <key> as <other key> · alt+enter works` on a line above its footer.
- **One key per action:** an action that appears in two panes (`space` Give work and `z` Zoom, in the org and agent panes) has one binding, and rebinding it changes both; the conflict check covers every context the action appears in.
- **Capture:** `enter` shows `press the new key · esc cancels` on the row; the next key is taken (a modifier alone is not). `esc` cancels. A reserved key is refused with `<key> is reserved`.
- **Conflicts:** a key is unique within its context (the card dialog's keys apply only while it is open, so `e` there doesn't clash with `e` in the org pane).
  The contexts are Everywhere, Org pane, Needs you, Agent pane, Chat, Text (New line) and Card dialog; Everywhere conflicts with all of them but Text, where its keys are typed, and the others don't conflict with each other (`e` is Edit in the org pane and Edit card in the card dialog).
  A clash is refused with `<key> is already <action> · rebind that first`, shown on the row.
- **Storage:** `settings.toml` `[keys]` (TD §7).
  An unknown action id or a key that doesn't parse is ignored (the id `org_layout`, left by builds that had an Org layout setting, is skipped without a notice), and the default applies;
  the Keys screen shows one line above its footer, `ignored in settings.toml: <id> · using the default` (one line per entry, above the list's footer, with the list keeping room for them).

### 4.11 Key map

`?` from anywhere in Selected mode, zoomed too (the key works; the zoom footer keeps only its own keys).
In Typing mode, a form and the chat input, `?` is a character and goes to the agent or the field; leave Typing first (`ctrl+q`).
It lists the current bindings, including any you have changed.
`?` does nothing while a dialog, Settings or Worktrees is open (they have their own keys; `esc` first).
The header (it drops the hint while typing and while a dialog or form is open, where `?` is a character), and the footers of the org pane (`… · ? help` from 100 columns; the 32-column pane's footer, `tab pane · ↑↓ move · enter type · space give work`, has none) and Needs you (`↑↓ move · enter go to agent · ? help`), carry `? help`;
the agent pane's, Typing, zoom, dialog, form and chat footers do not.

```
┌─ Keys · ? to close ──────────────────────────────────────────────────────────────────────────────┐
│Everywhere                       Org pane                         Agent pane                      │
│  tab       next pane/field        ↑↓    move                       enter       start typing      │
│  shift+tab previous pane          ←→    fold / unfold              ctrl+q      stop typing       │
│  ?         this help              enter type · start / resume      z           zoom / restore    │
│  ,         settings               space give work                  space       give work         │
│  w         worktrees              s     stop                       PgUp/Dn     scroll back       │
│  f         filter tree by stat    r     start / resume                                           │
│  esc       back one level         n     new here…                Chat (Duo)                      │
│  q         quit (agents run on    e     edit (Duo: Edit org)       enter       send              │
│  ctrl+c    quit if not typing     m     move to…                   shift+enter new line          │
│  ctrl+↑↓   resize chat            d     delete (stopped)           @ /         agents / commands │
│                                   z     zoom agent                 PgUp/Dn     scroll history    │
│Mouse                              v     last reply on/off                                        │
│  click     select                 o     open org.toml            Card dialog                     │
│  right     node menu                                               y e n       approve/edit/reje │
│  wheel     scroll               Needs you                          ←→↑↓ enter  choose a button,  │
│  drag      move node              ↑↓    move                       esc         close; the card s │
│                                   enter go to agent or card                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The mock is the 100-column rendering: at exactly 100 columns the longest descriptions are cut, and wider terminals show them in full.

Below 100 columns it becomes one scrolling column:

```
┌─ Keys · ? to close ──────────────────────┐
│ Everywhere                               │
│  tab       next pane/field               │
│  shift+tab previous pane                 │
│  ?         this help                     │
│  ,         settings                      │
│  w         worktrees                     │
│  f         filter tree by state          │
│ ↓ more · PgUp/PgDn scroll                │
└──────────────────────────────────────────┘
```

| Where | Key | Action |
|---|---|---|
| Everywhere | `tab` / `shift+tab` | Next / previous pane or field |
| | `?` | Key map |
| | `,` | Settings |
| | `w` | Worktrees |
| | `f` | Filter the tree by state |
| | `esc` | Back one level: from Needs you, the agent pane or the chat to the org pane (the chat keeps its draft); zoomed, restores; in the org pane, clears a filter, else nothing. Never quits (step 1 of first run asks). In Typing mode it goes to the agent; `ctrl+q` leaves Typing |
| | `q` | Quit; agents keep running. Not while typing in the chat, a form or the agent pane, and not in the half second a click or `enter` waits for an agent's terminal (§4.1.2) |
| | `ctrl+c` | Quit, when not typing and not waiting for an agent's terminal (§4.1.2) |
| | `ctrl+↑` / `ctrl+↓` | Resize the chat pane |
| | `c` | Show or hide the chat pane (§3); also a click on the footer's `c chat` or the chat title's `c hide`. Not while typing in the chat, a form or the agent pane. A saved binding of `c` to another action wins, as for `r` (§4.13): the chat then has no key and the Keys screen shows `toggle_chat: c is taken by <action>`; the clicks still work |
| Org pane | `↑` `↓` | Move |
| | `←` `→` | Fold / unfold: `←` folds an unfolded team or role, or moves to the parent from a folded one or an agent; `→` unfolds a folded one, or moves to the first child of an unfolded one |
| | `enter` | Running agent or Duo: start typing in the agent pane. Stopped or errored agent: start a new session or resume an old one (§4.13). Team or role: fold / unfold |
| | `space` | Give work (agent or role) |
| | `s` | Stop: a running agent (asks first) or an errored one (at once). On a stopped agent it does nothing and the footer says `already stopped · enter start · space give work`; on a team or role, the usual note |
| | `r` | The same as `enter` on a stopped or errored agent (§4.13); a running agent says to stop it first. Also in the agent pane's Selected mode |
| | `n` | New here… |
| | `e` | Edit; on Duo, Edit org |
| | `m` | Move to… |
| | `d` | Delete (stopped agents only) |
| | `z` | Zoom the selected agent |
| | `v` | Last reply on / off: whether the last reply shows at the end of each agent's row (§4.1.5) |
| | `o` | Open `org.toml` in `$EDITOR` |
| Needs you | `↑` `↓`, `enter` | Move; go to the agent (start typing, or start / resume it when stopped or errored) or open its card (§4.6) |
| Agent pane | `enter` / `ctrl+q` | Start / stop typing (`enter` on a stopped or errored agent starts or resumes it, §4.13); `ctrl+q` also moves focus to the org pane with the agent still selected (zoomed, focus stays) so `↑` `↓` pick another agent (a click inside the pane on a running agent also starts typing; a click on an agent's row only selects it) |
| | `z` | Zoom / restore |
| | `space` | Give work |
| | `r` | As `enter` on a stopped or errored agent (§4.13), as in the org pane; not while typing |
| | `PgUp` / `PgDn` | Scroll the agent's scrollback (sent to the agent when its CLI takes the mouse, §4.1.2) |
| Chat | `enter` / `shift+enter` | Send / new line |
| | `@` / `/` | Agent / command suggestions |
| | `PgUp` / `PgDn` | Scroll the chat history |
| Card dialog | `y` / `e` / `n`, `←→↑↓`, `enter`, `esc` | Approve / edit / reject; move between buttons; press the focused one; close (§4.6) |
| Dialogs and forms | `↑` `↓`, `tab` / `shift+tab`, `enter`, `esc`, `ctrl+s` | Move between fields and buttons (`↑↓` and `tab` everywhere; `←→` on a button row), act on the focused button, cancel, save. `enter` opens a select's list (§4.4.1). `↑↓` are the list's inside an open one or a Directory popup (and `enter` picks the highlighted folder there, `tab` goes into it). In a prompt they are the text's (§4.4.3); `←→` stay a text field's cursor and a select's value |
| Prompt or task | `enter` / `shift+enter`, arrows, `Home` / `End`, `alt+←` / `alt+→`, `PgUp` / `PgDn` | New line, and move in the text (§4.4.3) |
| Give work | `ctrl+s` | Give the work; the rest is as in a form |
| | `↑` `↓` | In "Goes to", pick the agent |
| Mouse | click, right-click, wheel, drag | Select and focus a row, or type to a running agent by clicking its pane, which its CLI gets too if it takes the mouse (§4.1.2); node menu; scroll the pane under the pointer, typing too (§4.1.2); move a node or resize the chat. A plain drag in the agent pane (§4.1.2), the chat or Needs you selects text and copies it on release; a drag that starts on an org row moves the node, and one on the chat's top edge resizes it. |

### 4.12 Errors and empty states

**Errors in the org tree.**
An agent's error is its `✕` glyph on its row and its reason is on the line under it, shown whether or not the agent is selected (`opencode not found · install it or change its CLI (e)`).
A line longer than the pane wraps onto up to three lines, the last cut with `…`, so the fix hint is kept; a missing directory, a failed worktree and an untested CLI version are lines under the row in the same way.
Duo's error is `✕ errored` on its row with its reason and fix on the line under it.
The `org.toml` banner is unchanged.
An empty role is its line with one line under it, `no agents yet · n to add one or ask Duo`.
An org with no teams or roles is Duo's row alone (the message is in the agent pane, as above).

Errors are shown where they apply, with how to fix them.

**tmux missing (full screen, at start):**

```
┌─ DuoHive needs tmux ─────────────────────────────────────────────────┐
│                                                                      │
│  tmux 3.2 or newer is required. Found: none.                         │
│                                                                      │
│    macOS   brew install tmux                                         │
│    Ubuntu  sudo apt install tmux                                     │
│                                                                      │
│  Agents run in tmux, so they keep working when DuoHive closes.       │
│                                                  [ q Quit ]          │
└──────────────────────────────────────────────────────────────────────┘
```

**Errors on rows:** Duo failing to start; a CLI that isn't installed;
a missing directory (only that agent is invalid; the rest of the org works);
a crash; a worktree that couldn't be created (a stopped agent stays stopped and an errored one stays errored, with this error as its reason; the task is kept);
an untested CLI version (a notice in `fg.muted`, not an error).

```
┌─ Org ────────────────────────────────────────────────────────────────┐
│ ⬢ Duo  ✕ errored                                          3 need you │
│   opencode not found (code 127) · e Edit org                         │
│ ▾ Payments ───────────────────────────────────────────────── ● 1 ✕ 2 │
│   ▾ Backend                                                          │
│    ✕ auth-service   2m                                               │
│      opencode not found · install it or change its CLI (e)           │
│    ○ billing-api    1d                                               │
│      ✕ ~/code/billing not found · e to fix                           │
│    ✕ pay-api        5m                                               │
│      exited unexpectedly (code 1) · space retry · s stop             │
│    ○ pay-web        8m                                               │
│      ✕ couldn't create worktree: branch exists · space               │
│   ▾ QA                                                               │
│    ● pay-qa         3m                                               │
│      notice: claude 2.3 untested (tested up to 2.1)                  │
└──────────────────────────────────────────────────────────────────────┘
```

An errored agent stays errored, and in Needs you, until you give it work or stop it.

**A prompt that ends the agent by default:** Claude's folder-trust dialog in a new worktree is not an error. The agent waits and joins Needs you, and its pane says how to answer (§4.1.2).

**`org.toml` doesn't parse** (a banner in `status.error`; the last good org stays):

```
 ✕ org.toml line 42: unknown CLI "claud" · using your last good org · o open in $EDITOR
┌─ Org ──────────────────────────────────────────┐
│ ⬢ Duo  ◦ idle                       2 need you │
│ ▾ Payments ─────────────────────────────── ● 1 │
│ …                                              │
└────────────────────────────────────────────────┘
```

**`settings.toml` doesn't parse:** the same kind of banner, `✕ settings.toml line 3: invalid type · using default settings`, and DuoHive runs on the defaults;
Settings opens, with the note `settings.toml has an error · changes last until DuoHive quits` under its Org row, and nothing is saved over the broken file.

**An empty role:**

```
┌─ Org ──────────────────────────────────────────┐
│ ⬢ Duo  ◦ idle                       2 need you │
│ ▾ Payments ─────────────────────────────────── │
│   ▾ Frontend                                   │
│      no agents yet · n to add one or ask Duo   │
└────────────────────────────────────────────────┘
```

### 4.13 Resume an old session

The screen for the PRD's *Resume an old session*.
`enter` on a stopped or errored agent (in the org pane, in Needs you or in the agent pane) is the one way to bring it up: it reads the agent's sessions and opens this picker, with `＋ New session` pinned first and highlighted.
An agent with no sessions skips the picker: `enter` starts a new session at once.
`r` does the same.
Duo has no sessions to pick from: `enter` on a stopped or errored Duo starts it at once.
On a running agent `enter` types, and `r` says `<agent> is running · stop it first (s)`, where the key is the active Stop binding (default `s`; with Stop unbound the note has no key).
`s` only stops (§4.11).
The engine's own refusal, for a client that does not know the keys, reads `<agent> is running · stop it first` with no key.
On an errored agent whose CLI session is still up (a failed turn, TD §5.5), starting or resuming closes that session first, as `s` does, then starts the chosen one.

**Where it appears:**
- **Key table and Keys screen (§4.11, §4.10):** the Org pane row `r` and a Keys screen entry, Resume, right after Start / stop.
  `r` works in the Org pane and in the Agent pane's Selected mode (the pane focused, not Typing); while Typing, `r` goes to the agent.
  A dialog takes the key first, so `r` there is not resume.
- **`?` key map popup (§4.11):** `r` · start / resume in the Org pane column.
- **Footer:** a stopped or errored agent shows `enter start` (§4.1, §4.1.2); `r` is not in the footer.
- **Right-click node menu:** an agent's menu lists `Start… enter` before Stop `s`, disabled with the reason `stop it first` while the agent runs, so the picker is reachable by mouse; there is no separate Resume item.
- **Key bindings screen:** Resume is a rebindable single-key action (id `resume`) in the Org and Agent pane contexts, one binding for both like Zoom, and the conflict check counts it.

```
┌─ Start billing-api · 36 sessions ────────────────────────────────────────────┐
│ ⌕ Search…                                                                    │
│                                                                              │
│ ▌ ＋ New session                                                             │
│   A fresh session with no task; the agent waits, idle                        │
│                                                                              │
│   Retry loop for failed payouts                                              │
│   3 minutes ago · fix/payout-retry · 4.2MB · may be open elsewhere           │
│                                                                              │
│   Payout ledger migration                                                    │
│   1 day ago · main · 7.3MB                                                   │
│                                                                              │
│   Flaky webhook test                                                         │
│   2 days ago · fix/webhook-flake · 610KB                                     │
├──────────────────────────────────────────────────────────────────────────────┤
│ enter start · type to search · ↑↓ move · esc cancel                          │
└──────────────────────────────────────────────────────────────────────────────┘
```

- **New session:** the first row, pinned above the list whatever the search says and highlighted when the picker opens, so `enter` twice does what `s` used to.
  `enter` on it starts a fresh session with no task: the agent waits, idle, in its own directory.
  The hint reads `enter start` on it and `enter resume` on a session.
- **Entries:** the agent's CLI's sessions for its directory and each worktree it keeps, newest first: the session's title, then its age always, and its git branch and size only when the CLI provides them (Claude Code does; OpenCode does not, spike R2), in `fg.muted`, plus `worktree <task-id>` for a worktree's session.
  A session with no title shows its last prompt (injected text skipped; a session of slash commands only shows the command, e.g. `/clear`), cut with `…`.
- **In use:** a session live in another DuoHive agent adds `in use by <agent>` in `fg.muted`; `enter` on it does nothing, and the footer says `<agent> is using this session`.
- **Search:** typing filters the sessions by title and branch, and the title count becomes the number that match (below); `＋ New session` stays. `esc` clears the search first, then closes.
- **Written in the last 5 minutes:** the entry adds `may be open elsewhere`, and `enter` asks first: `Resume "<title>"? It was active 3 minutes ago and may still be open in another terminal.` with **Cancel** focused and **Resume**.
- **After resuming:** the agent starts on that session, in its directory or worktree, at rest, and the agent pane shows its old conversation; DuoHive types no task (queued messages still arrive at the first rest).
- **Height:** the picker shows `＋ New session` and at most 5 sessions (6 entries, 24 rows with the border), however tall the terminal is; a terminal too short for that shows as many as fit, never fewer than New and 1 session.
  `＋ New session` stays at the top while the sessions scroll under it, and `↓ more` shows while sessions lie below the window.
  The box is as tall as the CLI's sessions need, up to that cap, and a search never makes it shorter: fewer matches than the window leave blank rows, and `No sessions match` takes the first session row.
- **Details:**
  - The title count is the number of sessions that match the search (`36 sessions`, `1 session`; `0 sessions` when none match, and the list then reads `No sessions match` under `＋ New session`); the New row is not counted.
  - An entry shows only the fields it has, in the order age, branch, size, `worktree <task-id>`, `in use by <agent>`, `may be open elsewhere`;
    the branch is cut at 32 cells, and when the line is still too long the leading fields (age, branch, size, worktree) are cut first so the marks stay visible;
    only if the marks alone do not fit are they cut.
    Ages read `just now`, `N minutes ago`, `N hours ago`, `N days ago`.
  - A session with no title, prompt or command shows `(untitled)`.
  - A click on a row does what `enter` does; the wheel moves the highlight; while searching, the hint reads `esc clear search`.
  - The 5-minute confirmation is titled `Resume session?`; **Cancel** returns to the picker with its search and cursor intact.
  - A listing that arrives while another dialog, a right-click menu or the first-run wizard is open, while you are Typing into an agent, or for an agent that no longer exists, is dropped, so a late answer never steals focus.
    A second listing while the picker is open is dropped too.
  - `Couldn't read <CLI>'s sessions: <reason>` is a footer note in `status.error`; the picker still opens, with `＋ New session` only, so a broken session store never stops you starting the agent.
  - While the sessions are being read, `enter` (or `r`) sets the footer note `reading <CLI>'s sessions…`; the picker opening, the new session starting or the `Couldn't read …` note replaces it, and the next action clears it.
    The keys are never locked out while it shows.
  - If a `settings.toml` from v1 already binds `r` to another action, that binding wins: Resume has no key until it is rebound (its key-map row is then empty; `enter` and the menu's `Start…` row still work), and the Keys screen says `resume: r is taken by <action> · rebind it in Keys`.
    A saved `resume = "…"` is always honoured.
- **Empty:** the picker is not shown; `enter` starts a new session at once.
  **Unreadable** (an untested Claude Code session format, or `opencode session list` failing): `Couldn't read <CLI>'s sessions: <reason>` in `status.error`, and the picker opens with `＋ New session` only.

### 4.14 Learn from your own use

**The review card** is answered in the card dialog (§4.6), titled `◆ Review your org? · 1 of N`.
It lists the headline figures, one row for each of the three roles with the most counted tasks, and the buttons `[ y Approve ]  [ e Edit ]  [ n Reject ]`.
`e` is disabled and dimmed, as on a stop card.
Each row gives the role's counted tasks since the last review, the tasks you stopped, and waits per task; a count of errored tasks follows on its own line only when it is above zero.
A role name is `Team/Role` whenever two roles in the org share it.
Approve starts Duo on the review (starting Duo if it is stopped); Reject asks again after 20 more tasks.
The Needs you row is `◆ Duo  review  1m  20 tasks`.

```
          ┌─ ◆ Review your org? · 1 of 1 ──────────────────────────────────┐
          │                                                                │
          │  20 tasks since the last review                                │
          │  Backend    12 tasks  5 stopped by you  1.8 waits per task     │
          │  Generalist  6 tasks  0 stopped by you  0.3 waits per task     │
          │                                                                │
          │  Duo will read these figures and propose up to 3 changes.      │
          │  You approve each one. Turn this off in Settings.              │
          │  The figures go to Duo's model provider, as anything Duo       │
          │  reads does. DuoHive itself sends nothing anywhere.            │
          │                                                                │
          │               [ y Approve ]  [ e Edit ]  ▌[ n Reject ]         │
          └────────────────────────────────────────────────────────────────┘
```

**A proposal from a review** is an ordinary card (§4.6) with one more row under its first line, `Why  <reason>`, the figures Duo cites.
It wraps inside the card; a reason over 200 characters is refused at the tool (`invalid_change`), and the card cuts at 200 only as a backstop.

**Settings** has a *Learn* section (§4.10): record usage, offer reviews, `Review now` (raises the review card at once, if there is at least one finished task) and `Erase recorded data…` (asks first, §4.8).

**`duohive stats`** prints the same figures to the terminal, so you can read them without Duo (`--json` prints them as JSON):

```
Backend            12 tasks   7 finished   5 stopped by you   0 errored   median 6m   1.8 waits/task
  prompt a41c      8 tasks    3 finished   5 stopped by you                            2.1 waits/task
  prompt 9e07 *    4 tasks    4 finished   0 stopped by you                            1.2 waits/task
Features (30 days)  action stop 41 · card approved 12 · pane chat shown 3 · card from review 2 · action filter 9
Recorded            raw 14 days · summaries 183 days · 1.2 MB
```

`*` marks the current prompt version.
`--erase` deletes everything recorded after asking `Erase all recorded usage? [y/N]`; `--erase --yes` skips the question.

## 5. Interaction rules

| Rule | Detail |
|---|---|
| One meaning per key | `enter` acts on the selection or the focused button; `esc` backs out one level and never quits; `tab` moves focus between panes and fields only; lists use `↑↓`; `?` opens help |
| Typing goes where focus is | In the agent pane's Typing mode, every key goes to the agent, `ctrl+c` included, until `ctrl+q`; while scrolled back in DuoHive's snapshot, `PgUp` / `PgDn` page it and `ctrl+q` leaves Typing and stays scrolled (§4.1.2). The chat input always takes typed text; `y` / `e` / `n` answer a card only while its dialog is open |
| Quit | `q`, or `ctrl+c` when not typing. Agents keep running. Both are ignored for the half second after a click or `enter` on an agent whose terminal isn't showing yet (§4.1.2) |
| Mouse parity | Every click does what a key does. A click on a pane focuses it (`tab`); on an org row it selects that row (`↑↓`), so an agent's terminal shows in the agent pane; a click on a row never starts Typing (`enter` does, §4.1.2), and a team or role is selected without folding (a click on its `▾` `▸` mark folds or unfolds it); a click inside the agent pane showing a running agent starts Typing on release, as `enter` does there, and the click also goes to a CLI that takes the mouse (§4.1.2). Right-click opens the node's menu. The wheel scrolls the pane under the pointer, in Typing mode too (§4.1.2). Dragging a node moves it, and dragging the chat edge resizes it. Clicking a header count filters. In dialogs, forms, lists (Worktrees, Settings, Move to…, pickers, key bindings) and first run, a click on a button or row does what its key does. Dragging across text in the chat or Needs you selects it, drawn reversed, and the release copies it to the clipboard with a `copied N characters` note; the next click or key clears it. In the agent pane a drag can select more than the screen shows (§4.1.2). A drag that starts on an org row moves the node and one on the chat's top edge resizes it. |
| Nothing destructive by surprise | Stop, delete, remove-unmerged-worktree and replace-org ask first, with focus on Cancel; Duo's org changes, and its stops of starting, working or waiting agents, come as approval cards |
| Attention is earned | Amber appears only for waiting, quiet and approval cards; red only for errors. Desktop alerts only for Needs you entries and finished agents (each can be turned off) |
| Calm | No animation except the working spinner (on-screen rows only; off with Reduce motion); no sound |

## 6. Accessibility

- **State without colour:** every state has a glyph, and its word shows in the Needs you reason and in help (§2.1); `~` is a glyph, not a dimmed colour.
  Colour-blind safety is tested by the rule that no state is shown by colour alone.
  A team hue never carries a state.
- **Monochrome (`NO_COLOR`):** the focused pane keeps its heavy border; a selected row keeps its `▌` bar and bold name, and the typing row stays solid as reverse video.
- **Contrast:** under `auto`, the terminal's theme sets every colour, so its contrast is the terminal theme's; `dim` and the ANSI colours are what terminal themes are designed to keep readable.
  For `dark` and `light`, computed with the WCAG formula; the lowest ratio of each text token across `bg` and `selection` (`status.working` and Duo are `fg`):

| Token | Dark | Light |
|---|---|---|
| `fg` | 10.50 | 12.93 |
| `fg.muted` | 4.79 | 5.56 |
| `border.focus` | 6.05 | 5.51 |
| `status.attention` | 7.19 | 5.26 |
| `status.done` | 6.35 | 5.35 |
| `status.error` | 5.35 | 5.73 |
| `teal` (a team's or role's name on `bg`) | 7.92 | 4.91 |
| `violet` | 6.53 | 6.88 |
| `slate` | 6.13 | 7.00 |
| `orchid` | 7.36 | 5.83 |
| `rose` | 10.80 | 5.00 |
| `moss` | 8.81 | 4.91 |
| `ice` | 5.38 | 4.53 |
| `clay` | 5.30 | 7.21 |
| `manager` (on `bg`) | 15.17 | 7.00 |
| Selected row: the bold name and `fg` on the 30% wash of the lowest hue | 6.29 | 8.63 |
| Duo's selected row: bold `fg` on the 26% wash | 6.16 | 9.57 |
| Typing row: white on the lowest hue (`dark`: the hue at 45% over `bg`; `light`: the hue) | 6.16 | 4.73 |
| Typing row, Duo's: white on `manager` at 30% (`dark`) or on `manager` (`light`) | 7.91 | 7.31 |

- **No blinking text.**

## 7. Copy

- **Short and specific:** say what happened and what to do next ("opencode not found · install it or change its CLI (e)").
- **Name the agent:** use the agent's name, not "the agent".
- **"You" and "Duo":** "you" for the user and "Duo" for the manager agent; never "the system".
- **One verb for work:** "Give work" is the only user-facing term for handing an agent a task.

## 8. UX checks

The screens are checked against the PRD's [UX principles](../product/prd.md#ux-principles) twice:

1. **After phase 2:** during phase 2 the author keeps a **friction log** (anything slow, confusing or missed).
   At the end of the phase, the UI/UX improvement pass fixes the top items and re-checks every screen.
2. **Before launch:** a second check covers the phase 3–4 screens (Duo's chat and cards, the suggestion popup, task to a role, first-run templates, the no-CLI screen, `Replace your org?`, Settings' Keys row and the Org group's `New org from template…` row, the key-binding editor, the `?` key map, the filter, Move to…, the right-click menu, and the model and effort dropdowns).
