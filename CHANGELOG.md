# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- **A word count under every prompt and task**, next to the line counter: `line 3 of 9 · 164 words`.
- **Clicks reach the agent.** A click in an agent's terminal now also goes to its CLI when that takes the mouse, so Claude Code's *Jump to bottom* works, zoomed too.

### Changed

- **Forms are wider on a large window**, up to 120 columns instead of 80, so a long prompt takes fewer lines and more of a long path or list of flags shows. This covers the org, team, role and agent forms, *Give work* and the Agent Squad step of first-run setup.
- **An older DuoHive can't open the database after this upgrade.** Quit DuoHive and back up `~/.local/share/duohive` before you update, in case you want to go back.

### Fixed

- **Long text in Claude Code can be selected and copied.** In its full-screen mode, drag to the top or bottom edge of the conversation and hold: it keeps scrolling, and the whole passage is copied. A drag in OpenCode, over SSH, or while Claude Code waits for your answer still copies only the text you can see. Restart agents that were running before the update to get this.
- **DuoHive doesn't type into a prompt it sees.** An OpenCode agent can look finished while its background subagent asks for permission, and work given to it then refused the command and was lost. Now DuoHive reads the agent's screen before every key. When it shows a permission prompt or a question, DuoHive types nothing and says `<agent> has a question open`. Your task waits under the agent's row: answer the prompt, then press `space` on the agent to give it again. A chat message comes back to your input; messages from other agents, your answers to cards and a review you approved wait, and so does a message you send after them. Stopping such an agent, or one whose screen can't be read, closes it without sending a key. A prompt that opens just as DuoHive types can still get that key. This covers Claude Code too.

## [0.1.0-alpha.10] - 2026-12-27

### Added

- **An agent can work toward a goal.** Set *Use as* to `session goal` in its form and its own prompt becomes the session's goal, set through the `/goal` command of Claude Code or OpenCode. The org, team and role prompts stay its instructions. It works turn after turn, and is finished only when the goal ends.
- **Saving a changed goal replaces it in the running session.** A working agent stops its turn and takes the new one; an agent waiting for your answer takes it after you answer. Set *Use as* back to `prompt` to clear the goal.
- **Duo can propose a goal** for an agent, and the approval card shows it.

### Changed

- **Every setting picked from a list works the same in the forms**: CLI, Model, Effort, Worktrees, Colour and Duo's *Runs on*. `←` `→` change the value, and `enter` or a click opens the list on it. Before, `enter` left some of them, a click took the next value, and `←` `→` in Model and Effort moved the text cursor.
- **Colour is one line**, `[ slate ▾ ]`, and its list shows the eight names in their own hues.
- **Typing a model or effort highlights its match**, so `enter` takes it. Before, the highlight stayed on `inherit`, and `enter` cleared the field. Reopening the list shows all of it, not only the names like the current one.

### Fixed

- **A click on *Cancel* with a list open closes the form.** Before, it only closed the list.

## [0.1.0-alpha.9] - 2026-12-23

### Added

- **`shift+enter` adds a line** in a prompt, a task, the Duo chat and an agent's own input box, rebindable as `new_line`. `alt+enter` still works everywhere, and the hints name it in a terminal that can't tell `shift+enter` from `enter`.

### Changed

- **Prompts are written in a text box in their form**, and the Role prompt in its step of first-run setup. Type or paste straight into it: `enter` adds a line, the text wraps to the form, and the box grows until the form fills the screen, then scrolls. `↑` on the first line and `↓` on the last leave it, `ctrl+s` saves the form, and `esc` asks before it drops a prompt you changed.
- **Give work looks and works like a form.** The task has the same text box, with *Give work* and *Cancel* buttons under it. `enter` now adds a line, and `ctrl+s` or the button gives the work. A role's agent is picked from *Goes to* (`tab` moves there), and `esc` asks before it drops a task you wrote.
- **A key binding on a reserved key is ignored** when `settings.toml` is read, with a notice, and the action keeps its default key. Before, a hand-edited one was accepted.

