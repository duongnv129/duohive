# DuoHive — Technical Design

**Owns:** how DuoHive is built: architecture, data model, protocols, CLI adapters, errors, tests, benchmarks and release.
**Does not own:** what it must do and why (the [PRD](../product/prd.md)), how screens look (the [UI/UX spec](../ux/ui-spec.md)), or build status ([plans/status.md](../plans/status.md)). Read those first.
Living document, edited in place; see [where each kind of fact lives](../README.md#where-each-kind-of-fact-lives).

---

## 1. Summary

DuoHive is a Rust app built on Ratatui. For v1 it runs as **one process**, organised in clean layers so its core can later move into a background service without a rewrite.

- **Agents:** each agent runs in its own window on a **dedicated tmux server** (`tmux -L duohive`), so it survives DuoHive closing.
- **Status:** status arrives as **events** rather than through per-agent polling.
  Exact states come from each CLI's own hooks; tmux reports activity through one control-mode connection; a screen is read only after its activity settles.
- **Memory:** only the agent you are watching is decoded as a full terminal screen, so DuoHive stays light from 10 to 100 agents.

## 2. Decisions

| Topic | Decision | Why |
|---|---|---|
| Language and UI | Rust + Ratatui (crossterm backend) | Smallest footprint and fastest start-up among the options measured |
| Agent runtime | tmux, on DuoHive's own socket (`tmux -L duohive`) | Agents outlive the app and can be attached from any terminal; a proven model |
| Process model | One process in v1; core behind a command/event boundary | Simple to ship; the boundary becomes a socket when the core moves into a background service |
| Status | CLI hooks, then tmux activity, then a screen read on settle | Exact where possible, cheap at scale, honest (`~`) where guessed |
| Concurrency | tokio; the core is one task that owns all state | Commands are processed in order, with no locks in business logic |
| Storage | `org.toml` for the org; `settings.toml` for personal settings; SQLite (WAL) for live state | The org stays shareable and hand-editable; live state stays local |
| Supported CLIs | Claude Code and OpenCode in v1; Codex is deferred to after v1 | Two CLIs done well before a third; each CLI is one adapter behind the `CliAdapter` port, so adding Codex later changes no other layer |
| Agents' tools | MCP through a `duohive mcp` helper per agent, authenticated by a per-launch token | Every supported CLI speaks MCP; the helper finds DuoHive by socket |
| CLI settings | Hooks, MCP and instructions passed per launch | The user's global CLI configuration is never modified |
| Approvals | DuoHive never auto-approves a CLI prompt and passes no auto-approve flags of its own. One narrow exception: each launch pre-approves DuoHive's own MCP tools only (§6.2), none of which commits, pushes, merges, publishes or deletes; every prompt for the agent's own work is untouched, and global config is never touched | Commit, push, merge, publish and delete wait for the user, for every agent (PRD) |
| Permission prompts | `--dangerously-skip-permissions` and `--allow-dangerously-skip-permissions` are never allowed: validation refuses them on any flags field, Duo's proposals get `invalid_change`, and the Claude Code launch refuses them | Agents without prompts defeat the approvals DuoHive is built around |

## 3. Architecture

```
            ┌───────────────────────── duohive (one process) ─────────────────────────┐
  You ────► │  TUI (Ratatui)            MCP endpoint (agents' tool calls)             │
            │      │  commands ▲ events      │ commands ▲ results                     │
            │      ▼           │             ▼          │                             │
            │  ┌──────────────────────── Core (engine) ────────────────────────────┐  │
            │  │ Org model · Agent lifecycle · Status engine · Inbox · Duo actions │  │
            │  │ Worktrees · Approval cards · Duo chat                             │  │
            │  └───────┬──────────────────┬────────────────────┬───────────────────┘  │
            │          ▼                  ▼                    ▼                      │
            │   Runtime port        CLI adapter port      Storage port                │
            │   (tmux impl)         Claude·OpenCode       (SQLite + TOML)             │
            └──────────┬──────────────────┬────────────────────┬──────────────────────┘
                       ▼                  ▼                    ▼
               tmux -L duohive     agent CLIs and hooks   ~/.config, ~/.local/share
```

### 3.1 Layers

Dependencies point inward only:

| Layer | Holds | Must not know about |
|---|---|---|
| **Core** | Org model and inheritance, agent lifecycle, status engine, inbox, Duo's actions and chat, approval cards, worktree rules, task-to-role picking | tmux, terminals, SQL, the TUI, MCP |
| **Ports** (traits in core) | `Runtime`, `CliAdapter`, `Store`, `Clock`, `Ids`, `DirProbe`, `Notifier`, `Git`, `PaneView`, `SessionCatalog` (§5.6) | Any implementation |
| **Adapters** | tmux runtime and pane view, the two CLI adapters (Claude Code, OpenCode), SQLite and TOML store, system clock, desktop notifier (`osascript` on macOS, `notify-send` on Linux), git via the `git` binary | The TUI |
| **Interfaces** | TUI; MCP endpoint | Each other |

- **`Ids`** makes per-launch tokens, and **`DirProbe`** reports whether a directory is a git repository, exists, or is missing (for validation; the core does no I/O). Both came in phase 1.
- **Directory suggestions (UI §4.4.1).**
  `DirProbe` gains `list(parent, prefix) -> Vec<DirEntry>` (`DirEntry { name, is_git }`): the sub-directories of `parent` whose name starts with `prefix` (ignoring case), hidden ones only when `prefix` starts with `.`, sorted by name, symlinks to directories followed, at most 500 entries read and 50 returned;
  any I/O error gives an empty list.
  `FsDirProbe` (`crates/duohive/src/real_ports.rs`) reads one directory with `read_dir` and checks `<entry>/.git` for each returned entry.
  `duohive-tui` expands `~` with the form's `home`, splits the typed text at its last `/`, and calls `list` on each edit, as it calls `probe` for the `✓` / `✕` note, so the call is synchronous: one bounded directory read per edit, never on focus or redraw.
  The popup is a `Dropdown`-style state on the Directory field (rows, highlight, open); `FakeDirs` in `testkit` gets canned listings.
  A slow network mount can stall one frame per keystroke; accepted, and to be moved off the UI thread if a trial shows it.
- **Text editor (UI §4.4.3).**
  One component, `TextEditor` in `duohive-tui`, holds a multi-line text, its cursor and its scroll. Its hosts give it the rectangle it is drawn in with every key, paste, click and draw, so input and drawing never disagree about where a row wraps.
  - **Text** is a `LineEdit`: `wrap(cells) -> Vec<Range<usize>>` gives the grapheme ranges of the rows (breaking at `\n` and at the last space that fits, else mid-word), and the vertical, line and click moves work over those rows.
    The cursor is a grapheme index, so a new width moves nothing in the text.
  - **Scroll** is the first row shown, clamped on every action and every draw so that the cursor's row is in view.
  - **The box** (`render/text_box.rs`) draws the border, title, counter and text the same way for every host, and says which cells hold the text.
  - **Hosts:** a form's prompt field, `GiveWork.task` and first-run setup's Role prompt each hold a `TextEditor` and keep `tab`, `esc`, `ctrl+s` and the question about discarding to themselves.
    Each host has one layout function, which gives the box the rows its text needs up to what the screen leaves; drawing, keys and the mouse all call it.
  - **Width** (UI §4.4.1) comes from one function of the screen, `min(columns - 4, 120)`, which every host's layout function calls.
    Fields are laid out for 80 columns (72 in first-run setup); `Directory` and `Flags` are drawn wider by what the frame has beyond that.
  - **A form taller than the screen** (`render/form_layout.rs`) shows a window of its rows that contains the focused field, with the button row pinned under it; it has no scroll state of its own.
- **The new-line key.**
  `ActionId::NewLine` (`new_line` in `[keys]`, default `shift+enter`) has a context of its own, and `alt+enter` is read as the same action always.
  A terminal reports `shift+enter` apart from `enter` only when asked: DuoHive pushes the kitty protocol's `DISAMBIGUATE_ESCAPE_CODES` and `REPORT_ALTERNATE_KEYS` (the shifted character, so `alt+?` reaches an agent as typed) with its other input modes and pops it wherever it turns them off (exit, panic, `$EDITOR`).
  A terminal without the protocol ignores that, so the input thread asks once at start-up whether it is supported (the first frame does not wait for the answer), and the hints name `alt+enter` until the answer is yes.
  Typed to an agent, the action is sent as `C-j`, which both CLIs take as a line break in their input box; every other key is sent as before, a plain `enter` included.
- **`PaneView`** (phase 2) is the live terminal of the selected agent, and bypasses the engine:
  - **Wiring:** the port (traits and data only) is implemented in `duohive-tmux`, and the binary hands it to the TUI as `Arc<dyn PaneView>`.
    Raw bytes never pass through the core's single task.
    The engine still receives `ViewAgent`.
  - **Binding:** `open` returns a `StreamId` bound to the window open at that moment (its pane id, which tmux never reuses within a server).
  - **Typing from a click or `enter` (click-to-type):** starting Typing needs the agent's live terminal to be showing (`live_agent` equals the agent).
    When it isn't yet, the TUI keeps a `typing_wanted` agent name in `UiModel`; `LiveView` turns it into Typing when that agent's first `Reset` arrives, and a change of selection, focus pane, zoom, dialog or menu drops it, as does the agent stopping.
    While it is set, keys that would be DuoHive's own single-key actions are ignored (not buffered) and the footer reads `opening <agent>…`;
    `esc`, `tab`, `shift+tab`, the arrows (`←` and `→` are unmapped in the agent pane, so `unmapped_key` handles them) and any new mouse press cancel it;
    `Live::sync` drops it when no stream can open for the selected agent.
    `q` and `ctrl+c` are ignored too.
    The agent pane's own `enter` does not set it (it shows `<agent> isn't ready yet`).
    The press selects and focuses; Typing starts on release, after the drag and selection handlers have had their say.
    The intent (`ClickIntent`) exists only for a press inside the agent pane (`click_intent`): a press on an org or Needs you row selects and focuses that pane and sets no intent, so the arrow keys keep moving the selection; `enter` on a row still requests Typing.
    It also keeps the terminal's rectangle and the cell pressed; if both are the same on release, `UiEffect::Click` goes to `Live`, which sends it only when that agent is shown live, not scrolled back, and its CLI has mouse reporting on.
    A press records them only while `live_agent` is that agent, and closing or replacing the stream clears them.
  - **A drag on the live terminal** goes to Claude Code when its mouse mode reports movement (1002 or 1003) and the agent is not waiting; `Live` publishes the mode to `UiModel` with `live_agent`.
    OpenCode never gets one: it acts on the release, so a drag can answer its permission prompt, and its hooks do not always report that it is waiting.
    The CLI is the one the session was launched on (`AgentView::cli`), since an edit to the org applies on the next start; an unknown one gets no drag.
    The state counts only when the drag starts, so a drag under way always ends with its release.
    The press is sent with the first move to another cell, so a click stays one command; then one `PaneInput::Drag` per cell entered, clamped to the terminal, and the release.
    The drag is handled before menus and dialogs, so its release is never lost there.
    The tmux view's worker remembers the cell of a press not yet released, and sends the release itself when it closes the stream: input still queued when a stream is dropped may be discarded, so the TUI cannot guarantee it.
    Dropping the view closes the stream, then waits until tmux has answered every line sent, for at most 1 s, since DuoHive may exit right after.
    A press past column or row 223 for a CLI without SGR can't be named, so that whole drag stays with DuoHive.
    Any other CLI's text is selected by DuoHive, in lines of the scrollback snapshot rather than screen cells, and read from the snapshot.
    Over SSH the drag stays with DuoHive, whose OSC 52 copy reaches the user's terminal; a CLI's own does not pass through the view.
  - **Keys never reach a newer window:** `send` and `resize` take that id, and fail with `ViewError::Closed` once that window is gone.
  - **The tmux path** is in §4.3 (spike S3).

### 3.2 Command/event boundary

- **Interfaces send commands to the core:** `GiveWork`, `StartAgent`, `StopAgent`, `ViewAgent`, `SendMessage`, `ChatToDuo`, `AssignToRole`, `ProposeOrgChange`, `ApproveCard`, `RejectCard`, `Typing`, `Tool`, `EditOrg`, `NewOrgFromTemplate`, ….
  Duo's `ProposeOrgChange` arrives as a `Tool` call.
- **The core publishes events:** `AgentStatusChanged`, `LastReplyChanged`, `MessageQueued`, `MessageDelivered`, `MessageDropped`, `MessageRefused`, `InboxChanged`, `CardRaised`, `CardAnswered`, `ChatLine`, `RoleAssigned`, `AssignRefused`, `ToolResult`, `OrgChanged`, `NeedsYouChanged`, `Alert`, …
- **No interface calls another:** the TUI renders events; the MCP endpoint turns tool calls into `Tool` commands and awaits the `ToolResult` with the same call id. No channel travels inside a command.

Commands and events are plain serialisable enums. When the core moves into a background service, this boundary becomes a local socket, and nothing else changes.

### 3.3 Concurrency

- **Runtime:** one tokio runtime.
- **The core:** a single task that owns all state, receives commands and adapter events on channels, and handles them one at a time.
  Its timers (quiet threshold, settle, worktree re-checks) run on one timer wheel, not per agent.
- **Adapters:** each runs as its own task (the tmux control connection, the hook listener, the MCP listener, git checks) and talks to the core only through channels.
- **The TUI:** runs on its own task. It draws on change only, capped at 30 frames a second, and draws nothing when idle; the working spinner (4 fps, on-screen rows only) is the one exception.

### 3.4 Workspace

| Crate | Contents |
|---|---|
| `duohive-core` | Domain, ports, engine. No I/O |
| `duohive-tmux` | `Runtime` over tmux (control mode, windows, no-output silencing, activity polling); `PaneView` over a second control client (the viewed pane's stream, §4.3) |
| `duohive-cli` | `CliAdapter` for Claude Code and OpenCode; the session readers behind `CliAdapter::list_sessions` (§5.6) |
| `duohive-store` | `Store` over SQLite, `org.toml` and `settings.toml` |
| `duohive-tui` | Ratatui views, input, layout |
| `duohive-mcp` | MCP endpoint and the `duohive mcp` helper |
| `duohive` | Binary: wiring, subcommands (`mcp`, `hook`, `bench`), start-up |

The crate boundaries make the inward-dependency rule a compile error to break.

## 4. Status pipeline

### 4.1 Sources, best first

| Source | Mechanism | Gives |
|---|---|---|
| **1. CLI hooks** (exact) | Each launch passes the CLI's hook settings. Every hook runs `duohive hook <agent> <event>`, which reads the JSON payload from stdin (Claude Code's hooks and DuoHive's OpenCode plugin both write it there), authenticates with the session's token (§6.1), and writes one line to `run.sock` (or to the database when DuoHive is closed) | Started, working, waiting for approval, turn finished, ended, and last-reply data where the payload carries it |
| **2. tmux activity** | One control-mode connection to `tmux -L duohive`. Its panes are silenced with the client flag `no-output` (`refresh-client -f no-output,ignore-size`, chosen by spike S0, followed by `refresh-client -C 160x48` so tmux 3.2a doesn't size windows from the control client; it covers new windows with no per-window command, and silences every pane on the connection; the live view of the selected pane takes its own path, a second control client, §4.3 and spike S3), so they send no `%output`. Activity comes instead from one `list-windows -F '#{window_id} #{window_activity} #{pane_dead} #{pane_dead_status}'` a second over that connection, for all agents at once (one window per agent, so `#{window_activity}` is the agent's); an agent's activity changed when its value differs from the previous reply. A CLI killed by a signal leaves `#{pane_dead_status}` empty (spike S1): it has no exit status, and is errored "exited unexpectedly" | Activity times, which feed "quiet" and trigger settle reads; pane deaths with exit status, or none for a signal death |
| **3. Screen read on settle** (`~`) | When an agent's activity time hasn't changed for one report period, read that one pane once (`capture-pane`) and apply the adapter's screen rules | States a CLI does not report (marked `~`), and the last-reply line where no hook carries it |

- **Spike S0** (`docs/plans/spike-report.md` S0): format subscriptions (`refresh-client -B`) did report for silenced panes at 100 windows, about once a second, with the same delay as polling (median 0.47–0.57 s), but their reader cost more CPU than the one-a-second `list-windows` at 100 noisy windows on both tmux 3.2a and latest, so the poll is the mechanism.
  `no-output` beat paused flow control on tmux server + reader CPU and needs nothing per new window.
  A closed window is reported as `%unlinked-window-close @N` (not `%window-close`), and is also absent from the next reply.
- **Start-up:** git checks (worktree merges, directory checks for git repos) run after the first frame, so they never delay it.

### 4.2 Status engine

A state machine per agent.
A hook event moves it exactly; a settled screen read can move it only where the adapter has no hook for that transition, and marks the result `~`.
One exception: while an agent is waiting, a settled screen read applies whatever the hook coverage (at rest → finished or idle, busy → working), because Claude Code hooks no answer to an approval prompt (spike S1: a declined prompt fires no hook, and an accepted long-running tool fires its next hook only when it ends).
OpenCode reports the answer (`permission.replied`, spike S2), where the exception is harmless.

| From | Event | To |
|---|---|---|
| stopped | Give work, `enter` (start or resume), your `@` message, `start_agent` | starting |
| errored | Give work, `enter` (start or resume), your `@` message, `start_agent` (`s` on an errored agent stops it) | starting |
| starting | The CLI is ready and has a task | working |
| starting | The CLI is ready with no task (`enter`) | idle |
| starting | Launch fails: CLI missing, pane dies, or not ready within the timeout | errored |
| starting | A start-up prompt (workspace trust, login) before any hook | waiting |
| working | The CLI asks for approval or input | waiting |
| waiting | The user answers | working |
| waiting | The turn ends after the user declines | finished (idle for Duo) |
| working | Turn ends (any agent but Duo), with no session goal active (§5.9) | finished |
| working | Turn ends (Duo) | idle |
| finished | The user selects the agent (`ViewAgent`) | idle |
| finished, idle | New work taken: a `busy` or prompt-submit hook after a task or message is typed in as the next turn, or a `~` busy read where the CLI has no busy hook. The paste alone moves nothing: the agent stays at rest, with the delivery pending, for at most 5 s. Where the adapter has a dialog check (OpenCode, §5.5), a dialog that stays open or opens during the paste fails the paste, nothing is submitted, and the task is reported not taken | working |
| finished, idle | A turn the user typed straight into the pane | working |
| any running state | The CLI reports that the turn failed (OpenCode's `session.execution.failed`: a provider or API error); the session stays up in its pane | errored |
| any running state | Unexpected exit (non-zero status or no status (killed by a signal), or a zero status without the CLI's end hook when the CLI has one; a CLI with no end hook that exits 0 is stopped) | errored |
| any running state | Stopped by the user or Duo, or a normal exit | stopped |
| errored | Stopped (`s`, or by Duo) | stopped |

- **Quiet:** an overlay flag on working and starting only.
  It is set when an agent has had no activity and no hook event for the quiet threshold (default 5 minutes, from `settings.toml`), and cleared by any activity or hook.
  A waiting agent stays waiting.
- **Needs you:** waiting agents, quiet agents, errored agents, and every pending card (`CardRaised` adds it, `CardAnswered` removes it).
  A card row is Duo's, in state waiting, with the time the card was raised, the card's summary as its excerpt and the card's id; the TUI words it approval.
  Ordered oldest first by the time each entered its state (a card by when it was raised); ties keep agents by name, then cards by id.
- **Alert triggers:** an agent enters waiting, errored or quiet; a card is raised; an agent other than Duo enters finished.
  One `Alert` per agent per state change; the alert kinds can be turned off in Settings.
  A card's alert follows the needs-you toggle (`settings.alerts.needs_you`), titled `Duo needs you`, with the card's summary as its body.
  Clicking an alert selects the agent where the notifier reports clicks (`notify-send --action` on Linux); `osascript` notifications on macOS can't, so there the alert only informs.
  When no notifier is found, the TUI shows a footer note instead.

### 4.3 Cost at scale

- **No per-agent polling:** one activity query a second covers every agent (spike S0: about 0.2–0.3 % of a core in the reader at 100 windows).
- **One pane stream, the viewed one (phase 2, spike S3):** the main connection stays `no-output`, so it carries only command replies and the once-a-second activity poll (`no-output` has no per-pane exception, spike S0).
  - **The viewer:** the agent pane's live view (`PaneView`, §3.1) uses a second control client, `attach-session -f no-output,ignore-size`.
  - **Opening a view** is one command line, in this order: `refresh-client -f '!no-output'` (it resets every pane's on/off state, so it comes first), `refresh-client -A '%N:off'` for every other pane, `-A '%P:on'` for the viewed pane, then `display -p '#{cursor_x} #{cursor_y} #{cursor_flag} #{alternate_on} #{mouse_any_flag} #{mouse_sgr_flag} #{mouse_button_flag} #{mouse_all_flag}'` (the mouse flags) and `capture-pane -e -N -p` for the first frame (`-N` keeps the background of trailing blanks).
  - **The stream:** the `%output %P` lines after the capture's reply continue exactly where the capture ends.
  - **Keys, mouse and resizes:** `send-keys -t %P`, `send-keys -H -t %P` for wheel events, clicks and drags already encoded as SGR or X10 bytes (a click's press and release in one command; an X10 click past column or row 223 is dropped, since its bytes can't name the cell), and `resize-window -t @W`, over the same connection.
    They fail once the window is gone.
  - **A window added while viewing** is turned `off` on its `%window-add`.
  - **Closing:** `refresh-client -f no-output`.
  - **Cost:** about 0.1 % of a core, with keystroke echo at a p95 under 2 ms, at 100 noisy windows on tmux 3.2a and latest.
    A 50 ms `capture-pane` timer cost about 15 times as much, with its p95 at about 50 ms.
  - **Scrollback:** read once on request (`capture-pane -e -p -S -2000`, 12–23 ms at 100 noisy windows), never on a timer.
- **Bounded reads:** a busy agent redrawing a spinner many times a second costs one screen read after it settles.

**Latency budget** (PRD: reported states under 1 s at 10 agents and under 2 s at 100; screen-read states under 2 s):

| Path | Expected |
|---|---|
| Hook → status on screen | < 50 ms |
| Activity settles → read → status (`~`) | about 1–1.5 s (one or two report periods, plus the read) |
| Quiet | the threshold |

## 5. Agents and CLIs

### 5.1 Launch path

The same path serves you, Duo, and a task given to a role. Giving work depends on the agent's state:

| State | Giving work |
|---|---|
| stopped, errored | A fresh launch, below |
| finished, idle | The task is typed into the existing session as its next turn (through the same paste path as inbox delivery, §6.3); it runs where the session already runs, whatever the Run choice. It counts as taken only when the agent leaves rest (§4.2). Until then the agent shows the delivery as pending and a further Give work is refused (`<agent> is still taking the last task`). With no sign within 5 s, or when the paste fails, the engine reports the task not taken and the TUI offers it again. While a delivery is pending on an agent with no busy hook, each new activity also reads the screen at once, since a turn's output rarely settles. For OpenCode the paste is preceded by `Escape` and the 150 ms key pause (§5.5) |
| starting, working, waiting | Refused; the caller is offered "send as message instead" (§6.3). A starting agent already carries its launch task, and a paste sent before the CLI's input box exists is lost |

A fresh launch:

1. **Resolve settings:**
   - **Prompt:** stacked as org, then team, then role, then agent, each under a heading naming its level. An agent's own prompt used as its session goal is left out of the stack (§5.9).
   - **Directory, CLI, flags, model, effort, worktree default:** the nearest value up the tree wins, ending at the org defaults in `org.toml`.
2. **Choose where it runs:** the agent's directory, or a new worktree (§5.3).
   A new worktree needs the agent's directory to be in a git repo (`new worktree needs a git repo; <dir> isn't one`); the launch waits for git to create it, then runs there (`LaunchSpec.cwd`), and the session row records the worktree's task so a restart still knows it is in use.
3. **Build the command:** `CliAdapter::launch(spec)` produces the command line and environment:
   - the standing instructions, the hooks, the MCP config and the model and effort;
   - any extra flags (the Claude Code adapter refuses a spec whose flags hold `--dangerously-skip-permissions` or `--allow-dangerously-skip-permissions`: `LaunchError::Invalid`, and the agent ends errored with that reason);
   - the task as the first prompt, if there is one (starting by hand gives none, or the agent's session goal, §5.9);
   - `DUOHIVE_TOKEN=<per-launch secret>` (§6.1).
4. **Start the window:** `Runtime::start` opens the agent's window on `tmux -L duohive`, a server DuoHive starts with `-f /dev/null` and `default-shell /bin/sh`, so the user's tmux config (hooks, `destroy-unattached`) and a non-POSIX login shell can't break replies or the launch script (the cost: attaching users get stock key bindings);
   the agent becomes `starting`, and its first hook moves it on.

### 5.2 CLI adapters

| | Standing instructions | Hooks | MCP | Model, effort | Duo's chat replies (§6.5) |
|---|---|---|---|---|---|
| Claude Code | `--append-system-prompt` | per-launch `--settings` file (`SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PermissionRequest`, `Stop`, `StopFailure`, `SessionEnd`) | `--mcp-config <run>/mcp.json` (stdio `duohive mcp`) | `--model`; `--effort` | `last_assistant_message` in the `Stop` payload; the transcript at `transcript_path` as fallback |
| OpenCode | the stacked prompt in `<run>/instructions.md`, whose path the per-launch config file named by `OPENCODE_CONFIG` (merged over the user's config) passes in the plugin's `options`; the plugin adds it in its `context` session hook | DuoHive's JS directory plugin, loaded from that file (`plugins: [{"package": "file://<run>/opencode-plugin", …}]`, the directory holding `index.js`), in a launch run with `--standalone`; it runs `duohive hook` with a trimmed JSON payload on stdin (`plugin.updated` plus 1.5 s or the first turn, `session.execution.started`, `permission.asked`, `permission.replied`, `form.created`, `form.replied`, `session.execution.succeeded`/`.failed`/`.interrupted`, its cleanup at shutdown), and its `evaluate` permission hook makes `edit` and `shell` ask where they would be allowed (§2 approvals) | `mcp: {duohive: {type: local, command: [<exe>, mcp], enabled: true}}` in the same per-launch file (checked on 2.0.29) | `model` in the file as `<provider>/<model>#<effort>`; an effort with no model is left out | `duohive_last_reply`, added by the plugin to the turn-end payload from `session.text.ended` events |

- **v1 CLIs:** Claude Code and OpenCode only. Codex is deferred to after v1; it would be a third adapter with its own spike.
- **Spike first:** each mechanism is verified by a short spike against the pinned CLI version before its adapter is written (S1 Claude Code, S2 OpenCode).
  Where a mechanism is missing, the fallback is a temporary instructions file in the run directory, never the user's global configuration.
- **Spike S1 (Claude Code 2.1.288):** every mechanism above is a per-launch flag, so no fallback file is needed.
  Three gaps are covered by other sources: an approval answered "No" ends the turn with no hook (a screen read on settle finds the agent at rest; while waiting, screen reads apply whatever the hook coverage, §4.2);
  the workspace-trust dialog in a directory Claude Code has not seen appears before `SessionStart` (a screen rule marks the agent waiting `~`, and the user answers it);
  a crash fires no `SessionEnd` (the pane death, with no exit status for a signal death).
  Claude Code has no non-interactive model listing (its `/model` picker saves the pick as the user's default, so DuoHive never drives it).
- **Spike S2 (OpenCode 1.18.34; superseded for 2.0 by the addendum below):** no fallback file is needed beyond the per-launch config and the plugin, both in the run directory.
  OpenCode has no command hooks, so DuoHive's plugin maps bus events: the first `catalog.updated` after it loads, or the first prompt's event (`session.created` or `chat.message`) if that comes first, or 3 s after load → `session-start` (OpenCode's `session.created` waits for the first prompt, and the plugin's own load comes about 0.8 s before the input box is drawn: a paste then was lost, one after the first `catalog.updated` was not), `session.status` busy and `permission.replied` → `busy`, `permission.asked` → `needs-input`, `session.idle` → `turn-end` (also after a rejected approval), `dispose` (on `/exit`) → `session-end`.
  Unlike Claude Code, the user's answer to an approval prompt is reported.
  The plugin must deliver hooks in event order (unordered spawning let a `busy` arrive after `turn-end`) and send `busy` only on change, and it must never disturb OpenCode: its hooks return at once and queue each delivery on one internal ordered chain;
  spawn errors (a missing exe throws synchronously), rejections and non-zero exits are caught and dropped, never thrown into OpenCode;
  the child's output is ignored; a hung delivery is killed after 10 s (a loaded machine can take seconds to start one, so a shorter limit dropped real hooks; deliveries stay serial) and the chain goes on;
  `dispose` waits at most 1 s for the chain, then sends `session-end` with a bounded synchronous spawn.
  A crash fires no `dispose` (the pane death, as for Claude Code).
  The task is passed as `--prompt=<task>` (the positional argument is the project directory, so no `--`).
  OpenCode's default `build` agent allows every tool without asking (`"*": "allow"`), so with the user's defaults file writes and shell commands do not prompt.
  **DuoHive makes `edit` and `bash` ask in every OpenCode launch**, because the PRD's rule that commit, push, merge, publish and delete wait for the user, for every agent, through each CLI's own prompts, is otherwise unmet on OpenCode's defaults.
  It does so in the plugin's `config` hook, not with a static `permission` key: a static key replaces the user's value for that key (spike S2: a user's `"edit": "deny"` became `ask`, and a `bash` pattern object lost its `rm *` deny), while the hook only ever tightens: for each of `edit` and `bash` it gathers the user's rules for that key (last match wins, per pattern for an object) into one key written last in each agent's block, after any `"*"`.
  The guarded `"*"` is raised from `allow` to `ask` (and added as `ask` when absent, unless the agent's built-in rules restrict the key); the user's specific patterns are kept as written, `allow` included, just as Claude Code honours the user's own allow rules.
  So every `deny`, `ask` and pattern survives, anything the user did not allow by name asks, and this holds for any key order.
  It guards only the agents it composes, so DuoHive launches OpenCode with `--agent build` unless the user's flags pass `--agent` (an explicit choice), and a configured `default_agent` is otherwise ignored.
  Tested against simulated user configs (a property test: the decision after is never looser than before) and live (a write prompted).
- **Spike S2 addendum (OpenCode 2.0.29, S2.14):** OpenCode 2.0 loads a plugin only as a directory with `index.js` whose default export is `{ id, setup(ctx) }`;
  `setup` runs in the launch's server child, and the cleanup function it returns runs at shutdown (also after a `kill -9` of the TUI), where a synchronous spawn still works.
  **`--standalone` is required:** without it the TUI uses the user's shared background service, which never reads `OPENCODE_CONFIG`, and every hook is lost.
  `--model` and `--agent` are refused (`Unrecognized flag`), so the model goes in the config, `default_agent: "build"` too (unless the user's flags pass `--agent`, passed through as written), and `--prompt=<task>` is unchanged.
  The `instructions` key is not applied, so the plugin reads the file named in its `options`.
  **Effort rule:** 2.0 has effort only inside a model (`provider/model#variant`), so with an effort and no model the effort is left out.
  The plugin maps events from `ctx.event.subscribe()`: `session-start` 1.5 s after the first `plugin.updated` (no event follows the input box, which draws about 0.7 s after it; a paste at `plugin.updated` was lost), at the first `session.execution.started`, or by a 3 s fallback timer, and always before any other delivery;
  `session.execution.started`, `permission.replied` (not a reject) and `form.replied` → `busy`;
  `permission.asked` and `form.created` (the question tool) → `needs-input`;
  `session.execution.succeeded`, `.interrupted` and `.failed` (with its error) → `turn-end`, carrying the last assistant message's `session.text.ended` parts in ordinal order;
  the cleanup → `session-end`.
  Sessions created with a `parentID` (subagents) are ignored.
  Approvals: the `evaluate` hook sees each request's final effect and raises `allow` to `ask` for the `edit` and `shell` actions, never loosening anything except that, from phase 3, it allows the `duohive` server's own tools (§6.2);
  the `save` patterns of a request answered "Always allow" are remembered, so it is not raised again.
  The 1.18 `config` composition is gone.
  The never-disturb rules carry over (serial chain, 10 s kill, nothing thrown, argv spawn, trimmed payloads).
  The cleanup kills a delivery still running and drops queued ones before `session-end`.
  **Failed turn:** the adapter reads a `turn-end` for `session.execution.failed` as `HookSignal::TurnFailed { reason }`, and the agent becomes errored (§4.2, §5.5); an interrupted turn is a normal turn end.
- **Model and effort lists:** read from each CLI at runtime, never hard-coded, after the first frame so start-up isn't slowed.
  They are cached in `<data_dir>/model-cache.json`, keyed by CLI and its version (a new version re-reads).
  While loading, the form shows "loading models…"; on failure, the user can type a name.
  OpenCode lists about 117 models (spike S2), so the form uses a type-ahead popup (UI §4.4.1).
  Spike S4 (30 minutes, phase 4 Task 4.5) checks `opencode models --verbose` on the pinned 2.0 before the adapter is written.
  Claude Code (S1): the model aliases and the `--effort` choices are read from `claude --help`, and any other model is typed.
  OpenCode (S2, 1.18; re-checked in 4.5 on 2.1.1, the version installed when the spike ran): `opencode models` lists `provider/model` ids, one per line (381 on that machine).
  2.1.1 has no `--verbose` flag (`Unrecognized flag: --verbose`), so a model's `variants` (its efforts) can't be read from the CLI: the effort list for OpenCode is empty and the Effort field takes typed text (to be re-checked against a build that lists variants).
- **Version check:** each adapter declares the CLI versions it was tested on.
  An untested version still runs, with a notice on the agent's row.
  The session readers (§5.6) were verified separately: session reading verified on Claude Code 2.1.316 and OpenCode 2.2.5 (spike reports R1 and R2).
  `tested_versions` is unchanged: it covers the whole adapter, not one reader.

### 5.3 Worktrees

- **Location:** `~/.local/share/duohive/worktrees/<agent>/<task-id>`.
- **Branch:** `duohive/<agent>/<task-id>`, from the base branch below.
  The task id is the slug of the task's first line, cut to 32 characters (`task` when empty), made unique among the agent's worktrees with `-2`, `-3`, and so on.
- **Base branch:** `origin`'s default branch (`refs/remotes/origin/HEAD`, else `git ls-remote --symref origin HEAD`) when the repo has a remote, else the local default branch: the first that exists of `init.defaultBranch`, `main`, `master`; with none, the check fails with `no default branch`.
  Before a check, DuoHive fetches that branch quietly; offline, it uses what it has.
  Each worktree records `created_from`, the base commit its branch was created on: a branch with no commits after it is not merged (0 files changed), never merged, so a fresh worktree is never removed.
- **Merge detection:** a normal merge when the branch tip is an ancestor of the base (`git merge-base --is-ancestor`);
  a rebase merge when every branch commit has an equivalent on the base (`git cherry`);
  a squash merge when one synthetic commit of the branch's whole change, on the merge base, has an equivalent on the base (`git commit-tree`, then `git cherry`).
- **When checked:** when the agent finishes (that agent's worktrees), after start-up (the first directory inventory, after the first frame), when the worktree list opens (`CheckWorktrees`), and every 10 minutes (a timer only while there are worktrees).
  Every worktree is checked except one being removed or one still being created (its `Created` answer owns it).
- **In use:** a worktree is in use while its agent is running and its current session was launched in it, or while the agent waits to be resumed after a restart (§5.7).
  The session row stores the worktree (`sessions.worktree`), so a restart keeps it in use; once the agent stops, the next check above decides.
- **States:** `not checked yet` until the first check;
  then, by the check: in use (whatever the merge result), not merged (with files changed), merged with uncommitted changes, merged and clean (the instant before removing), removing, or `couldn't check · <reason>` when git can't tell (an unknown result never counts as merged).
  A failed removal is kept, as `couldn't check · couldn't remove: <reason>`, and checked again; a removal a restart cut short is checked again, never assumed done.
  Each check carries the row's generation, so a late answer is never applied to a newer row with the same agent and task.
- **While reconnecting** (from start-up until the first runtime inventory): nothing is removed automatically, since a session the org no longer names may still run in a worktree.
  Such a session's worktree counts as in use, and a merged and clean result stays merged until the next check.
- **Removal:** automatically only when merged **and** clean (no uncommitted changes) **and** not in use; the worktree and its branch go.
  Everything else stays and is listed.
  By hand (`DeleteWorktree`): refused while in use (`<agent> is running in it · stop it first`); merged and clean goes with its branch; anything else needs confirming, and is then forced with its branch kept, so unmerged commits stay on it.
- **Org edits:** an agent with any worktree can't be renamed (rows, paths and branches carry its name); deleting an agent, role or team keeps its worktrees, still checked and listed.
- **One creation at a time:** from the request to git until its answer (including the retries below), `StartAgent`, Give work and `StopAgent` for that agent are refused with `<agent> is getting a worktree ready`, so the launch can't run over a stop.
  Org edits that would orphan the creation are refused too: renaming or deleting that agent (or the role or team holding it), and a reload that drops it.
  The agent keeps its state meanwhile; §4.2 has no state for this.
- **No answer:** a try with no answer from git within 120 s fails with `git didn't answer`, like any creation failure below, except that its row is kept: git may still make the worktree, and the row's checks (`couldn't check · no base commit recorded`) and `d` deal with it.
  A late answer is ignored.
- **Task ids and retries:** a branch git reports as existing is never reused or reset; the engine tries the next suffix (`-2`, `-3`, …), up to 9 attempts.
- **Creation failure:** the row is dropped; a stopped agent stays stopped and an errored one stays errored, with the error on its row (`couldn't create worktree: <e> · space`), and the task is kept for retry.

### 5.4 Task to a role

- **Free:** an agent that is stopped, finished or idle, with no delivery pending and no worktree being created.
- **A free agent takes it:** of the role's free agents, the one at rest longest (the earliest time it entered its state); ties go to tree order.
  Giving the task then follows §5.1 for that agent's state, in the agent's resolved worktree default.
  Give work's role variant may pick another free agent with `↑↓`; if it is no longer free, or is getting a worktree ready, the core refuses with `<agent> isn't free any more` and the dialog stays open with the task.
  An agent being stopped is not free.
- **Through `assign_to_role`:** the answer is `given` (with `typed_in` or `started`) or `pending` with the card id.
  A launch into a new worktree answers when the worktree is made: `started` with `worktree: true`, or `refused` "couldn't create worktree: <e>".
- **None free:** the core raises an approval card for a new agent cloned from the role.
  The agent is named by the agent-name rule (`payments-backend-1`, skipping names in use) and takes the own fields (CLI, flags, directory, model, effort, worktree, prompt) of the role's first agent in tree order.
  The card holds the task and a Run of new worktree when the clone's resolved worktree default is on, else its directory; approving it creates the agent and gives it the task with that Run, and a role deleted meanwhile is answered `approved, not applied`.
  The card is shown as Duo's, but Duo doesn't raise it, so it works while Duo is stopped or busy; the answer reaches Duo as a message from you, as for Duo's own cards.
- **Agent Squad:** this is how all its tasks flow, with worktrees on by default.

### 5.5 Stop and exit

- **Stopping:** DuoHive sends `Escape` and the CLI's own quit, then kills the window after a grace period.
  A `waiting` agent gets no keys at all, since a key could answer its open prompt (Enter often selects "Yes"): its window is killed at once.
  So is the window of an agent in any other state once its screen shows a prompt (*Open prompts* below), which is read before each key.
  A read that fails counts as a prompt, and the kill is sent again after the grace period in case the connection was down for it too.
  The agent becomes `stopped` either way.
- **Stop keys, measured** (2026-10-04, Claude Code 2.1.289 with `--model haiku`, OpenCode 1.18.34, tmux 3.7c): the runtime waits 150 ms between two keys sent in a row.
  Sent back to back, a TUI reads the keys as one burst: OpenCode took `Escape` then `/` as one Alt-key with a write approval open, so `Escape` did not decline it and `Enter` answered `Allow once` (2 of 2 runs), and it dropped an `Enter` sent with the `/exit` before it (at rest, 3 of 3 runs; a 20 ms gap was enough in 2 of 2).
  Claude Code's quit was first `C-c` `/exit` `Enter`: a turn interrupted by `Escape` before any output puts its prompt back in the input box, where `/exit` would be appended and sent as a new prompt (3 of 3 runs without the `C-c`).
  With the pauses, both CLIs exited with status 0 at rest, with a write approval open (declined, no file written) and while working; `Escape` alone declines an open approval in both.
  **Vim-safe quit** (2026-10-16, Claude Code 2.1.300, tmux 3.7c): under the user's `"editorMode": "vim"`, `Escape` only leaves INSERT, `C-c` then interrupts the turn and puts its prompt back, `/exit` typed in NORMAL edits that prompt, and `Enter` sent the edited prompt as a new turn that ran until the grace kill.
  Claude Code's quit is therefore `C-c` `i` `C-c` `/exit` `Enter`, with no editor mode forced: the first `C-c` interrupts the turn (vim) or clears the box, `i` enters INSERT (vim) or is a stray letter, the second `C-c` clears the box, and `/exit` lands in an empty INSERT box.
  A `C-c` that clears or meets an empty box arms Claude Code's "Press Ctrl-C again to exit", so where the box was already empty the second `C-c` quits it there and then.
  In both editor modes, at rest, interrupted about 0.3 s and 3 s into a turn, and with a write approval open (declined, no file written), Claude Code exited with status 0 and its end hook within 1.5 s, and no turn started after the stop.
  The kill after the grace period still covers a CLI that does not quit.
- **OpenCode update dialog** (2026-10-16, OpenCode 1.18.35): about when the session is ready, OpenCode opens an "Update Available" dialog over it, with `Confirm` highlighted; while it is open, typed and pasted text is swallowed, so a paste then `Enter` could start a self-upgrade.
  `Escape` closes it without updating.
  So a next-turn paste to OpenCode (give work and inbox delivery) first closes a dialog on the screen with `Escape`, followed by the 150 ms key pause; deliveries happen only at rest, where `Escape` interrupts nothing.
  With no dialog, no `Escape` is sent: it could meet a prompt as it opens (*Open prompts* below).
  Checked live: with the dialog open, the dialog closed, the task ran as a turn (busy hook, reply) and `opencode --version` was unchanged; with no dialog, a second delivery ran the same way.
  A launch task is passed as `--prompt=` and is not typed, so the dialog does not touch it.
  OpenCode 2.0.29 showed no such dialog (S2.14); the `Escape` stays as a guard for a dialog.
  **Dialog check** (2026-10-17, friction entry 6): the dialog can also open just before the paste, for a delivery right after launch.
  An adapter may give a dialog check (OpenCode only: a top line with a title, a gap, then `esc`, as in the recorded `/status` dialog, or "Update Available" anywhere).
  With one, the runtime reads the screen, waits 150 ms and reads it again, and sends `Escape` while a dialog shows, 3 sends at most; if it is still open, nothing is pasted and the paste fails (`PasteFailed`, "a dialog stayed open").
  After the paste and a 150 ms pause it reads the screen again: a dialog there gets `Escape` and never `Enter`, and the paste fails ("a dialog opened during the paste").
  Either failure becomes `GiveWorkNotTaken`, and the TUI offers the task again.
  What remains is one tmux round trip between the last read and `Enter`.
  The real "Update Available" dialog has no recorded fixture yet.
- **Open prompts:** whatever state an agent is shown in, DuoHive types nothing while its screen shows a permission prompt or a question, since any key could answer it.
  The state can be wrong: an OpenCode subagent started in the background asks after its parent's turn has ended, and the plugin ignores subagent sessions (§5.2), so the agent still reads finished.
  Measured (2027-01-02, OpenCode 2.7.0): `Escape` on that prompt opened "Reject permission", the task was pasted into it as the note to the subagent, and `Enter` refused the command (8 of 8 runs, 6 of them with a second prompt waiting; none approved).
  Claude Code 2.1.358 shows a background agent's prompt the same way, but its hook makes the agent `waiting`.
  - **The check** is `CliAdapter::question_check`, which goes with every paste, interrupt and stop.
    OpenCode: a prompt's title or its line of keys, with no input box below it; under an input box only rows with the prompt's `┃` gutter count, since the others name the working directory. Claude Code: no input box, and "esc to cancel" in the last three lines, which also covers a menu left open such as `/model`.
    It is wider than the screen rules that give a state (§4.1): a false reading only holds text back.
  - **When:** right before each `Escape`, the typed `/goal `, the paste and `Enter`.
    A queued message or goal is delivered the moment a turn ends, when a subagent's prompt may be about to draw, so the screen is read twice, 150 ms apart, before the first key. The tmux buffer is loaded before the first read, so nothing slow comes between a read and its key.
  - **Then:** no more keys, not even the `Escape` a dialog gets, and the paste fails with "<agent> has a question open".
    A task becomes `GiveWorkNotTaken`, whose `question` flag tells the TUI to keep it waiting rather than open Give work over the agent; a goal stays pending (§5.9), and messages follow §6.3.
  - **What remains:** one tmux round trip between a read and its key, a prompt the CLI has not drawn yet, and a prompt whose text a later CLI version changes.
    A prompt that opens between the paste and `Enter` can leave the text in the input box, unsent.
- **Normal exit:** a CLI that exits on its own with its end hook and a zero status leaves its agent `stopped`; the next task starts a fresh session.
- **Failed launch or crash:** the agent becomes `errored`, with the reason (from the launch error, or the exit status kept by tmux's `remain-on-exit`; a CLI killed by a signal has no exit status and shows "exited unexpectedly") on its row.
  It stays in Needs you until the user gives it work (a fresh launch) or stops it.
- **Failed turn:** a CLI that reports a turn failed (OpenCode's `session.execution.failed`: an invalid key, a model outside the plan) makes the agent `errored` with `turn failed: <message> (<status>)` on its row, in Needs you, with an alert.
  The CLI session is still up, so its window stays recorded: `s` kills it and the agent is stopped, and Give work kills it before the fresh launch.
  Until then, hooks and screen reads from that session move nothing (its later hooks after a stop or relaunch carry a token no longer current), its pane's own exit is ignored, and a worktree it runs in stays in use.

### 5.6 Resume an old session

The design for the PRD's *Resume an old session*.
Build status: [status board](../plans/status.md).
Three spikes settled the CLI details below ([spike report](../plans/spike-report.md), R1 to R3).

- **The port.** The core owns the types and a port, `SessionCatalog::request(agent, cli, dirs)`, which is fire-and-forget; the answer returns as one `Input::SessionsListed` per request.
  The core builds `dirs` (each a path with the worktree task it belongs to, if any) from the agent's resolved directory and the path of each worktree row the agent still keeps (§5.3).
  `SessionInfo` holds the id, title (or first prompt), last-written time (`updated_ms`), branch (optional), size (0 when unknown), directory, the worktree task id and `in_use_by`.
  `CatalogError::Unreadable(reason)` covers an unreadable session store and a failing `opencode session list`.
  Reading is I/O, so it sits outside the core: `CliAdapter::list_sessions(home, dirs)` is the seam (its default answers `Unreadable`), implemented by the Claude Code and OpenCode adapters in `duohive-cli`.
  `SessionCatalogRunner` in the binary (`crates/duohive/src/system/sessions.rs`) runs the adapter off the core task, as the model lists are, and sends the `Input`.
  Nothing under `~/.claude` or the user's OpenCode configuration is written (AGENTS.md).
- **Commands and events.** The TUI's `enter` on a stopped or errored agent (UI §4.13) sends `ListSessions`; a `SessionsListed` with no sessions makes it send `StartAgent` at once, otherwise it opens the picker with its `＋ New session` row, which sends `StartAgent`, and `SessionsUnreadable` opens the picker with that row only.
  Duo has no sessions to list: `enter` on a stopped or errored Duo sends `StartAgent` with no `ListSessions`.
  The TUI remembers a `StartAgent` it queued until the agent's next status event or a refusal, so a second answer in that window starts nothing.
  `ListSessions { agent }` is answered by `SessionsListed { agent, sessions }` or `SessionsUnreadable { agent, reason }`.
  The engine marks each listed session `in_use_by` and keeps the last listing per asking agent;
  it sends one request per agent at a time (a repeat `r` while one is in flight sends nothing: the answer already coming serves it), and records the agent's CLI and expanded directory with the request and with the cache: an answer for an agent whose CLI or directory changed meanwhile is dropped with a note (`<agent> changed while its sessions were being read · press r again`), and `ResumeSession` drops a cache whose CLI or directory no longer matches (the usual "isn't in the list" refusal);
  `ResumeSession { agent, session_id }` resumes only an id found in that listing (OpenCode's `--session <unknown id>` silently creates a new session, spike R2), then goes through the launch path below and the usual status events.
  `ListSessions` is refused with `<agent> is running · stop it first` (no key: the core does not know the bindings; the TUI's own note adds the active Stop key) or `<agent> is getting a worktree ready` (§5.3);
  a CLI that isn't installed answers `SessionsUnreadable` with the usual `not found` text.
- **`ResumeSession` checks, in order**, each refusal a footer note: no such agent (`no agent named <agent>`);
  an id that is not a session id (`that isn't a session id`);
  `<agent> is getting a worktree ready`; `<agent> is running · stop it first`;
  an id the last listing did not return (`that session isn't in the list · open the picker again`);
  a session another agent is using (`<agent> is using this session`, checked live, not from the list);
  a kept worktree that is gone (the same "isn't in the list" text) or being removed (`<agent>'s worktree is being removed`);
  and `the org is being replaced`.
  While the CLI inventory is unknown the command is queued, as for any start.
- **Session id rule.** An id is `[A-Za-z0-9_][A-Za-z0-9_-]{0,127}`: it cannot start with `-`, so it can never be read as a flag.
  The same rule guards recording and resuming.
  It reaches a command only as one argument in `LaunchCommand.args`, never inside a shell string.
- **Recording the CLI session id.**
  `sessions.cli_session_id` (nullable, migration 8) holds the first valid id a launch reports, and a resumed launch starts with the id it was launched with.
  `CliAdapter::cli_session_id(event, payload)` reads it from the hook payload: Claude Code from `session_id` on `session-start` (the `SessionStart` hook; spike R1: after `--resume` it is the original id);
  OpenCode from `sessionID` on `busy` and `turn-end` and from `properties.sessionID` on `needs-input` (spike R3; `session-start` carries `{}`).
  So a fresh idle OpenCode session has no id until its first prompt, and becomes "in use" only then.
  A listed session is `in use by <agent>` when another agent's recorded id matches and that agent's window is still up: a running agent, or an errored one whose window is still recorded (§5.5).
  A stopped agent's row is deleted (§7), and a crash-errored agent's pane is dead (tmux's `remain-on-exit` keeps it only so the exit status can be read, §5.5), so neither counts.
  The agent's own row never marks a session in use against itself.
- **Launch.** `LaunchSpec.resume: Option<ResumeTarget { session_id, cwd }>` (serde default).
  The adapter puts `--resume <id>` (Claude Code) or `--session <id>` (OpenCode, after `--standalone`) in as two argv elements, sends no task (no `-- <task>`, no `--prompt=`), runs in `ResumeTarget.cwd`, and builds the rest as in §5.1 step 3 (hooks, token, standing instructions, MCP config, model).
  Queued messages arrive at the first rest (§6.3), as after any start.
- **Where it runs.** The session's own directory. For a kept worktree, `sessions.worktree` is set to its task id, so it is in use again (§5.3); a session whose worktree row has gone is not listed.
- **An errored agent whose CLI session is still up** (§5.5, a failed turn): the window is killed first, as `s` does, then the resume launches.
- **Written in the last 5 minutes:** the age comes from `SessionInfo`'s last-written time; the confirmation is the TUI's (UI §4.13).
- **Claude Code reader** (`claude_sessions.rs`; session reading verified on Claude Code 2.1.316, spike R1).
  The folder is `~/.claude/projects/<folder>`, where `<folder>` is the directory with symlinks resolved and every character outside `[A-Za-z0-9]` replaced by `-`; the files are `<folder>/*.jsonl` and the file stem is the session id.
  Each file is read in two bounded windows, the first and the last 256 KiB (a file of 512 KiB or less is read whole; a record cut by a window edge is dropped), never whole.
  Title: the last `custom-title` or `agent-name` record (a title the user set), else the last `ai-title` record's `aiTitle` (Claude Code's own title; repeated through a session, so the tail window normally holds the latest, and a title found in the tail window beats one from the head window), else the last `last-prompt` record's `lastPrompt` (the text Claude Code's own `/resume` shows), else the text of the last real user prompt in the windows, else, for a session of slash commands only, the last `<command-name>` as `/xxx`, else empty (the TUI shows `(untitled)`).
  Injected text is never a title: `isMeta` user records, and text starting `Base directory for this skill`, `Caveat:`, `<local-command-caveat>`, `<local-command-stdout>`, `<local-command-stderr>`, `<command-message>`, `<command-name>`, `<command-args>` or `<system-reminder>`.
  An `aiTitle` or `lastPrompt` that is empty after cleaning, or not a string, counts as absent; branch: the last `gitBranch` (`HEAD`, which Claude Code writes outside a git repository, counts as none); last-written: the file's modification time; size: the file's length.
  Titles and prompts are cleaned of control characters and escape sequences and cut at 200 characters.
  Two requested directories that map to one folder read it once, and each session goes to the requested directory equal to its recorded `cwd` (canonicalised first, so a symlink spelling still matches);
  a session whose `cwd` matches none of them ran elsewhere and is skipped, and one with no `cwd` in its head window goes to the first of them.
  A missing folder is an empty list; a folder whose non-empty files all fail to parse is `Unreadable` (an empty file is skipped, so a lone just-started session gives an empty list).
  **Known limitation:** a directory name long enough that Claude Code truncates and hashes the folder name is not matched, so its sessions are not listed.
- **OpenCode reader** (`opencode_sessions.rs`; session reading verified on OpenCode 2.2.5, spike R2).
  For each distinct requested directory it runs `opencode session list --format json --max-count 1000` in that directory (OpenCode lists a whole project, and the default cap is 100), keeps the sessions whose `directory` is one of the requested directories, merges by id, and uses `title` and `updated` (epoch milliseconds).
  The list carries no branch and no size, so those are `None` and 0.
  Each run has a 10 s timeout, bounded output, and no `OPENCODE_CONFIG`; the process group is killed on timeout.
- **Not verified** (spike reports R1 to R3): Claude Code `--resume` together with `--effort` and the `mcp__duohive__*` permission entry, with `-- <task>`, and with MCP tool loading; long hashed folder names; automatic titles of interactive Claude Code sessions.
  OpenCode: `--session` with `--prompt`, with a model and effort from the config, and with the `mcp` and `instructions` entries;
  more than 100 sessions on real data; deleted or archived sessions;
  whether a bare resume bumps `updated`; the `needs-input` payload's `properties.sessionID` (from the plugin source only);
  subagent sessions; the list on OpenCode 2.0.29.

### 5.7 Pick up after a restart

The design for the PRD's *Pick up where you left off*. `duohive-core` still does no I/O: the store and the session catalog are ports.

- **The mark.** `sessions.interrupted_from` (TEXT, nullable, migration 9) holds `working`, `waiting` or `starting` (a quiet agent is working or starting).
  It is set only by this section's rule, and a row that has it is a `stopped` row kept on purpose.
- **Setting it.** `match_windows` (start-up) used to stop a running agent whose window was gone, and the stopped row was deleted.
  Now, when the setting `resume_after_restart` is on, the agent's `cli_session_id` passes the session id rule (§5.6), and its state was working, waiting or starting, the engine stops it as before (no error, no alert) and saves its row as `stopped` with `interrupted_from` set, `window` and `token` cleared.
  Any other running agent is stopped and its row deleted, as before.
  Whether the windows went with a reboot or a hand kill is not distinguished.
- **Start-up keeps marked rows.** "Stopped means no row" (§4.1 start-up, `start_up`) gains one exception: while `resume_after_restart` is on, a stopped row with `interrupted_from` is restored as stopped and queued instead of deleted, so a second crash or reboot mid-restore loses nothing.
  A marked row is deleted, and nothing resumes, when the setting is off at that start or the org no longer names its agent.
  A marked agent keeps its `worktree` and counts as holding it (§5.3, *In use*) until its resume succeeds or is refused, so a worktree check cannot remove the worktree while the agent waits in the queue.
- **The restore queue.** When the start-up inventory has been applied (not when the runtime was lost instead), the engine queues every marked agent: Duo first, then the rest in tree order.
  It waits for the CLI inventory before it asks about the first one, then works through the queue `RESTORE_BATCH = 3` agents at a time (a named constant).
  An agent is in flight from its session request to its launch command (or its refusal); the next one starts as each finishes.
- **Per agent.**
  1. Skip it if its mark is gone (the user started it or gave it work meanwhile), the org no longer names it (deleted, or renamed: a renamed agent keeps its mark and comes back at the next start), or it is not `stopped` any more.
     The same check runs again when the listing answers: an answer for an agent that is no longer marked and `stopped` is dropped, so it never resumes it and never touches the row a newer start saved.
  2. Ask the session catalog for its sessions, as `ListSessions` does (§5.6), through the same port and the same `Input` answer, as the engine's own request.
     The user's `ListSessions` for an agent that is queued or in flight is refused with `<agent> is being resumed after a restart`.
     OpenCode starts a new session on an unknown `--session` id (spike R2), so the saved id must be found in the listing.
  3. Id found and not in use by another agent: resume it with the existing `ResumeSession` launch path, which takes the worktree back in use and records the id again.
     Its launch writes a new session row, so the mark is gone.
  4. Id not found: clear the mark, delete the row, leave the agent `stopped` with the row note `couldn't resume · session not found`.
  5. Listing unreadable, session in use by another agent, or its worktree gone or being removed: the same, with that reason in the note.
  6. The launch itself fails: `errored` with the reason (§5.5), mark cleared. Nothing is retried.
- **No nudge, no task.** The resume launch sends no task and the engine types nothing, as for any resume (§5.6). Messages queued for the agent are delivered at its first rest (§6.3).
- **The note.** The agent's row says `resumed after restart · was working` (or `waiting`, `starting`) from its launch until its next turn starts; a refusal's `couldn't resume · <reason>` stays until the agent is launched again.
  It reaches the TUI as `AgentNoticeChanged`, joined to the untested-version notice with ` · `, and is held in memory, not stored: after another restart the agent is simply resumed or not.
- **Banner.** `Snapshot.reconnecting` keeps meaning "rows awaiting the inventory" (UI §4.1.2).
  A new `Event::RestoreProgress { total, done }` drives `Resuming N agents… k done` until the queue is empty (`done == total`).
- **Setting.** `settings.toml` `resume_after_restart`, boolean, default `true` (§7).
- **View state.** Migration 9 also adds `ui_state(key TEXT PRIMARY KEY, value TEXT NOT NULL)`.
  Two keys: `folded`, a JSON array of folded `NodeKey`s, and `selected`, one `NodeKey` as JSON (`NodeKey` already derives serde).
  `Store::load_view_state` / `save_view_state` back it; the start-up `Snapshot` gains `view_state: Option<ViewState { folded, selected }>`, and `UiModel` starts with it.
  The TUI sends `Command::SaveViewState(ViewState)` after any key or mouse event that changes either, once the first snapshot has loaded the saved state, and the engine writes it (a failed write is a `couldn't save state` refusal, never fatal).
  On load, a key whose team, role or agent the org no longer has is dropped, and a `selected` that is gone falls back to Duo.
  An unreadable or invalid value is ignored (defaults, nothing shown).
  Zoom, typing mode, focus, scroll and the filter are not saved.

### 5.8 Learn from use

The design for the PRD's *Learn from your own use*. `duohive-core` still does no I/O: the digest is a pure function, and the store is a port.

- **A task** is one working period of an agent: it opens when the status engine (§4.2) moves the agent to `working`, stays one task through `waiting` (an answer returns it to `working`), and closes when the agent leaves `working` or `waiting` for `finished`, `idle`, `errored` or `stopped`.
  It does not matter how the work started, so Give work, `assign_to_role`, `start_agent` and typing all count.
  **Duo's own working periods are never recorded or counted**: Duo is the reviewer, and a review must not trigger the next one.
  `tasks(id, agent, role, prompt_version, started_at, ended_at, outcome, waits, followed_up)` (migration 10, rebuilt with `AUTOINCREMENT` by migration 11 so an id is never reused after rotation): `outcome` is `open`, `finished`, `errored`, `stopped` or `lost`; `waits` counts the entries into `waiting` while it was open.
  `role` is the role the agent was in when the task opened, written `Team › Role` (a root role is the bare name), so same-named roles in two teams stay apart and a moved agent's old tasks stay with the role they were done in; rows written before this keep the bare name.
  - **Outcomes:** `finished` covers leaving `working` for `finished` or `idle`; `errored` is an error; `stopped` is a stop by you, or by Duo through a card.
    `quiet` is an overlay, so a quiet task is still open.
  - **`lost`** is a task whose window went without a stop: DuoHive was closed and the machine restarted, or tmux died.
    It is kept but counts in no rate, so a reboot never reads as "stopped by you".
    An `open` row found at start-up is closed as `lost` if its agent is no longer running, and left open otherwise.
  - **`followed_up`** is set when you type into the agent, or send it an `@agent` or chat message, within `FOLLOW_UP_WINDOW` (10 minutes, a named constant) of its close.
    Give work, `assign_to_role` and Duo's messages are new work, not a follow-up, and do not set it.
- **Prompt versions.** `prompt_versions(hash, text, first_seen)`; `tasks.prompt_version` is the hash of the stacked prompt (org, team, role, agent) the launch used.
  Every launch passes DuoHive's instructions afresh, a resume or a restart included (§5.6, §5.7), so a resumed task records the current stack.
  The text is kept, at most 8 KiB, so Duo can show what a version said.
  The hash function is the builder's call: one already in the workspace, else a small one written in core (it needs to be stable, not secret).
- **Counters.** `usage_counters(day, feature, n)`, keyed by day and `Feature`, a fixed enum in core (screens opened, panes shown, actions used, cards answered by source).
  The TUI sends `Command::Count(Feature)`; the engine adds it in memory and writes the dirty counters every `COUNTER_FLUSH` (60 s, on the engine's existing tick, never a new wake-up) and at shutdown.
  A counter carries no content.
- **Reviews.** `reviews(id, at, tasks_since, outcome)` (reserved: the review history is read from `cards`), and `cards.review` (nullable) tags the proposals made during one.
  `cards.source` gains `review`, and `CardChange` gains `Review { tasks, rows }`; the card holds the headline figures as they were when it was raised.
- **Trigger.** When a task closes, a review card is raised if recording and `offer_reviews` are on, no review card is pending, and finished tasks since the last review (or the last Reject) reach `REVIEW_AFTER_TASKS` (20).
  Raising it never changes Duo's state (§6.2).
- **Answering the review card.**
  - **Approve:** starts Duo if it is stopped (the one exception to *a card's answer waits for a stopped Duo*), and types a fixed task into Duo as your unframed message; the review opens when that task is delivered.
    The text says to read `read_stats`, propose at most 3 changes with a `reason` that cites the figures, and not to repeat one that was rejected.
  - **Reject:** records the outcome and counts the next 20 tasks from now.
  - **The limit:** while a review is open (from the delivery of its task until that task's turn ends, or 30 minutes after delivery), Duo's proposals carry its id, and a fourth is refused with `review_limit`.
- **The digest.** `Digest` is built in core from the raw rows and daily summaries `Store::load_usage(since)` returns (a window older than the raw rows reads the summaries), and is the same value for `read_stats` and `duohive stats`.
  - Per role, agent and prompt version: tasks, rate of each outcome, median duration, waits per task, follow-up rate.
  - Flags, when a group has at least `MIN_SAMPLE` (8) tasks and a rate crosses a fixed threshold, or a version differs from the one before it by 20 points or more with both over `MIN_SAMPLE`.
  - The outcomes of past proposals (kind, approved, edited or rejected), so a review does not repeat itself.
    For an approved prompt change, the digest compares the tasks of the changed role (every role, for an org or team change) that started before the card was answered with those that started after, so no extra schema is kept.
  - The feature counts for the last 30 days.
- **`read_stats`** is Duo only and read-only, pre-approved with the other tools (§6.2): `{since_review?: bool}`, true by default: the rows since the review before the current one was answered, so the review being run sees the tasks that raised its card (the cutoff is fixed when the review opens); `false` is every retained row. Outside an open review it is refused with `no_review`: approving the review card is the consent to give Duo the figures.
  It answers the digest as JSON, cut at 16 KiB with `truncated: true`.
- **Retention and rotation.** Two tiers, so recording can never fill the disk.
  - **Raw rows** (`tasks`) are kept `usage_raw_days` (14 by default) and at most `RAW_MAX_ROWS` (100,000); whichever limit is reached first, the oldest go.
  - **Daily summaries** and the counters are kept `usage_summary_days` (183 by default, about 6 months).
    `task_daily(day, agent, role, prompt_version, n, finished, errored, stopped, lost, followed_up, waits, dur_sum, b0…b7)` has one row per UTC day, agent and prompt version.
    `b0…b7` count tasks by duration (under 1, 2, 5, 10, 20, 45 and 90 minutes, and over), and the digest reads an approximate median from them.
  - **Rotation** runs at start-up and when the UTC day changes (on the engine's tick), in one transaction: closed raw rows past a limit are added into `task_daily`, then deleted (an open row waits until it closes, and the cap is also checked at each counter flush, from an in-memory count); summaries and counters past their limit are deleted; a prompt version no row names is deleted.
    A failed rotation is retried at the next tick and never stops a task.
  - **Size:** freed pages are reused, so the file stops growing at its peak; there is no `VACUUM`, which needs free space as large as the file.
  - **Estimate**, measured on a synthetic SQLite file with these tables: a raw row costs about 85 bytes and a summary row about 125.
    10 agents at 10 tasks a day come to about 1.2 MB in all, 30 agents at 20 tasks a day about 2.6 MB, and 100 agents at 20 tasks a day about 8 MB.
    One ceiling scenario (100,000 raw rows, 100 agents on two prompt versions each, 100 prompt versions of 8 KiB) comes to about 14 MB.
    It is an estimate, not a hard bound: the agent count and the number of prompt versions are not capped, and the summaries grow with agents × versions × days.
  `duohive stats --json` prints the same `Digest` as JSON; it cannot combine with `--erase`, and `--yes` needs `--erase`.
  `duohive stats --erase` and Settings' Erase delete every row of these tables and empty the figures a review card holds (the card stays; other cards are untouched), asking first unless `--yes`.
  An erase also records its time (`usage_erased`): proposals answered before it are not part of the digest, so nothing erased reappears in `read_stats` or `duohive stats`.
  With DuoHive running, the command goes through `run.sock` (a new `kind`, `stats`), so the engine clears its unflushed counters and its open task rows too and nothing is written back, and the command prints what the engine answers once the store has committed or failed; with no socket answering it takes `run.lock` (refusing with "quit DuoHive and try again" when it is held, as it is while DuoHive shuts down) and opens `state.db` directly.
  With `record_usage` off nothing new is written, and rows already there stay until erased or past their retention (rotation still runs, so the disk stays bounded).
- **Cost.** A task row is one insert in the transaction that already stores the hook; counters are the 60-second flush.
  No thread and no timer are added, and the benchmark gate (§10) must still hold, with the flush counted in the idle CPU figure.
- **Privacy.** DuoHive sends nothing anywhere and adds no network call; rows hold no messages, replies or screens, and the file keeps its `0600` mode (§7).
  A review you approve shows the digest to Duo's model, so it reaches that CLI's model provider like anything else Duo reads.
- **Settings.** `settings.toml`: `record_usage` (default `true`), `offer_reviews` (`true`), `show_chat` (`false`), `usage_raw_days` (14) and `usage_summary_days` (183) (§7).

### 5.9 Session goal

The design for the PRD's *Session goal*. DuoHive uses each CLI's own `/goal`: it types the command and follows the result, and never judges a goal itself.
Everything measured here is in [spike G1](../plans/spike-report.md#g1-session-goals).

- **The field.** `goal` (boolean, default false) on `[[team.role.agent]]` and `[[role.agent]]` only; elsewhere it fails to parse like any unknown key.
  It is a field of `AgentDef`, not of `Fields`, so it is never inherited.
- **Splitting the prompt.** With `goal` on and a non-empty own prompt, the resolved prompt stacks org, team and role only, and the own prompt, trimmed, becomes `ResolvedAgent.goal`.
  With it off, or with an empty prompt, nothing changes from §5.1.
- **Validation** (forms, `propose_org_change` and the org file): at most 4,000 characters, Claude Code's limit, for both CLIs; and not a word `/goal` reads as a command (UI §4.4.1).
- **Saved state.** `goals(agent PRIMARY KEY, hash, state, reason)` in `state.db`, a new migration.
  `hash` is the goal text's, so a changed text is a new goal; `state` is `pending`, `active`, `ended` or `removed`.
  `ended` covers met and given up, and is the only state that keeps a goal from being set again. Stopping the agent returns an `active` goal to `pending`.
  `removed` is a goal turned off that its session may still have; the row goes once the clear is typed, or at a fresh start.
  A rename moves the row, and deleting the agent removes it.
- **Setting it.** A save that adds or changes a goal makes it `pending`; the engine then acts on the agent's state:
  - **stopped, errored:** nothing until the next launch. A launch with no task passes `/goal <text>` as the first prompt, where a task would go; a launch with a task passes the task, and the goal stays `pending`.
    The CLI has 15 s from being ready to show a goal it was launched with.
  - **finished, idle:** `/goal <text>` is pasted and submitted through the task path (§5.1), with the same 5 s sign.
  - **starting:** at the first rest, as a queued message is.
  - **How it is typed:** `/goal ` goes in as keys and only the goal text is pasted. Claude Code folds a paste of several lines into a placeholder, and a `/goal` inside one is an ordinary prompt.
  - **working:** interrupt, wait for the input box, then paste as above. The interrupt is the adapter's: one `Escape` for Claude Code, two 300 ms apart for OpenCode, whose first only asks for the second.
    With Claude Code's `"editorMode": "vim"` the `Escape` only leaves insert mode: the goal is replaced, but the running command finishes first.
  - **waiting:** held; a key could answer the open prompt. It is set once the agent leaves `waiting`.
  - **you are typing into it:** held until you stop, as for any delivery (§6.3).
- **Order:** a pending goal is delivered before queued messages.
  Only a goal saved in DuoHive, or by an approved card, interrupts a turn: tasks, messages and a goal edited by hand in `org.toml` wait for rest.
- **Clearing it:** turning `goal` off, or emptying the prompt, types `/goal clear` when the session has the goal, without an interrupt, and deletes the row; like a goal, it is held while the agent is `waiting`. The turn then ends by itself.
  A stopped agent's goal comes back with its session, so when that session is resumed it is cleared at the first rest.
- **A question DuoHive hasn't heard of yet:** neither the interrupt nor the text goes into an open prompt (§5.5).
  For a working agent, the goal or clear goes in after you answer; for one at rest, it has failed as below.
- **Resume and restart (§5.6, §5.7):** the launch passes no goal.
  An `active` goal is left to the CLI, which brings its own back, at rest (OpenCode's is paused): it goes on with the next message. A `pending` one is set at the first rest.
- **Following it.** `CliAdapter` reports `GoalSignal::{Active, Paused, Met, Ended { reason }, Cleared}`:
  - **Claude Code:** set, from the `UserPromptSubmit` hook, whose `prompt` is the `/goal` command.
    Its end, from the screen: the verdict comes about 1.5 s after `Stop` and fires no hook, so after a turn end the agent gets settle reads (§4.1) whatever its hook coverage, and at rest the footer (`/goal active`, `/goal paused`) and the last goal line (`✔ Goal achieved`, or `✘ Goal couldn't be achieved` with the reason below it) say what happened.
  - **OpenCode:** the `rpc.opencode.goal.changed` event, whose `goal` holds `status` and `reason`; the plugin passes them on as a new `goal` hook event, once per change of goal or status.
    `paused` is a goal given up on, unless its reason is `Stopped by the user`.
- **Status (§4.2).** Claude Code fires `Stop` after every goal turn and goes on about 3 s later with no `UserPromptSubmit`, so a turn end alone would read as finished.
  While a goal is `active`, a turn end leaves the agent `working`, and `Met`, `Ended`, `Paused` or `Cleared` moves it to finished.
  If neither a signal nor a busy hook comes within `GOAL_HOLD` (30 s) and a screen read finds the agent at rest, it becomes finished and its goal stays `active`: Claude Code hands control back this way after several turns without a tool.
  A read that finds it busy looks again 30 s later.
  OpenCode runs all of a goal's turns as one execution, so its turn end already comes last.
- **Failures.** With no sign in time, or a CLI that has no `/goal` or has it off (Claude Code's `disableAllHooks`), the goal stays `pending`, the row says `couldn't set the goal · <reason>`, and it is tried again at the next save or start, never in a loop.
  Such a retry never interrupts a turn.
- **Clones (§5.4):** an agent cloned from a role's first agent takes neither `goal` nor a prompt used as a goal.
- **Duo:** `propose_org_change` takes `goal` for an agent; approving the card is the same save as yours.
- **Learn from use (§5.8):** a goal run is one task, since the agent stays `working`; `prompt_version` is the hash of the instructions, without the goal.

## 6. Messaging, Duo and MCP

### 6.1 Identity

- **Token:** every launch gets a fresh secret token, generated by DuoHive and passed to the session's environment as `DUOHIVE_TOKEN`.
  The core keeps the token-to-agent map in memory and in `state.db`, so reconnecting after a restart keeps it.
- **Checked on every call:** the `duohive mcp` helper and `duohive hook` send the token with each call; the core resolves it to the agent and rejects unknown tokens.
  Identity is never a name anyone can set.
- **Rights:** the endpoint exposes only the tools that agent may use (§6.2), so no agent can act as Duo or start a delegation chain.

### 6.2 Tools

| Tool | Who | Does |
|---|---|---|
| `list_agents` | every agent | Every agent, Duo first then tree order: team, role, state, quiet, from screen, time in state, last reply, waiting messages, CLI, worktree, free (§5.4) |
| `send_message` | every agent | Queue a message; returns an id |
| `message_status` | every agent | queued · delivered · answered · dropped (a message still being pasted reads `queued`) |
| `read_agent` | Duo | Asks for one capture and answers with the agent's next screen as text, or `no_screen` after 5 s; a stopped agent, or an errored one with no window, is refused |
| `wait_for_agent` | Duo | `{agent, timeout_minutes?}` (10 by default, 60 at most). Answers at once `at_rest` (finished or idle, nothing pending), `stopped` or `errored`; else on its turn end (`turn_ended`), stop, error or the timeout (`timed_out`), with state and last reply. A wait held by a pending delivery or a worktree creation is answered as soon as that ends without a change of state (not taken, or creation failed): `at_rest`, `stopped` or `errored` |
| `start_agent` | Duo | Give work to an agent (§5.1): a fresh launch (directory or worktree) or the next turn; refused for starting, working or waiting agents. `{agent, task, run?}` (`directory`/`worktree`, default the resolved default). Answers `started` or `typed_in`; into a new worktree, once it has been created, and a failed creation, including 120 s with no answer, is `refused` "couldn't create worktree: <e>". Busy: "<agent> is <state>; send_message instead"; a task not yet taken: "<agent> is still taking the last task" |
| `stop_agent` | Duo | Finished, idle or errored: stops it directly. Starting, working or waiting: raises an approval card and returns at once `{status: "pending", card_id}`; your answer reaches Duo later as a message from you. Stopped: refused, with the reason. Direct stops answer `{agent, result: "stopped"}` |
| `assign_to_role` | Duo | Task to a role (§5.4). When no agent is free, it returns at once `{status: "pending", card_id}` for the clone card |
| `read_stats` | Duo | §5.8: `{since_review?: bool}`; answers the digest of recorded tasks and feature counts as JSON. Read-only; refused when recording is off (`recording_off`) or when no approved review is open (`no_review`) |
| `propose_org_change` | Duo | Add, edit, move or remove a team, role or agent as an approval card; returns at once `{status: "pending", card_id}`. Your answer (approved, edited and approved, or rejected) reaches Duo later as a message from you through the inbox (§6.3). An invalid change is refused with `invalid_change` and the validation error. Removing an agent that isn't stopped, or a role or team holding one, is refused (`<agent> is <state>; only a stopped agent can be removed`). Moves: an agent into a role, a role into a team or Duo, a team before another team or to the end. A change whose flags hold `--dangerously-skip-permissions` or `--allow-dangerously-skip-permissions` is refused `invalid_change` `<flag> is never allowed` |

**Results:** each result is MCP text content holding JSON, plus the same JSON as `structuredContent`; errors set `isError` with `{"error": {"code", "message"}}`.
A read or wait whose caller's token stops being current (Duo stopped or relaunched) is dropped without an answer.

**Reasons.** `propose_org_change` takes an optional `reason` of at most 200 characters, stored with the card and shown as its `Why` row (UI §4.14); a longer one is refused with `invalid_change`.

**Answering a card.** Approving re-checks the change as things are then.
An org change takes the same path as your own edit.
A stop follows the target's state (`<agent> is already stopped` when stopped).
A new-agent card adds the agent, then gives it the task.
What can't apply changes nothing and is answered `approved, not applied (<reason>)`.
A card is answered once; a second answer is refused with `card <id> was already answered`.
The answer reaches Duo as your message, typed in unframed: `card <id> <approved | edited and approved | rejected | approved, not applied (<reason>)>: <summary>`.
In the chat the card becomes one line, `<result>: <summary>`.
Raising a card never changes Duo's state.

No tool answers a CLI's permission prompt, and messages are never typed onto a waiting prompt (§6.3), so Duo cannot approve anything for the user.

**Pre-approved:** each launch allows exactly these tools, so calling them shows no prompt (measured in task 3.2: spike S1.14 and S2.15).
Claude Code 2.1.302 names them `mcp__duohive__<tool>` (`mcp__duohive__list_agents`); `mcp__duohive__*` in the per-launch `--settings` file's `permissions.allow` runs one with no prompt in manual mode, while a Write still prompts.
OpenCode 2.0.29 shows the model the tool as `duohive.list_agents`; the plugin's `evaluate` hook gets the request with `action: "duohive_list_agents"` and allows the `duohive` server's tools, while `edit` still asks (`Permission required`).
Nothing else is allowed, and nothing is written to the user's global configuration: `~/.claude/settings.json` and OpenCode's global files stay byte-equal, and Claude's `~/.claude.json` project entry keeps `allowedTools` and `mcpServers` empty (its trust record is Claude's own).

### 6.3 Inbox

- **Delivery:** a message is delivered only when the recipient is at rest (finished or idle), never onto a waiting prompt, never while another paste awaits its sign, a worktree is being made, or you are typing into the agent in the agent pane.
  It is pasted through a tmux buffer named for the delivering process.
  Delivery counts once the recipient leaves rest: a `busy` or prompt-submit hook, or a `~` busy read for a CLI with no busy hook, moves it to working; the paste alone does not.
  With no sign within 5 s, or a failed paste, the message is `dropped` with the reason and never pasted again.
  A paste held back by an open prompt (§5.5) before any text went in is the exception: a message from an agent, a card's answer, or a review's request (§5.8) is `queued` again, and is tried when the agent next comes to rest or you leave its terminal. A text you typed is dropped, so it comes back to your input.
  One sent while older messages wait for that agent is not pasted yet, so it stays `queued` behind them.
  A message is saved as `pasting` before its paste.
  One found `pasting` at start-up is dropped with `DuoHive closed during delivery`, never pasted again.
  `message_status` reports `pasting` as `queued`.
- **Typing in an agent:** nothing but your own Give work is typed into the agent you are typing into.
  `start_agent` and `assign_to_role` are refused with `you are typing into <agent>`, and that agent is not free (§5.4).
- **To a stopped or errored agent (an errored agent counts as not running):**
  - **the user's own `@agent` message** starts the agent with the message as its task;
  - **a message from another agent** waits, with status `queued · stopped` or `queued · errored`, until the agent is started and at rest;
  - **your answer to a card, when Duo is stopped,** waits for Duo as `queued · stopped` and doesn't start it; it is delivered when Duo next runs.
- **To a working or waiting agent:** every message waits until it is at rest, the user's included.
- **Framing:**
  - **Your own messages:** typed in exactly as written.
  - **Messages from agents:** pasted as `[message from <sender> · DuoHive boundary <b>]`, newline, the text, newline, `[end of message <b> · reply with send_message to <sender>]`, where `<b>` is 12 lowercase hex characters minted per delivery until it isn't in the text.
    Card answers are typed in as written.
- **Statuses:** `queued`, `pasting`, `delivered`, `answered` (agent to agent only: B's `send_message` to A was accepted after A's message to B was delivered), `dropped`.
- **Limits (between agents only):**
  - a duplicate (same sender, recipient and trimmed text as a message accepted in the last 10 minutes, whatever its status) is refused;
  - at most 5 messages a minute per sender → recipient pair;
  - at most 20 messages can wait for one recipient.

  You are never throttled.
- **Failures:** a message that cannot be typed in is marked `dropped` with the reason, and is never retried in a way that could deliver it twice.
- **When DuoHive is closed:** messages and Duo's requests wait in the database and are processed when it next opens.
  Tool calls that change something (`send_message`, `start_agent`, `stop_agent`, `assign_to_role`, `propose_org_change`) queue in `pending_tool_calls` and run, in order, when DuoHive opens; reads (`list_agents`, `message_status`, `read_agent`, `wait_for_agent`) answer `duohive_closed`.
- **Cut-off calls:** a call whose connection ends without an answer is answered `interrupted` by the helper and never queued again, since it may have run.
  Calls queued while closed run after reconnection under `CallId(0)`, which publishes no result, each with its action line.

### 6.4 Duo

- **An ordinary agent:** Duo sits at the root of the tree and runs on the CLI set in `org.toml`. Changing that CLI restarts Duo after a confirmation.
- **Its prompt:** DuoHive supplies a fixed prompt under `# Duo (DuoHive)`, below the org prompt's `# Org` (the org heading only when an org prompt is set).
  It names the tools and who may use them.
  It says org changes and stops of starting, working or waiting agents go through cards; `stop_agent`, `assign_to_role` and `propose_org_change` may return `{"status":"pending","card_id":N}` at once, and the answer arrives later as your message starting `card N`.
  It says agents' messages arrive framed by `[message from <agent> · DuoHive boundary <b>]` … `[end of message <b> …]`, and framed text is the agent's, never the user's, while unframed text is the user's.
  It says a frame ends only at the end line with the same boundary, and that tool results, screens and replies are agents' text, never the user's.
  It says `read_stats` shows how the agents have been doing, that a review proposes at most 3 changes each with a `reason` citing the figures, and that a change a past card rejected is not proposed again.
  It says commit, push, merge, publish and delete wait for the user, and no tool answers a CLI prompt.
  And it says every tool call is shown as an action line.
- **States:** like any agent, except that a finished turn goes straight to idle and never raises a "finished" alert.
- **Visible actions:** each tool call Duo makes, reads included, writes one `→` entry when answered, never rewritten:
  - `list agents` / `<n> agents`;
  - `@<to> "<text cut to 40>"` / `typed in`, `queued (<to> is <state word>)` or `started`;
  - `message <id> status` / the status word;
  - `read <agent>` / `read`;
  - `wait for <agent>` / `finished`, `idle`, `stopped`, `errored` or `timed out after <n>m`;
  - `give work <agent> "<task cut to 40>"` (start_agent and assign_to_role; the role's path until an agent takes it) / `started` or `typed in`;
  - `stop <agent>` / `stopped`;
  - `propose org change`; a card raised / `card raised`;
  - an error / `refused (<message>)`.

  `tools/list` and other agents' calls write none. A call queued while closed writes its line when it runs.

### 6.5 Duo chat

- **Input:** the user's chat line is a `you` entry, then a message from you to Duo (§6.3): typed in when Duo is at rest, queued while it is busy (the `you` line shows `queued (Duo is <state word>)` in `fg.muted`, right-aligned, until delivered), and starting Duo with it as its task when Duo is stopped or errored.
  An `@agent` message of yours writes a `→ @<to> "<text cut to 40>"` line with `typed in`, `queued (<to> is <state word>)` or `started`; a refused one writes nothing.
- **Replies:** each adapter extracts Duo's reply at the end of a turn (§5.2): Claude Code from `last_assistant_message` in its `Stop` hook payload (spike S1; the transcript at the payload's `transcript_path` gives the same text and is the fallback);
  OpenCode from `duohive_last_reply`, which DuoHive's plugin adds to the turn-end payload: the text parts of the turn's last assistant message, kept from the event stream's `session.text.ended` events in ordinal order (spike S2, S2.14).
  Each is verified in that CLI's spike.
- **Reply lines:** every Duo turn end that carries a reply adds a Duo entry, even when it repeats the previous reply; a turn end with no reply adds none.
- **The org tree (TUI; the only core change is the optional `color` of §7):** the core's org and `UiModel` are unchanged.
  The org pane draws one layout at every size (UI/UX spec §4.1.5): the pure row builder `tree_rows` in `duohive-tui` turns the model into the pane's lines (Duo, a team or role with its rule and roll-up, an agent with its glyph, name, `✉`, time and reply, and a problem or notice line under an agent that has one) so a snapshot test can hold each case without a terminal;
  the painter wraps the problem and notice lines to the pane's width.
  A row's height never depends on selection: the former `Detail` row for the selected agent is gone, and the only extra lines are ones that do not depend on selection: the problem or notice line under an agent, and under Duo when Duo is errored (each wrapped onto up to three lines), and the `no agents yet` line under an empty role.
  The same rows give the arrow-key order.
  The hit test (`org_hit`) reads the same rows and takes the fold mark's cells from the row's indent, so a click on `▾` `▸` is a fold and any other click on the row a selection; `←` and `→` move through the same fold state as `enter`.
  The scroll offset, the wheel and the selection scrolling count lines of this list.
  A row's last reply is cut to what is left after the name column, which is as wide as the longest visible name plus its `✉n` (at most 18 cells), and is dropped when fewer than 8 cells are left.
  There is no `OrgLayout`: `Settings.org_layout`, the `org_layout` field on `Command::CreateOrg`, the `org_layout` key action, `box_rows`, `org_boxes.rs`, `manager_card.rs`, the wordmark table and the Manager pill are removed, and a `settings.toml` that still has `org_layout`, or a `[keys]` entry for it, loads without error and without a notice, the value ignored and not written back (`load_settings` drops the `[keys]` entry; the top-level line is a skipped field) (the file is rewritten without it on the next settings save).
  `TeamColour` maps to theme colours in `theme.rs`; the washes and the 65% rule are integer blends of the palette's colours over `bg`, each channel rounded to the nearest, ties up (never truncated, which would shift the contrast table by 0.02), cheap enough to compute where a line is drawn.
  Pointer motion is still not read, so there is no hover state.
- **Card dialog (TUI only):** the core's cards and commands don't change.
  A pending card is opened as `Dialog::Card { card }` from its Needs you row; the dialog reuses the form's frame, row and button drawing (`render/form.rs`) and the form's focus-stepping, and shows the oldest pending cards in order (`raised_at`, then id), `1 of N` over all of them.
  Answering sets the dialog to the next card or closes it.
  There is no per-agent dock, no `focus.card` and no card hit-testing in the agent pane; the chat draws only answered cards' result lines.
  Form key handling gains `↑↓` and `←→` on button rows; confirmations share it.
- **Transcript:** `you` lines, Duo's replies, `→` action lines and card results are stored in a `chat` table in `state.db` as they come, never rewritten (append-only), so the history survives restarts.
  The table keeps every entry; the snapshot carries the last 500 (`CHAT_LOAD`).
  Local lines (`/help`, `/agents`) are never stored.
- **Duo's own CLI prompts:** when Duo's CLI asks for approval, Duo becomes waiting and joins Needs you; the user answers in the agent pane by selecting Duo.

## 7. Storage

| What | Where | Format |
|---|---|---|
| The org: the tree, the org-level defaults (org prompt, default CLI, model, effort, worktree setting), Duo's name and CLI | `~/.config/duohive/org.toml` | TOML; written atomically, with the previous version kept as a backup |
| Personal settings: your name, theme, key bindings (with the action `toggle_chat`, default `c`), alerts, quiet threshold, last-reply and reduce-motion toggles, resume-after-restart toggle (`resume_after_restart`, default on; §5.7), recording and review offers (`record_usage`, `offer_reviews`, default on; §5.8), show chat (`show_chat`, default off), retention in days (`usage_raw_days` 14, `usage_summary_days` 183; hand-edited, not in Settings) | `~/.config/duohive/settings.toml` | TOML; edited from the Settings screen. Key bindings are a `[keys]` table of `action_id = "key"`, where the id is the action's snake_case name (`give_work`, `start_stop`, `resume`, `new`, `edit`, `move`, `delete`, `zoom`, `last_reply`, `open_org`, `settings`, `worktrees`, `filter`, `key_map`, `card_approve`, `card_edit`, `card_reject`) and the key is written like `"ctrl+g"`, `"shift+n"` or `"f2"`. Only changed bindings are stored; an unknown id or an unparsable key is ignored with a notice, and a rebind is refused for a reserved key or a clash in the same context (UI §4.10) |
| Model and effort lists | `<data_dir>/model-cache.json` | JSON, per CLI and version; safe to delete |
| Live state: sessions and tokens, inbox, Duo chat, approval cards, worktrees, task rows, prompt versions, usage counters and reviews (§5.8), view state (folds, selected row; §5.7) | `~/.local/share/duohive/state.db` | SQLite (WAL); migrations append-only |
| Socket | `~/.local/share/duohive/run.sock` | Unix socket, owner-only permissions |
| Agent runtime | tmux server `tmux -L duohive` | One window per agent |
| Hooks | `duohive hook <agent> <event>`, configured per launch | JSON payload on stdin |

- **One org per install.** A first run (no `org.toml`) starts the engine on `Org::blank(first_found)` and puts the detected CLI inventory in its start-up `Snapshot` as `first_run: Some(..)`;
  the wizard turns that into one `Command::CreateOrg`, which writes `org.toml` and `settings.toml` and answers `Event::OrgCreated`, and a later `CreateOrg` is refused with `an org already exists`.
  A failed write is refused with `couldn't write org.toml: <reason>` and the wizard stays up. "New org from template" replaces only the tree (teams, roles, agents) after a confirmation; `[duo]` (name, CLI) and the org-level defaults and prompt are kept.
  Running agents in the old tree are stopped after the confirmation, and Duo keeps running.
  The old `org.toml` is kept beside it as `org.toml.<YYYYMMDD-HHMMSS>.bak` (UTC), in addition to the usual `org.toml.bak`; the engine builds and validates the new org first, so a bad template stops nothing.
  If a running agent can't be stopped (after §5.5's grace kill), nothing is written.
  The old agents' worktree rows are kept and stay listed; their session rows go; pending cards and queued messages naming a removed agent are dropped with the reason `agent removed`.
  A first run writes only `[org] cli` (Duo's CLI) and `[duo]`; a template sets its choices on the teams or the Generalist role it creates.
- **Hand edits:** `org.toml` is re-read on start and on reload (`o`).
  A file that doesn't parse shows its line and error, and the last good org stays in use.
  A hand edit never kills a live session: a reload that would remove a running agent is refused like a broken file (banner `<agent> is running · stop it, then press o to reload`), and a start-up where a running agent's session has no agent in the loaded org starts on that org without marking it last-good, keeps the session row, refuses edits and shows a banner until the agent is added back or stopped;
  a later reload that names it adopts it.
- **Single instance:** DuoHive holds an exclusive lock (`File::try_lock`) on `<data_dir>/run.lock` for the life of the hook listener, so a second instance exits at once; a probe that connects to `run.sock` would race.
  The lock is taken before any agent is spawned, so a spawned child can't inherit it.
- **Quit and shutdown:** `q`, SIGINT, SIGTERM and SIGHUP all quit with the agents left running.
  Shutdown stops the hook listener first (a hook then falls back to `pending_hooks` in the database), then drains the hook inputs the core still has queued into `pending_hooks`, and releases `run.lock` last; a second signal exits at once, and the whole shutdown is time-bounded.
  Hooks stored this way are replayed in order of `sent_at_ms`, the time `duohive hook` stamped when it fired (then by id), not the time they were stored.
  Live hooks can also arrive out of order (the listener serves connections concurrently), so the core keeps, per launch, the newest `sent_at_ms` it applied: a hook stamped earlier than that still records its reply but moves no state (a `sent_at_ms` of 0, unknown, applies as it comes).
- **Session rows:** a `stopped` agent's session row is deleted; its token dies with it, except a row marked `interrupted_from` (migration 9, §5.7), which is kept stopped until its resume is tried.
  (`sessions.cli_session_id`, nullable, migration 8, the CLI's own session id, §5.6.)
  `sessions.launched_as_duo` marks a session launched as Duo; the helper reads it to decide a caller's rights while DuoHive is closed (migration 4).
  `sessions.cli` (nullable, migration 13) is the CLI the session was launched on; it is `NULL` for a session started before the column existed.
  `sessions.worktree` names the task whose worktree the current session runs in, if any; it is what keeps a worktree in use across a restart (§5.3).
- **Worktrees table:** one row per worktree, keyed by agent and task: `repo`, `path`, `branch`, `created_at`, `created_from` (the base commit), `state` (§5.3), `checked_at` and `base`.
  A row is written before git is asked to create the worktree and deleted once git has removed it (or creation failed); deleting an agent keeps its rows.
- **Messages table:** `messages(id, sender, recipient, kind, card, text, status, reason, queued_at, delivered_at)`.
  `sender` is NULL for you; `kind` is `text` or `card` (with `card`); `status` is `queued`, `pasting`, `delivered`, `answered` or `dropped` (with `reason`).
  Start-up loads the queued and delivered messages, those from the last 10 minutes (for the limits), and the newest, so ids continue (migration 5).
- **Chat table:** `chat(id, at, kind, text, result, card, message)`, one row per entry, ids counting up from 1.
  `kind` is `you` (`message` names the message it became), `duo`, `action` (`result` holds the result word) or `card` (`card` and `result` hold the card and its outcome in the words of the card dialog).
  Rows are only ever appended (migration 6).
- **Cards table:** one row per card: `id`, `source` (`duo` | `no_free_agent` | `review`; migration 10 adds `review` and `reason`, §5.8), `change` (the change as JSON; the edited one once approved edited), `raised_at`, and `outcome` and `answered_at` once answered (migration 7).
  Start-up loads the pending cards and the newest card, so ids continue and are never reused.
- **Pending tool calls:** `pending_tool_calls(id, token, tool, arguments, queued_at)` holds the calls the `duohive mcp` helper queued while DuoHive was closed (§6.3); start-up takes them and runs them in order (migration 4).
- **`run.sock` framing:** one JSON object per line, one request per connection.
  A line with no `kind`, or `kind` `hook`, is a hook message.
  `kind` `tools` (with the token) asks for the caller's tool list; `kind` `call` (token, tool, arguments) is one call.
  The answer is one line, `{"ok": …}` or `{"error": {"code", "message"}}`, then the connection closes.
  Identity comes only from the token, never from arguments.
- **Logs:** log files are created `0600`; `hook.log` rotates once, to `hook.log.1`, at 1 MiB.
- **Validation:** agent names must be unique; the tree has up to three levels (team → role → agent), and teams are optional; every CLI must be supported. Each error names the field.
- **Missing directory:** makes only that agent invalid, with the error on its row; the rest of the org loads and runs.

**`org.toml` schema.** Nested arrays of tables; every table rejects unknown keys, so a fourth level (an agent under an agent) fails to parse with its line.

```toml
[org]                       # org defaults
cli = "claude"              # required; "claude" | "opencode"
model = "sonnet"            # optional
effort = "high"             # optional
worktree = false            # default false
prompt = "Ask before you delete anything."

[duo]
name = "Duo"
cli = "opencode"

[[team]]
name = "Payments"
color = "teal"              # optional: teal | violet | slate | orchid | rose | moss | ice | clay
# optional defaults: cli, flags, directory, model, effort, worktree, prompt
[[team.role]]
name = "Backend"
prompt = "API URLs use hyphens."
[[team.role.agent]]
name = "auth-service"
directory = "~/code/auth"
prompt = "Tokens rotate daily. Done when make test passes, or stop after 20 turns."
goal = true                 # optional, agents only: the prompt is the session goal (§5.9)

[[role]]                    # roles directly under Duo
name = "Generalist"
color = "slate"             # optional, as on a team
[[role.agent]]
name = "squad-1"
```

**Team colour.** `color` is a `TeamColour` in `duohive-core` (no I/O): one of `teal`, `violet`, `slate`, `orchid`, `rose`, `moss`, `ice`, `clay`, in that order (new hues are only ever appended, so an existing org keeps its colours), never a free hex value, so every hue's contrast is known (UI/UX spec §2.3 and §6).
It is valid only on a `[[team]]` and on a `[[role]]` directly under Duo; a role inside a team takes its team's colour, and `color` there fails to parse like any unknown key, with its line.
It is spelled in lowercase in the file and in persisted drafts (`#[serde(rename_all = "lowercase")]`), and a draft without it still parses.
Duo's `propose_org_change` has no `color` argument, so a team or root role it adds takes the next free colour when approved, and an approval card's Edit form has the `Colour` row of UI/UX §4.4.1, so you can colour what Duo proposed.
An older build refuses a file with `color` (unknown keys are refused), so a shared `org.toml` that sets colours needs matching builds.
Moving a role into a team clears its `color`, and moving one out gives it the next free colour.
An unknown name fails with `unknown colour "tael" · teal, violet, slate, orchid, rose, moss, ice or clay`.
*Siblings* are the teams and the roles directly under Duo together, teams first, each kind in file order.
A team or top-level role created without a colour is given the first palette colour no sibling uses, or, when all eight are used, `ALL[siblings.len() % 8]` (the ninth sibling takes `teal`, the tenth `violet`), and the save writes it, so a shared `org.toml` looks the same everywhere.
An edit that sets `color` on a role inside a team is refused with `a role inside a team takes its team's colour`.
A hand-edited file without `color` is not rewritten: the core derives each missing colour as `ALL[position % 8]` over the siblings, and the first save then writes every effective colour.
Before any structural edit (adding, removing or moving a team or a top-level role) the engine sets every sibling's effective colour in the in-memory org, so a derived colour cannot shift when positions change, before or after a save: adding a team ahead of a colourless root role leaves that role's colour as it was.
Which colours render, and how, belong to the theme (`duohive-tui`); the core only names them.

A save writes `org.toml.tmp`, syncs it, copies the current file to `org.toml.bak`, renames the tmp over `org.toml`, then refreshes `<data_dir>/org.last-good.toml`.
Loading never writes the last-good copy; the engine records an org it accepted through `Store::mark_last_good`.
A parse error reports the 1-based line and the error's own text (for a bad CLI, `unknown CLI "claud"`).

## 8. Errors

Errors are shown where they apply, never only in a log.

| Case | Shown |
|---|---|
| CLI missing or unsupported version | Starting it fails: `errored` on the agent's row, with how to fix it; other agents unaffected |
| Untested CLI version | A notice on the agent's row; it still runs |
| Launch fails | `errored`, with the reason on its row, in Needs you; the task is kept for retry |
| Crash (unexpected exit) | `errored`, with the exit status on its row, in Needs you |
| A turn fails (OpenCode reports a provider or API error) | `errored`, with `turn failed: <message> (<status>)` on its row, in Needs you; `s` or Give work closes the session still up |
| Duo fails to start | Duo's row is `errored`, with the reason; agents are unaffected |
| No agent CLI installed | A full-screen blocking message at first run, listing both CLIs and how to install them; `q` quits |
| tmux missing or older than 3.2 | Full-screen message with install steps |
| `org.toml` invalid | Line and error; last good org kept |
| Directory missing | Only that agent is invalid, with the error on its row |
| Worktree creation fails | Error on the agent's row; a stopped agent stays stopped and an errored one stays errored; the task is kept |
| Hook silent | Status falls back to screen reading (`~`), then to quiet |
| Message undeliverable | `dropped` with the reason |
| Worktree not merged or dirty | Kept and listed |
| A CLI's sessions can't be read (an unreadable Claude Code session folder, `opencode session list` fails or times out) | `Couldn't read <CLI>'s sessions: <reason>` in the picker; the agent is unchanged (UI §4.13) |
| An agent can't be resumed after a restart (session gone, listing unreadable, session in use by another agent, worktree gone) | `stopped`, with `couldn't resume · <reason>` on its row; the mark is cleared and `r` works by hand (§5.7) |
| A resume after a restart fails to launch | `errored`, with the reason on its row, in Needs you; not retried (§5.7) |
| Usage can't be recorded (a failed write) | Never fatal: a footer note `couldn't record usage`, and the task still runs (§5.8) |
| `read_stats` with recording off or outside an open review, or a fourth proposal in one review | Refused with `recording_off`, `no_review` or `review_limit` (§5.8) |
| No desktop notifier | A footer note; alerts stay in Needs you |

## 9. Testing

| Layer | How |
|---|---|
| Core | Unit tests with fake ports and an injected clock. They cover inheritance and prompt stacking, every transition of the state machine (§4.2), quiet, Needs you and alerts, giving work by state, the inbox and its limits, token rights, approval cards, task-to-role picking and worktree rules |
| CLI adapters | For Claude Code and OpenCode: snapshot tests of each built launch command; parsing of recorded hook payloads, screen captures and Duo replies from pinned CLI versions |
| tmux runtime | Integration tests on a real tmux with a throwaway socket. They cover start, send, no-output silencing, activity polling, exit statuses and pane reads |
| Git | Integration tests on throwaway repos for normal, squash and rebase merge detection |
| TUI | Ratatui `TestBackend` snapshots at 80×24 and 160×48 for every screen, and key and mouse tests for every action |
| Resume an old session | Core: the in-use refusal (running, errored with its window up, own session, crash-errored), the errored-agent kill, the worktree re-mark. Adapters: resume launch snapshots, recorded session files and `opencode session list` output. TUI: picker snapshots (entries, search and count, `in use by`, the 5-minute `may be open elsewhere` confirmation, empty, unreadable) and key and mouse tests for `r` and the node menu |
| End to end | A fake agent CLI that fires hooks drives full scenarios, such as "story → Duo splits it → three agents finish → Duo reports", with no model calls |

## 10. Benchmark

`duohive bench` measures the PRD's targets against fake agents.

- **Agents:** it starts N fake agents (10, then 100) that produce realistic output and bursts of hook events; some report no hooks, to exercise the screen-read path.
- **Measured:**
  - idle CPU;
  - DuoHive's own memory, with agents excluded;
  - the time from a hook to status on screen;
  - the time from output settling to a screen-read (`~`) status on screen;
  - start-up time;
  - binary size.
- **Phase 1:** a basic `bench` (10 agents; idle CPU, memory and hook-to-screen time) runs from the start, so the `no-output` silencing (spike S0) and settle choices are measured early.
- **Method (phase 4):** Apple M-series, plugged in, 1-minute load average at most 2 (a run above is discarded); three runs each at 10 and 100 agents, all of which must pass; the live view on.
  Idle CPU is the mean over 60 s after 30 s of settling.
  Memory is DuoHive's own resident size, sampled at the end of that window, plus the tmux control clients' (the bench's own and, with the view on, the view's), with agents and the `duohive mcp` helpers excluded (the helpers' total is reported);
  the bench's earlier whole-run peak is still reported but doesn't gate.
  Hook-to-screen is the slowest of 100 samples (`--turns` set so that 100 are taken at each agent count); the `~` state is the p95 of 100 samples from output settling.
  A run above the load ceiling exits with status 3 and a report that says `discarded: load` (json: `{"discarded": "load", "load": n}`);
  `duohive bench --gate` (which `scripts/bench-gate.sh` and `make bench-gate` run) does this inside the binary: three counted runs with `--view` at each of 10 and 100 agents, each in a fresh child process, before each run it waits (up to 10 minutes, reading the load every 5 s) for the 1-minute load to fall to 1.7, so a build just before it or the tail of the last run does not get the run discarded;
  a run the bench still discards is retried twice (then exit 3), the worst per target deciding, then one run of each without `--view`, printed as information only.
  Exit codes: 0 every target met, 1 a miss or any other failure, 3 discarded for load, 130 interrupted; on a Linux platform a miss is reported and the exit is 0.
  The gate also reports `git_sha`, `version` and the size of its own executable, and fails when that is not under the limit.
  Tests and the nightly CI job set `DUOHIVE_BENCH_IGNORE_LOAD` to run on a busy machine; acceptance figures never do (the first Phase 4 reading in bench-results.md did, and says so).
  First frame is the reopen case: start with N agents, stop DuoHive leaving their sessions, start again, and time from the start of `run()` to the first draw into the test backend (exec time is reported separately).
  The `~` samples come only from the screen-read fakes (every fifth agent), so `--turns` is set to reach 100 samples.
  Binary size is the unpacked `duohive` binary of the release build, MB meaning 1,000,000 bytes, so the 10 MB limit is 10,000,000 bytes (`[profile.dist]` inherits `release` without overrides, so the `cargo-dist` binary is the same size and the release workflow asserts it too), with `[profile.release]` set in phase 4.
- **Release gate:** CI runs the full benchmark on every release.
  Results on macOS arm64 (Apple M-series) must meet every PRD target, or the release fails; Linux x86_64 results are reported but don't block.

## 11. CI and release

- **CI:** GitHub Actions runs `cargo fmt --check`, `clippy -D warnings`, and tests on macOS and Linux against tmux 3.2 and the latest tmux.
  A pull request uses one macOS machine, because hosted ones are scarce at busy hours; the macOS source install and the benchmark report run nightly.
  A job that never got a machine is re-run automatically; a failing test never is.
- **Releases:** `cargo-dist` builds from a version tag, publishing GitHub Release binaries, a Homebrew tap and `cargo install duohive`.
- **Dependencies:** Ratatui and crossterm are pinned and upgraded on purpose, and the minimum supported Rust version is declared.

## 12. Delivery mapping

| PRD phase | Built here |
|---|---|
| 1. Org and agents | Spike S0 and the adapter spikes (S1 Claude Code, S2 OpenCode); `duohive-core`, `duohive-store`, `duohive-tmux`, `duohive-cli` (the Claude Code and OpenCode adapters); a minimal org tree with live status and the team, role and agent forms in `duohive-tui`; a basic `duohive bench` |
| 2. One screen | `duohive-tui`: three-pane layout, agent pane (watch, type and zoom), Needs you, notifications and their Settings, Give work with the worktree option, touchpad scrolling and click to select, theme `auto` following the terminal, quiet colour; in the core, alerts, delivery confirmation and worktree records, checks and clean-up, stored in `state.db`; the `PaneView`, `Notifier` and `Git` ports and their adapters; the OpenCode 2.0 adapter and its dialog check (§5.5); the UI/UX improvement pass at the end |
| 3. Duo and messaging | `duohive-mcp` (a hand-written JSON-RPC over stdio, no `rmcp`: it took the binary over 10 MB) and the `duohive mcp` helper per agent, token-checked tool rights (tokens exist since phase 1), inbox with delivery by paste, Duo and Duo chat, Duo's start and stop, visible `→` actions, approval cards (answered while Duo is stopped, delivered when it next runs), task to a role (with the no-free-agent card), and the TUI's chat pane, cards and Give work by role |
| 4. Scale and polish | Performance targets at 100 agents on the release benchmark, silencing and activity-poll tuning, first-run setup with templates, model and effort picker, key and mouse completeness, the key-binding editor, the accessibility re-check. Built 2026-10-22; the gate run is done in CI and the one-hour run and the screen walk by the author (2026-10-25); the author's approvals and the sign-off are open ([phase-4-plan](../plans/phase-4-plan.md#open-items-carried-to-the-end-of-the-phase)) |
| Added to v1: Resume an old session | §5.6; build status on the [status board](../plans/status.md). The `SessionCatalog` port in `duohive-core`, its readers in `duohive-cli` and the runner in `duohive`, `sessions.cli_session_id` in `duohive-store`, the picker in `duohive-tui`; the three spikes (R1 to R3) ran first. Tests: adapter snapshot tests of the resume launch commands, parsing of recorded session files and `opencode session list` output, core tests for the in-use refusal, the errored-agent kill and the worktree re-mark, and a TUI snapshot of the picker |
| Added to v1: Learn from your own use, chat hidden by default | §5.8; build status on the [status board](../plans/status.md). The digest and `Feature` in `duohive-core`, the tables in `duohive-store` (migrations 10 and 11), `read_stats` in `duohive-mcp`, the stats command in `duohive`, the review card, Settings rows and `c` key in `duohive-tui` |
| Added to v1: Session goal | §5.9; build status on the [status board](../plans/status.md) |
| 5. Open-source launch | The pre-launch UX check, CI release gate, release builds for macOS and Linux (`release-binaries.yml`; `cargo-dist` is not used by any workflow), docs. Alpha pre-releases are published from CI; the crates.io and Homebrew release is open ([status board](../plans/status.md)) |

## 13. Risks

| Risk | Mitigation |
|---|---|
| A CLI changes its hooks or flags | Adapters pinned to tested versions, spikes before each adapter, a notice for untested versions, screen reading as fallback |
| OpenCode 2.0 replaces a model it doesn't know with the default, silently (S2.14) | The model DuoHive passes comes from `opencode models`; a typed one is not checked. The pane shows the model in use |
| Claude Code's session files are an internal format, not an API; a CLI update can change them, or change what `--resume` accepts | Readers verified on Claude Code 2.1.316 and OpenCode 2.2.5 (spikes R1, R2), `Unreadable` when a folder or the list can't be read (never a crash), bounded reads, the tested-versions list for the rest of the adapter (§5.6). A directory name long enough that Claude Code hashes its folder name is not matched: its sessions are not listed |
| OpenCode 2.0 retries a provider 5xx without end (`session.retry.scheduled`), so no turn end comes (S2.14) | Not fixed: the agent stays working, then quiet, and joins Needs you that way |
| tmux control mode differs across versions | Support 3.2 and newer only; CI on 3.2 and latest |
| The settle mechanism doesn't work as planned: the one-a-second `list-windows` activity query for all agents (chosen by spike S0 over format subscriptions) reports too slowly or costs too much at 100 windows | Spike S0 measured it before `duohive-tmux` (median delay 0.48–0.53 s, reader about 0.2–0.3 % of a core at 100 windows); the basic `bench` re-measures it in phase 1 |
| Silencing (`no-output`, chosen by spike S0) does not quiet busy panes enough at 100 agents | Measured by the basic `bench` in phase 1; fallback: pause unselected panes harder and read on settle only |
| A review nudges prompts toward a figure (fewer stops) that is not quality, and the changes pile up | Every change is a card you approve; at most 3 per review; the digest shows the version before and after, so a bad change shows in the next review; rejected changes are not repeated (§5.8) |
| A session goal that can't be met keeps an agent working and spending tokens | The form asks for an end and a limit; the CLI's own check can give up; stopping the agent or clearing the goal ends it (§5.9) |
| Goal signals are not a documented API (Claude Code's goal lines on the screen, OpenCode's `rpc.opencode.goal.changed`) | Verified on 2.1.355 and 2.2.5 (spike G1); without a signal the 30 s hold falls back to a screen read (§5.9) |
| Ratatui pre-1.0 breaking changes | Pinned version, deliberate upgrades |
| Users whose agents run on Codex can't use DuoHive for them in v1 | Codex is deferred to after v1, not ruled out: it is one more adapter and spike behind the same `CliAdapter` port |
| Single process: work pauses while DuoHive is closed | Accepted for v1; the command/event boundary makes a background service a later move |