### Fixed

- **A function key and the same key with `shift` are two keys.** An action bound to `shift+f2` no longer runs on `f2`, nor the other way round.

### Known issues

- In a terminal that reports its keys (the kitty keyboard protocol), `ctrl` shortcuts such as `ctrl+s` and `ctrl+q` may do nothing on a non-Latin keyboard layout. Switch to a Latin layout, or use the buttons and the mouse.

## [0.1.0-alpha.8] - 2026-12-21

### Added

- **Learn from your own use.** Task outcomes (finished, stopped by you, errored) and feature counts are recorded in `state.db` on your machine: raw rows for 14 days, daily summaries for about six months, nothing sent anywhere. After 20 finished tasks a review card asks to start Duo on a review; Duo reads the figures with a new `read_stats` tool and proposes at most three changes as ordinary cards with a `Why` row. `duohive stats` prints the figures (`--json`, `--erase`), and Settings has a *Learn* section (record usage, offer reviews, `Review now`, `Erase recorded data…`).
- **`c` shows and hides the Duo chat**, rebindable as `toggle_chat`.
- **Eight team colours.** `rose`, `moss`, `ice` and `clay` join `teal`, `violet`, `slate` and `orchid`, so a fifth sibling team no longer repeats a colour (the ninth does). The Colour row of the team and role forms shows all eight, four to a line. Existing orgs keep their colours. No two hues look alike: the eight are spread round the colour wheel, with a test on the distance between every pair, and under the default `auto` theme the four new hues are fixed 256-colour shades. An older build refuses an `org.toml` that names a new hue.

### Changed

- **The Duo chat starts hidden.** The agent pane takes its rows; `tab` skips it and `ctrl+↑`/`ctrl+↓` do nothing while it is hidden. `show_chat` in `settings.toml` is saved when you press `c`. Duo's `→` action lines show in the footer for four seconds while it is hidden.
- **The Start picker no longer fills the terminal.** It shows `＋ New session`, pinned at the top, and at most 5 sessions under it (24 rows with the border), however tall the terminal is. The sessions scroll under the pinned row, and a search keeps the height instead of shrinking the box.

## [0.1.0-alpha.7] - 2026-12-04

Published without binaries, because one macOS build never ran. Its changes are in the 0.1.0-alpha.8 binaries.

### Changed

- **`enter` starts or resumes a stopped agent, and `s` only stops.** `enter` on a stopped or errored agent opens a picker whose first row is `＋ New session` (highlighted, so `enter enter` starts a fresh one) above its old sessions; an agent with no sessions starts at once, and Duo starts directly. `s` on a stopped agent says `already stopped · enter start · space give work`. The footer, the stopped pane and the right-click menu (`Start…`) say so, and `r` stays as an alias.

### Added

- **Pick up where you left off.** After a reboot, DuoHive resumes the agents that were working, waiting or starting in their own CLI sessions, Duo first and three at a time, at rest with nothing typed into them. Each row says `resumed after restart · was working` until its next turn, or `couldn't resume · <reason>` when the session is gone, in use or unreadable. A `Resuming 6 agents… 3 done` banner counts up while it runs. The org pane comes back with its folds and selected row. A *Restart* row in Settings (`resume_after_restart`, on by default) turns resuming off.

## [0.1.0-alpha.6] - 2026-11-30

### Added

- Each team has a **colour** (teal, violet, slate or orchid), saved as `color` in `org.toml` and chosen in the team and top-level role forms (a `Colour` row). The team's name and rule in the org pane take it, and so do the bar and the wash of a selected row of that team.

### Changed

- The org pane is **one inline tree** at every size: a line per team, role and agent, folded with `▾` `▸`, with no boxes and no connector lines. A team's name is followed by a rule in its colour and its roll-up; an agent's row is its state glyph, name, `✉n`, the time in that state and its last reply, so you read the whole org without opening an agent. A problem or a notice is a line under the agent's row, wrapped to three lines, whether or not the agent is selected, so selecting never moves a row. The row you type into is solid in its colour.
- `ctrl+q` in Typing mode now moves focus to the org pane with the agent still selected, so `↑` `↓` pick another agent at once (zoomed, focus stays in the zoomed pane).
- `←` folds an unfolded team or role, or moves to the parent from a folded one or from an agent; `→` unfolds a folded one, or moves to the first child of an unfolded one. A click on a row's `▾` `▸` folds and unfolds it; a click elsewhere only selects.
- The last reply shows at 50 columns (100×30 and up); the 32-column pane keeps the glyph, name and time. The Settings row reads `Last reply`, its right-click row `Hide reply` / `Show reply`, and Settings' Org note reads `e on the Duo row (Edit org)`.
- A `settings.toml` that has an `org_layout` line from a build that offered an Org layout setting still loads; the line is ignored and not written back, and so is an `org_layout` key binding.

## [0.1.0-alpha.5] - 2026-11-15

Never published: these changes first shipped in 0.1.0-alpha.6.

### Added

- A one-page [user guide](docs/guide.md) (first run, the screen, the daily loop, common use cases, keys), linked from the README. The README's quick start and key table now match click to select, `enter` to type and `r` to resume.
- Directory fields suggest folders as you type a path starting with `~/` or `/`, in the agent and role forms and in first-run step 3 (Agent Squad, Product Team and Engineering Org). A popup lists the matching folders under the field, with `git` after a repository: `↑` `↓` move, `enter` picks the folder and closes the popup (type `/` to list what is inside), `tab` goes into the folder and lists the ones inside it, `esc` closes the popup (a second `esc` cancels the form).

### Changed

- A click on an agent's row in the org pane or Needs you now only selects it, so `↑` `↓` keep moving the selection (before, the click started typing to the agent and the arrows went to it). Press `enter`, or click inside the agent pane, to type; the org footer shows `enter type` when it would.
- In a form's Own prompt, `↑` and `↓` move the cursor between its lines and leave the box only from its first or last line; they used to leave at once. The box now grows with its text, up to four rows, and wraps long lines instead of showing line breaks as `↵`.

## [0.1.0-alpha.4] - 2026-11-08

### Changed

- Approval cards open in a centred dialog drawn like the forms, instead of sitting in the chat strip where their buttons were cut off. A card never opens by itself: `enter` or a click on its *Needs you* row opens it, `y` / `e` / `n` or the buttons answer it, and `esc` closes it with the card still pending. Several cards are answered one after another in the same dialog, oldest first, and a card's edit form returns to it on `esc`. The card keys stay rebindable.
- `↑` `↓` move between fields and buttons in every form, `←` `→` move between a form's `Save` and `Cancel`, and both pairs move between the buttons of a confirmation and of a card. Inside a text field `←` `→` still move the cursor, and inside an open model or effort list `↑` `↓` still choose.

## [0.1.0-alpha.3] - 2026-11-07

### Added

- Resume an old session: `r` on a stopped or errored agent (or *Resume…* in its right-click menu) opens a picker of that agent's earlier Claude Code or OpenCode sessions, from its directory and its kept worktrees, including sessions started outside DuoHive. The agent continues the one you pick with its full context. A session another agent is using is refused. `r` is a rebindable key.
- Click to type: one click on an agent in the org tree, in *Needs you* or in the agent pane, or `enter` on its row, starts typing into it. A click counts only if the pointer did not move, so dragging a node and selecting text work as before. When the agent's terminal is still opening, typing starts as soon as it shows, and until then DuoHive's own keys are ignored so a fast typist cannot give work or zoom by accident.

### Changed

- `enter` on an agent row now starts typing; it used to focus the agent pane and need a second `enter`. `tab` and the arrow keys still never start typing. Stopped and errored agents are unchanged, and a click on one only selects it.
- Dependencies: `rusqlite` 0.41, `vt100` 0.18 and the minor and patch group. GitHub Actions are pinned to commit SHAs.
- The macOS jobs in CI and the Apple-silicon release build run on `macos-15`; GitHub no longer provides the `macos-14` image.

## [0.1.0-alpha.2] - 2026-10-25

### Added

- A release workflow: pushing a `v*` tag builds `duohive` on GitHub for macOS (Apple silicon and Intel) and Linux (x86_64 and ARM64) and attaches the archives, their checksums and a build attestation to the tag's release. This is the first release made that way.
- A benchmark report in CI: the full gate (10 and 100 agents, three counted runs each) runs on a GitHub macOS runner on pushes to `main` and by hand, and publishes its table in the job summary.

### Fixed

- `duohive bench --gate` keeps the tiers it finished when a later one fails, and says the run is incomplete instead of printing nothing. Its start, turn and stop waits grow with the agent count, so 100 agents can finish on a small machine.

### Changed

- The README is shorter and easier to scan.

## [0.1.0-alpha.1] - 2026-10-24

The first pre-release: binaries for macOS (Apple silicon and Intel) and Linux (x86_64 and ARM64), built by the release workflow, and the source on GitHub. It is alpha: features and file formats can still change, and the 100-agent benchmark acceptance is not finished. Phases 0–4 are built (see [the roadmap](docs/plans/v1-roadmap.md)); crates.io, Homebrew and the v1.0.0 release come later ([release runbook](docs/release-runbook.md)).

### Added since phase 1

- One screen (phase 2): a three-pane layout with the org tree, a live agent pane (watch, type into it, zoom) and *Needs you*; desktop alerts; Give work with optional git worktrees and merge clean-up; touchpad scrolling and click to select.
- Duo and messaging (phase 3): the `duohive mcp` helper each agent runs, token-checked tool rights, an inbox with delivery by paste, Duo and the Duo chat, visible `→` actions, approval cards, and task to a role.
- Scale and polish (phase 4): first-run setup with Agent Squad, Product Team and Engineering Org templates; *New org from template* (replacing an org keeps a timestamped `org.toml` backup); a model and effort picker that reads each CLI's own lists; a key map (`?`) and a key-binding editor that refuses clashes; a filter by state; *Move to…*; a right-click menu and drag; mouse support on every screen; an accessibility re-check; and a benchmark at 100 agents.
- `duohive bench --gate`: the release gate, three counted runs each at 10 and 100 agents with the worst value per target deciding. `scripts/bench-gate.sh` and `make bench-gate` run it.
- Release tooling: `scripts/set-version.sh`, `scripts/check-release-version.sh`, the release runbook, and (in a follow-up change) a tag-triggered release workflow: build, attest, GitHub Release, crates.io and Homebrew tap behind a protected environment.

### Changed

- A plain drag in the agent pane, the chat or Needs you selects text and copies it on release (no `⌥` needed); dragging an org row still moves it.

### Earlier

Phase 0 and Phase 1 done (2026-10-04).

### Added

- `make install` / `install.sh`: build in release mode and install `duohive` and the `dh` alias to `~/.local/bin` (or `PREFIX`); `make uninstall` removes them.

- Cargo workspace with seven crates, a pinned toolchain, shared lints and the Apache-2.0 licence.
- Makefile with `make check` as the local gate, plus cargo-deny and typos configuration.
- CI on Linux and macOS against tmux 3.2a and the latest tmux release.
- Contributing guide, code of conduct, security policy, issue and pull request templates, and Dependabot configuration.
- Phase 1, the core loop: an org of teams, roles and agents in `org.toml`, edited in the app or by hand (a broken hand edit is never overwritten).
- Agents on Claude Code and OpenCode, each in its own tmux window on DuoHive's own server, started and stopped from the TUI; stopping a waiting agent sends no keys, so its open prompt is never answered.
- Live states from each CLI's hooks (`duohive hook`), with screen reads where no hook exists; quiet, errored and Needs you; the last reply under each agent.
- Quitting leaves agents running; the next start reconnects and replays hooks fired while DuoHive was closed. A second instance on the same data directory is refused.
- `duohive bench` measures CPU, memory and hook latency with fake agents.
