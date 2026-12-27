# DuoHive v1 Phase 0–4: Spike Report

Findings from the phase 0–1 spikes (plan Tasks 3–5) phase 2's spike S3 (phase-2 plan Task 2.1) and phase 4's spike S4 (phase-4 plan Task 4.5). Each section records what was measured, the
log that shows it, and the decision taken. The spike code is throwaway and lives in `spikes/`.
Its large raw logs (`spikes/*/out/`) are not committed, so the key lines are quoted here. The small evidence files the report cites (`out/summary.txt` and the `close-*`, `flags-*` and `selected-*` outputs) are committed.

## S0 tmux activity for silenced panes at 100 windows

Code: `spikes/s0-tmux-activity/` (`run.sh`, `reader.py`, `analyze.py`, `flags.sh`, `close.py`,
`selected.py`). Every figure below comes from `analyze.py` over `out/`; its output is
`out/summary.txt`. Logs are named `out/<version>-<mode>[-<mix>][-r2]-{notifications.log,cpu.csv,bursts.log,windows.txt}`.

### S0.1 Setup

- **Machine:** Apple M4 (Mac16,12, 10 cores), macOS 26.4.1 (25E253).
- **tmux:** 3.2a, built from source into `~/.local/tmux-3.2a`, and the latest release, 3.7c (Homebrew `/opt/homebrew/bin/tmux`).
- **Server:** a throwaway `-L duohive-s0-<pid>` server with `remain-on-exit on`, session `duohive`, a keeper window (`tail -f /dev/null`), then 100 windows:
  - **Noisy (33 windows):** `while :; do date; sleep 0.1; done`.
  - **Bursty (33 windows):** 10 s of `date` every 0.1 s, then 20 s quiet, repeating. Each window starts after its own offset of 8 to 37 s, so bursts are spread out.
  - **Idle (34 windows):** `cat`.
  - **Dead (1 extra window):** `sh -c 'sleep 20; exit 3'`, outside the mix.
- **Client:** one control client, `tmux -L … -C attach -t =duohive`, driven by `reader.py` (Python 3). The reader:
  - timestamps every line it reads;
  - opens an extra noisy window (`late`) at t = 60 s, pauses it at t = 70 s (pause mode only) and kills it at t = 90 s;
  - kills the server at the end, so `%exit` is logged.
- **CPU and memory:** sampled once a second with `ps -o %cpu=,rss=,time=` for the server, the reader and the `tmux -C` client process. CPU % is the change in cumulative CPU time divided by wall time, from 5 s after the start to the end. For the reader in the noisy runs it is `getrusage` user + sys from subscribing to the end.
- **Runs:**
  - **Main runs (120 s, the mix above):** `no-output`, `pause`, `poll` and `none` (no control client, the baseline), on each version.
  - **Cost runs, 100 idle windows (`MIX=idle`, 40 s):** the same four modes on each version.
  - **Cost runs, 100 noisy windows (`MIX=noisy`, 90 s):** the same four modes on each version, then `no-output`, `pause` and `poll` again (`RUN=2`, tagged `-r2`) to check that the order holds. On 3.7c, `no-output` and `pause` ran a third time (`-r3`).
- **Poll mode:** silences panes with `no-output`, adds no subscriptions, and sends `list-windows -F '#{window_id} #{window_activity} #{pane_dead} #{pane_dead_status}'` once a second over the same connection.

### S0.2 Reports for silenced panes

**Ground truth for the delay.** Just before the first `date` of each burst, a bursty window appends its index and the time in milliseconds (`perl Time::HiRes`) to `out/<tag>-bursts.log`. The delay of a burst runs from that time to the first `act` report (or poll reply line) for the window whose value is at least that second. Bursts that start within 1.5 s after subscribing or within 3 s of the end are skipped. `#{window_activity}` has 1 s resolution and tmux checks subscriptions once a second, so 0 to 1 s is the expected range.

**Do reports keep arriving for silenced windows?** Yes, with both methods on both versions. After silencing, the reader saw no `%output` or `%extended-output` from any silenced pane (`leaks: 0` in every run), and `act` reports kept arriving:

| Run (100 windows, 120 s) | Bursts measured | Median delay | p95 delay | Max delay | Noisy windows: reports per window per s, mean (max) | Bursty windows | Idle windows | Shortest gap between reports for one window |
|---|---|---|---|---|---|---|---|---|
| 3.2a `no-output` | 116 (0 missed) | 0.470 s | 0.899 s | 0.976 s | 0.962 (0.983) | 0.339 | 0 | 0.995 s |
| 3.2a `pause` | 112 (0 missed) | 0.470 s | 0.955 s | 1.133 s | 1.000 (1.000) | 0.366 | 0 | 0.992 s |
| 3.7c `no-output` | 113 (0 missed) | 0.510 s | 0.930 s | 0.992 s | 1.000 (1.000) | 0.355 | 0 | 0.994 s |
| 3.7c `pause` | 115 (0 missed) | 0.567 s | 0.974 s | 1.021 s | 1.000 (1.000) | 0.361 | 0 | 0.995 s |
| 3.2a `poll` (comparison) | 112 (0 missed) | 0.533 s | 0.975 s | 1.094 s | 1 line per window per s, every window, idle included | | | 0.951 s |
| 3.7c `poll` (comparison) | 116 (0 missed) | 0.478 s | 0.940 s | 1.015 s | 1 line per window per s, every window, idle included | | | 0.944 s |

- **At most one report per window per second:** confirmed. The shortest gap between two reports for one window was 0.983 to 0.995 s in every subscribe run. The one exception is 3.7c `no-output` r3, at 0.930 s: the reader was delayed by load on the machine, then caught up.
- **Rates at 100 noisy windows (reports per noisy window per second):**
  - 3.2a `no-output`: 0.984 / 1.011 (r1 / r2);
  - 3.2a `pause`: 0.999 / 0.991;
  - 3.7c `no-output`: 0.999 / 0.994 / 0.982 (r1 / r2 / r3);
  - 3.7c `pause`: 1.000 / **0.761** / **0.822**.
- **3.7c `pause` lost reports in two of three runs.** In runs r2 and r3, on many seconds only 40 to 80 of the 100 windows reported, and windows showed 2 s gaps in which their activity advanced by only 1 s, so their output had not been read that second. `no-output` runs made at the same time did not show this. The machine was shared and busy: load average 13.7 on 10 cores when r3 finished (`uptime`). So this is an observation under load, not an isolated cause.
- **Idle windows:** they send nothing after the first report.
- **New windows:** `@*` covers windows created after subscribing. The late window `@102` got 29 to 31 `act` reports in its 30 s of life (`grep 'act $0 @102 '` in each main log).
- **Pause mode, panes stay paused:** yes. Every pause run logged `%pause` for each pane: 103 in the main runs (102 panes at start plus the late one) and 102 in the noisy runs. No run logged `%continue`.
- **Pause mode, a new window must be paused explicitly:** yes. Created at t = 60 s, the late window streamed 83 `%extended-output %102 …` lines on both versions until DuoHive's explicit `refresh-client -A '%102:pause'` at t = 70 s, and none after it. `pause-after=1` never paused it on its own, because the client kept up.
- **No-output mode, new windows:** the late window sent 0 output lines. No command is needed per window.

### S0.3 Cost

Server and reader CPU (% of one core) and RSS at 100 windows. "Reader" is the Python reader. The `tmux -C` client process measured 0.00 % CPU and 1 to 4 MiB in every run, so it is left out.

**Idle: 100 idle windows (`MIX=idle`, 40 s; `ps`, 0.01 s CPU-time resolution, so ±0.03 %)**

| Mode | 3.2a server | 3.2a reader | 3.7c server | 3.7c reader |
|---|---|---|---|---|
| `none` (no client) | 0.00 % | n/a | 0.03 % | n/a |
| subscribe, `no-output` | 0.12 % | 0.09 % | 0.18 % | 0.09 % |
| subscribe, `pause` | 0.12 % | 0.06 % | 0.15 % | 0.08 % |
| `poll` | 0.18 % | 0.27 % | 0.21 % | 0.33 % |

Peak RSS when idle: server 3.2 to 4.2 MiB, reader 11 to 17 MiB.

**The mix: 33 noisy, 33 bursty and 34 idle windows (120 s; `ps`)**

| Mode | 3.2a server | 3.2a reader | 3.7c server | 3.7c reader |
|---|---|---|---|---|
| `none` (no client) | 4.82 % | n/a | 4.85 % | n/a |
| subscribe, `no-output` | 4.54 % | 0.14 % | 5.78 % | 0.19 % |
| subscribe, `pause` | 6.36 % | 0.24 % | 5.79 % | 0.20 % |
| `poll` | 5.65 % | 0.20 % | 5.07 % | 0.19 % |

**Noisy: 100 noisy windows (`MIX=noisy`, 90 s, two runs each; reader by `getrusage`, server by `ps`)**

| Mode | 3.2a server (r1 / r2) | 3.2a reader (r1 / r2, mean) | 3.2a server + reader mean | 3.7c server (r1 / r2) | 3.7c reader (r1 / r2, mean) | 3.7c server + reader mean |
|---|---|---|---|---|---|---|
| `none` (no client) | 10.16 % | n/a | 10.16 % | 10.64 % | n/a | 10.64 % |
| subscribe, `no-output` | 9.29 / 10.09 % | 0.241 / 0.235, **0.238 %** | **9.93 %** | 11.01 / 10.46 % | 0.352 / 0.389, **0.371 %** | **11.11 %** |
| subscribe, `pause` | 10.81 / 11.37 % | 0.282 / 0.385, **0.334 %** | **11.42 %** | 11.52 / 10.86 % | 0.367 / 0.317, **0.342 %** | **11.53 %** |
| `poll` | 11.42 / 9.53 % | 0.201 / 0.239, **0.220 %** | 10.70 % | 11.11 / 9.29 % | 0.216 / 0.244, **0.230 %** | 10.43 % |

Peak RSS at 100 noisy windows: server 6.9 to 11.5 MiB, reader 9.7 to 16 MiB.

**Third 3.7c runs (r3).** These were added after the anomaly above, under a load average of about 14:

| Mode | Server | Reader |
|---|---|---|
| `no-output` | 9.25 % | 0.461 % |
| `pause` | 9.78 % | 0.248 % (it received fewer reports) |

With r3 included, the 3.7c means are:
- server + reader: `no-output` 10.64 %, `pause` 11.03 %;
- reader: `no-output` 0.401 % and `pause` 0.311 %, both still above `poll`'s 0.230 %.

The conclusions below do not change.

**Noise.** Other work was running on the machine during the spike. Server CPU varies by about ±1 point between identical runs (for example, 3.2a `poll` measured 11.42 % and 9.53 %), so server differences under 1 point are not significant.

What the tables show:

- **Server CPU is set by the panes:** about 10 % of a core for 100 noisy panes, with or without a client. The control client adds no more than the noise between runs, about ±1 point.
- **Reader CPU is small either way:** under 0.4 % of a core.
- **Subscribe vs poll, 100 noisy windows:** both send about 100 lines a second (9,123 against 9,465 lines in the 3.7c noisy runs). Subscription lines are about twice as long (600 KB against 319 KB of log), and the subscribe reader measured more CPU than the poll reader on both versions, on the mean of the two runs. In every run but one, subscribe was higher. The exception is 3.2a run 2, where `no-output` measured 0.235 % against poll's 0.239 %, which is within noise.
- **Subscribe vs poll, idle:** subscribe sends nothing, so its reader CPU is 3 to 4 times lower than poll's.

### S0.4 Formats

Identical on 3.2a and 3.7c unless noted. Each line is quoted from a main-run log, without its timestamp.

**Window subscription** (`refresh-client -B 'act:@*:#{window_activity}'`). Fields are `name session-id window-id window-index pane-id : value`, and the pane is `-` for a window subscription:

```
%subscription-changed act $0 @1 1 - : 1791044589
```

**Pane subscription** (`refresh-client -B 'dead:%*:#{pane_dead} #{pane_dead_status}'`). While the pane is alive, `#{pane_dead_status}` is empty, so the value ends in a space:

```
%subscription-changed dead $0 @1 1 %1 : 0 
%subscription-changed dead $0 @101 101 %101 : 1 3
```

- **The `exit 3` window:** `pane_dead_status` arrives. The second line above was logged at t = 20.01 to 20.03 s on both versions, by subscription, and at 20.02 to 20.05 s by poll.

**Poll reply** (`list-windows -F '#{window_id} #{window_activity} #{pane_dead} #{pane_dead_status}'`). A live pane's line also ends in a space:

```
%begin 1791044832 570 0
@0 1791044830 0 
@1 1791044832 0 
@101 1791044832 1 3
%end 1791044832 570 0
```

**Window close.** A window going away is reported as `%unlinked-window-close @N`, never `%window-close`, on both versions. `close.py` (`out/close-3.2a.txt`, `out/close-3.7c.txt`) checked four ways for a window in the attached session to go away; each logged `%unlinked-window-close` on both versions:
- its process exits with `remain-on-exit off`;
- `kill-window` from another client;
- `kill-window` sent by the control client itself;
- a window in another session is killed.

The main runs' `kill-window` of `@102` shows the same: `%unlinked-window-close @102`. The `%window-close` line documented in the man page was never seen, so DuoHive must treat both lines as "window gone".

**Exit.** When the server is killed, the control client reads the following, then EOF:

```
%sessions-changed
%exit
```

`%exit` carries no reason here.

**Pause mode lines:**

```
%pause %1
%extended-output %102 0 : Sat Oct  3 23:26:10 +07 2026\015\012
```

`pause-after` switches output for the whole client from `%output` to `%extended-output`.

**Client flags for `refresh-client -f`** (`flags.sh`, `out/flags-*.txt`). Each flag was checked by reading back `#{client_flags}`:

| Flag | 3.2a | 3.7c |
|---|---|---|
| `active-pane` | set | set |
| `ignore-size` | set | set |
| `no-output` | set | set |
| `pause-after=N` | set | set |
| `read-only` | set | set |
| `wait-exit` | set | set |
| `no-detach-on-destroy` | not set (ignored) | set |
| `!flag` | clears the flag (`flags-*.txt`; `!no-output` also in `selected-*.txt`) | clears the flag (same) |

- **Unknown flags:** an unknown flag (`bogus-flag`) is ignored without `%error`, and so is `no-detach-on-destroy` on 3.2a. A typo fails silently, so check `#{client_flags}` if it matters.
- **No-output has no per-pane exception** (`selected.py`, `out/selected-*.txt`, both versions):
  - With `no-output` set, `refresh-client -A '%0:on'` and `'%0:continue'` produce no output for `%0`.
  - Output returns only after `refresh-client -f '!no-output'`, and then for every pane, until the others are paused with `-A '%N:pause'`.
- **Socket file:** 3.2a leaves its socket file behind after `kill-server`. The spike scripts delete it.

### S0.5 Decision

**Mechanism: `poll`.** The brief's rule, applied literally:

- **The delay condition holds** on both versions: reports arrive for silenced windows with a median delay of at most 1.1 s (0.470 to 0.567 s, S0.2).
- **The CPU condition fails** on both versions. At 100 noisy windows, the subscribe reader's CPU is above `poll`'s:
  - 3.2a: `no-output` 0.238 % and `pause` 0.334 %, against `poll` 0.220 %;
  - 3.7c: `no-output` 0.371 % and `pause` 0.342 %, against `poll` 0.230 %;
  - the order holds in both runs, except 3.2a run 2 (0.235 against 0.239), which is within noise.

So: not `subscribe`, but `poll`.

**Silencing (D25): `no-output`.** Reports keep arriving under both methods on both versions. At 100 noisy windows, server + reader CPU is lower with `no-output`: 9.93 % against 11.42 % on 3.2a, and 11.11 % against 11.53 % on 3.7c. With the 3.7c r3 runs included, it is 10.64 % against 11.03 %. The gap is within run-to-run noise, and a tie would also give `no-output`. Two more points favor `no-output`:
- it needs nothing per new window;
- on 3.7c, `pause` lost reports under load in two of three runs (S0.2).

**Commands DuoHive sends** over its one control connection (`tmux -L duohive -C attach-session -t =duohive`):

1. **On attach, and again after every reattach:**
   ```
   refresh-client -f no-output,ignore-size
   ```
2. **Once a second, for every agent at once:**
   ```
   list-windows -F '#{window_id} #{window_activity} #{pane_dead} #{pane_dead_status}'
   ```
   Each reply line is `@<id> <activity epoch s> <0|1> <status or empty>`. An agent's activity changed when its `window_activity` differs from the previous reply. A window absent from the reply has gone.
3. **For a new window:** nothing. `no-output` covers it (0 output lines from the late window), and it appears in the next `list-windows` reply.
4. **For a closed window:** treat `%unlinked-window-close @N` and `%window-close @N` the same, and also treat a window missing from the reply as gone. **For server loss:** `%exit` then EOF.

This is the fallback the TD already named, now the primary mechanism. No `refresh-client -B` or `-A` commands are needed.

**Separators.** The `-F` separators are free to choose. The spike used spaces. Plan Task 19 uses tabs (`list-windows -t =duohive -F "#{window_id}\t#{window_activity}\t#{pane_dead}\t#{pane_dead_status}"`), and tabs are better: a live pane's `#{pane_dead_status}` is empty, so with spaces its line ends in a trailing space that is easy to split wrongly. With tabs the last field is simply empty. Write the format in double quotes: tmux turns `\t` into a real tab only there, and inside single quotes it passes a literal backslash-t. This was checked on 3.2a and 3.7c.

### S0.6 TD changes

S0.5 differs from TD §4.1 (`poll` instead of subscriptions; silencing named as `no-output`), so `docs/design/technical-design.md` was edited:

- **§3.4, `duohive-tmux` row:** "control mode, windows, flow control, subscriptions" → "control mode, windows, no-output silencing, activity polling".
- **§4.1, tmux-activity row:**
  - silencing names `no-output` (spike S0), and notes that it silences every pane on the connection, so a live view of the selected pane (phase 2) needs its own path;
  - activity comes from one `list-windows -F '#{window_id} #{window_activity} #{pane_dead} #{pane_dead_status}'` per second for all agents, in place of the `refresh-client -B` subscription.
- **§4.1, S0 bullet:** records the result (subscriptions worked, at the same delay, but cost more reader CPU than one poll at 100 noisy windows) and the window-close line.
- **§4.3, "No per-agent polling" bullet:** now says one activity query a second for all agents, not "pushed by tmux".
- **§4.3, "One full screen at a time" bullet (review fix):** replaced with "No pane streams in phases 0–1". Every pane is silenced by `no-output`, and the phase-2 live view of the selected agent needs its own path.
- **§12, phase 4 row (review fix):** "flow-control tuning" → "silencing and activity-poll tuning".
- **§9, tmux runtime row:** "activity subscriptions" → "activity polling".
- **§10, phase 1 bullet:** "silencing (no-output or paused flow control, chosen by spike S0)" → "`no-output` silencing (spike S0)".
- **§13, settle-mechanism row:** rewritten for the poll mechanism. Its risk is now that the poll is too slow or costs too much at 100 windows; the mitigation is that spike S0 measured it, and the bench re-measures it.
- **§13, silencing row:** names `no-output`, with the same mitigation.

## S1 Claude Code

Code: `spikes/s1-claude/` (`launch.sh`, `record-hook.sh`, `mcp-dummy.py`, `cap.sh`, `keys.sh`, `export.py`). `launch.sh <agent> [task]` writes `settings.json` (hooks), `mcp.json` and `command.txt` to `/tmp/duohive-spike/run/<agent>/` and starts `claude` in a window of `tmux -L duohive-spike` (120×40, `remain-on-exit on`, a clean environment with no `CLAUDE*` variables), with `DUOHIVE_TOKEN` set on the window. Every hook runs `record-hook.sh <agent> <ClaudeEvent>`, which saves stdin to `hooks/<ClaudeEvent>-<n>.json` and a line to `hooks/index.log`. `export.py` copies the raw captures into the fixtures with home paths changed to `/HOME`, emails and the user name replaced, and thinking signatures (opaque blobs that embed account ids) blanked; nothing else is changed.

Fixtures: `crates/duohive-cli/tests/fixtures/claude/2.1.288/` (paths below are relative to it). Screens are raw `capture-pane -p -J` output, padding included (`.editorconfig` keeps it).

Scenarios, all with `--model haiku` in the throwaway directory `/private/tmp/duohive-spike/work` (new to Claude Code at the start), on 2026-10-04:

| Agent | Scenario | Hooks (`hooks/index.log`) |
|---|---|---|
| a1 | start with no task; trust dialog answered "Yes" | `SessionStart-1` |
| a1 | sentinel turn | `UserPromptSubmit-1`, `Stop-1` |
| a1 | write `hello.txt`, approval answered Yes | `UserPromptSubmit-2`, `PreToolUse-1`, `PermissionRequest-1`, `Notification-1`, `PostToolUse-1`, `Stop-2` |
| a1 | write `no.txt`, approval answered No | `UserPromptSubmit-3`, `PreToolUse-2`, `PermissionRequest-2`, `Notification-2`, then nothing |
| a1 | two-line task pasted with `paste-buffer -p`, then `Enter` | `UserPromptSubmit-4`, `Stop-3` |
| a1 | quit with `/exit` `Enter` | `SessionEnd-1` |
| a2 | start with a task (`--effort low`) | `SessionStart-2`, `UserPromptSubmit-5`, `Stop-4` |
| a2 | turn, then `kill -9` of the `claude` process mid-turn | `UserPromptSubmit-6`, then nothing |

### S1.1 Version

`claude --version` → `2.1.288 (Claude Code)`. Regex: `^(\d+)\.(\d+)\.(\d+) \(Claude Code\)$`; the first two groups are the tested major.minor (`2.1`). The binary is `~/.local/share/claude/versions/2.1.288`, reached through `claude` on `PATH`. The `SessionStart` payload does not carry the version; the transcript entries do (`"version":"2.1.288"`, `replies/transcript-a1.jsonl`).

### S1.2 Standing instructions

`--append-system-prompt "<text>"`, appended to Claude Code's own system prompt (the default prompt, tools and the user's CLAUDE.md stay). Verified by the sentinel: instructions "If you are asked for the sentinel, reply with the single word HIVE-SENTINEL and nothing else", task "What is the sentinel?", reply `HIVE-SENTINEL` (`replies/Stop-1.last_assistant_message.txt`, `screens/at-rest-after-turn.txt`; again as a first prompt in `replies/Stop-4.last_assistant_message.txt`). a1 ran in a directory with no earlier session, so the answer did not come from a memory plugin.

### S1.3 Hooks

Configured by one per-launch file, `--settings <run>/settings.json`, in the standard shape `{"hooks": {"<Event>": [{"matcher": "", "hooks": [{"type": "command", "command": "<cmd> <agent> <Event>"}]}]}}`. Each hook gets its JSON payload on **stdin**, so `duohive hook` reads it there, as TD §4.1 assumes. `DUOHIVE_TOKEN`, set on the tmux window, reached every hook (`token=set` on every line of `hooks/index.log`). The hook's parent process is the `claude` process, which is the pane process. Every payload has `session_id`, `transcript_path`, `cwd` and `hook_event_name`; all but `SessionStart` also have `prompt_id`.

| Claude Code hook (matcher) | DuoHive event | Fires | Payload fields used | Fixture |
|---|---|---|---|---|
| `SessionStart` (`""`; payload `source` is `startup`) | `session-start` | once the input box is ready, after the trust dialog if one is shown | `model` (resolved id, e.g. `claude-haiku-4-5-20251001`), `transcript_path` | `hooks/SessionStart-1.json`, `hooks/SessionStart-2.json` |
| `UserPromptSubmit` (`""`) | `busy` | when a prompt is submitted, a first-prompt task included | `prompt` (multi-line kept) | `hooks/UserPromptSubmit-1.json` … `-6.json` |
| `PreToolUse` (`""`) | `busy` | before each tool call, before its approval prompt | `tool_name`, `tool_input` | `hooks/PreToolUse-1.json`, `-2.json` |
| `PostToolUse` (`""`) | `busy` | after a tool ran; the first hook after an approval answered Yes | `tool_name` | `hooks/PostToolUse-1.json` |
| `PermissionRequest` (`""`) | `needs-input` | at once when the approval prompt is shown (same second as `PreToolUse`) | `tool_name`, `tool_input` (the prompt text for the card) | `hooks/PermissionRequest-1.json`, `-2.json` |
| `Notification` (`notification_type` = `permission_prompt`) | not used (registered in the spike with matcher `""`; the adapter does not register it) | about 6 s after the approval prompt is shown | `message` ("Claude needs your permission") | `hooks/Notification-1.json`, `-2.json` |
| `Stop` (`""`) | `turn-end` | when a turn ends normally | `last_assistant_message` (S1.4) | `hooks/Stop-1.json` … `-4.json` |
| `StopFailure` (`""`) | `turn-end` | registered; did not fire (it is for turns ended by an API error) | — | none |
| `SessionEnd` (`""`) | `session-end` | on `/exit` | `reason` (`prompt_input_exit`) | `hooks/SessionEnd-1.json` |

`Notification` is dropped: `PermissionRequest` fires at once for the same prompt and carries the tool, while `Notification` comes about 6 s later with only a fixed message; a late one after the user has already answered Yes would mark a working agent waiting again. The adapter therefore registers `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PermissionRequest`, `Stop`, `StopFailure` and `SessionEnd`, all with matcher `""`.

Also registered and never fired: `PermissionDenied` (it reports denials by auto mode's classifier, not the user's "No"). `Notification` with `idle_prompt` did not fire within 90 s at rest (a2, after `Stop-4`), so it is not used. The `PermissionRequest` hook prints nothing, so it makes no decision and the prompt still shows (`screens/approval-write.txt`); the adapter must never return a decision from it (TD §2).

**Coverage:** all five DuoHive events have a hook (`HookCoverage` complete, `last_reply` from a hook), with one exception that applies to every CLI: no hook reports the user's answer to an approval prompt, so while an agent is waiting, settled screen reads apply whatever the coverage (at rest → finished/idle, busy → working; plan D2, TD §4.2). Three gaps are not events but transitions with no hook, and go to the other sources (S1.13):

- **Approval answered No:** the turn ends with "User rejected write to …" and the prompt returns, but no `Stop`, `PostToolUse` or `PermissionDenied` fires (`hooks/index.log` after `Notification-2`; `screens/after-approve-no.txt`). The agent stays waiting until a settle read finds it at rest, which the waiting exception above allows despite complete coverage. An answer of Yes is reported only by the tool's `PostToolUse`, when the tool ends, so a long-running tool also needs the screen read (busy → working).
- **Trust dialog:** appears before `SessionStart` (S1.8), so a new directory sits in `starting` with no hook.
- **Crash:** `kill -9` fires no `SessionEnd`; tmux reports the death (S1.9).

Global settings still apply: `--settings` adds to the user's settings, so the user's own hooks and plugins run too (here a memory plugin's `SessionStart` output and "4 async Stop hooks completed" appear on screen, `screens/at-rest-no-task.txt`, `screens/approval-write.txt`). DuoHive's hooks are additional and do not depend on them.

### S1.4 Last reply

- **Hook:** `Stop` carries the final assistant text as `last_assistant_message` (`hooks/Stop-2.json`: "File created at `/private/tmp/duohive-spike/work/hello.txt` with content \"hi\"."). Extracted as-is to `replies/Stop-<n>.last_assistant_message.txt`. This is the primary source; no file read is needed.
- **Transcript (fallback):** `transcript_path`, `~/.claude/projects/<cwd with / and . as ->/<session_id>.jsonl`, one JSON object per line. Many entry types (`attachment`, `mode`, `permission-mode`, `last-prompt`, `ai-title`, `system`, `file-history-snapshot`) surround the conversation; only `type: "user"` and `type: "assistant"` matter (`replies/transcript-a1.jsonl` keeps only those). An assistant message is split over several entries, one per content block (`thinking`, `text`, `tool_use`), sharing `message.id`.
- **Extraction rule (transcript):** skip entries with `isSidechain: true`; a turn starts at a `user` entry whose `message.content` is a string (tool results are arrays); the reply is the `text` blocks of the last `assistant` message (`message.id`) in that turn that has any, joined. Applied to `replies/transcript-a1.jsonl`, it gives exactly `last_assistant_message` for all three completed turns (`HIVE-SENTINEL`, the `hello.txt` line, `OK`). The denied turn has no text; its tool result entry carries `"toolDenialKind": "user-rejected"`.

### S1.5 MCP

`--mcp-config <run>/mcp.json` with `{"mcpServers": {"duohive": {"type": "stdio", "command": "python3", "args": [".../mcp-dummy.py"]}}}`. The `/mcp` dialog lists it as `✔ duohive  1 tool` (`screens/mcp-list.txt`), with no approval dialog (unlike a project `.mcp.json`). It is not written anywhere: the project's entry in `~/.claude.json` keeps `mcpServers: {}` (S1.12). The tool's name for Claude is `mcp__duohive__ping`; it was not called (that would show an approval prompt, like any MCP tool). `--strict-mcp-config` exists to drop the user's other servers; DuoHive does not pass it, so the user's servers stay available.

### S1.6 Model and effort

- **Flags:** `--model <alias|full id>` (aliases in `--help`: `fable`, `opus`, `sonnet`; `haiku` also works and resolved to `claude-haiku-4-5-20251001`, `hooks/SessionStart-1.json`). `--effort <low|medium|high|xhigh|max>`.
- **Effort on a model without it:** `--effort low` with Haiku 4.5 starts with no error; the `/model` picker says "Effort not supported for Haiku 4.5" (`screens/model-picker.txt`) and, on Opus 5.5, "Low effort" (`screens/model-picker-opus.txt`), so the flag applies where supported and is ignored otherwise.
- **Listing:** no non-interactive model listing ("no listing"). The only list is the `/model` picker, whose Enter "becomes the default for new sessions", a write to the user's settings, so DuoHive never drives it (it was closed with `Esc`; `~/.claude/settings.json` unchanged, `screens/model-closed.txt`). Fallback: read the `--model` aliases and the `--effort` choices from `claude --help` at runtime, and let the user type any other model.

### S1.7 Screens

Rules match the screen with trailing blank rows dropped and each line's trailing whitespace trimmed. The last two lines are the status line (here the user's own custom one) and the mode line (`⏸ manual mode on`), so rules must not use the last line; they anchor on the input box, a `❯` line between two full-width `─` rules.

| State | Distinguishing text | Fixture |
|---|---|---|
| Trust dialog (start-up) | `Quick safety check: Is this a project you created or one you trust?` and `Yes, I trust this folder`; the default choice is `❯ No, exit`, so `Enter` alone quits | `screens/startup-trust.txt` |
| Working | a line just above the input box matching `^\S (\S.*)… \(\d+s` (spinner glyph, verb, `…`, elapsed time), e.g. `✽ Elucidating… (1s)`, `· Architecting… (2s · thinking)` | `screens/working-1.txt`, `screens/working-2.txt`, `screens/working-3.txt` |
| Approval prompt | no input box; `Do you want to …?` then `❯ 1. Yes` … `3. No` and `Esc to cancel · Tab to amend` | `screens/approval-write.txt`, `screens/approval-write-2.txt` |
| At rest | input box present, no working line; after a turn the line above it is `✻ <Verb>ed for <n>s · done <time>` (no `…`) | `screens/at-rest-no-task.txt`, `screens/at-rest-after-turn.txt`, `screens/after-approve-yes.txt`, `screens/after-approve-no.txt`, `screens/with-task-done.txt` |
| Exited | `Resume this session with:` and `claude --resume <id>`, then tmux's `Pane is dead (status 0, …)` | `screens/after-exit.txt` |
| Killed | the last frame, then tmux's `Pane is dead (signal kill, …)` | `screens/after-kill9.txt` |

Other screens: a slash-command menu while `/exit` is typed (`screens/exit-typed.txt`), the `/mcp` and `/model` dialogs (`screens/mcp-list.txt`, `screens/model-picker.txt`), and the multi-line paste in the input box (`screens/paste-before-enter.txt`). 1.5 s after a launch with a task the screen was still blank (`screens/startup-with-task-1s.txt`).

### S1.8 Ready

- **Without a first prompt:** `SessionStart` (`source: startup`) fires when the input box is drawn, about 1–2 s after launch in a trusted directory. Typing before that is not needed: DuoHive sends no keys until then.
- **With a first prompt** (`claude … "<task>"`): `SessionStart` then `UserPromptSubmit` for the task one second later (`hooks/index.log` 00:46:30 → 00:46:31); the task is submitted by Claude Code itself, with no keys. **`--` before the task:** accepted, and required for a task that starts with `-`: `claude --model haiku -p -- "-rf reply with the single word OK"` replied `OK` (exit 0), while the same command without `--` failed with `Error: --resume requires a valid session ID …` (`-rf` read as `-r f…`, exit 1). Checked in `-p` mode, which shares the option parser with the interactive launch; so the adapter puts `--` before the task.
- **Start-up prompts:** the workspace-trust dialog, shown the first time Claude Code runs in a directory (`screens/startup-trust.txt`). It comes before `SessionStart`, so no hook fires until it is answered; with a first prompt, the task waits behind it. Answering "Yes" records `hasTrustDialogAccepted: true` for that directory in `~/.claude.json` (Claude Code's own write, S1.12); later launches there show no dialog (a2). It is an approval, so DuoHive does not answer it: the screen rule marks the agent waiting `~` and the user answers in the pane. In the spike it was answered with `Down`, `Enter`. Also seen: a one-line tmux notice above the `/mcp` dialog, "tmux focus-events off · add 'set -g focus-events on' …" (`screens/mcp-list.txt`), which is not a prompt; DuoHive's own tmux config can set `focus-events on`. Login and update prompts did not appear (the account was signed in, and the pinned version was current); their text is not captured here.

### S1.9 Quit

`/exit` typed (`send-keys -l /exit`), then `Enter`: exit status 0 (`#{pane_dead_status}` 0) and `SessionEnd` with `reason: "prompt_input_exit"` (`hooks/SessionEnd-1.json`, `screens/after-exit.txt`). The slash-command menu that opens while typing does not change what `Enter` runs (`screens/exit-typed.txt`). Quit keys: `Text("/exit")`, `Enter`. Killed with `kill -9`: `#{pane_dead}` 1 and `#{pane_dead_status}` empty, so a signal death has no exit status (the spike ran tmux 3.7c, where `#{pane_dead_signal}` also gave `kill`; that format exists only from tmux 3.3, and DuoHive supports 3.2, so it is not relied on); no `SessionEnd` (`screens/after-kill9.txt`, `hooks/index.log`), and Claude Code records `lastGracefulShutdown: false` for the project.

**Stop check (2026-10-04, 2.1.289):** `/exit` `Enter` after DuoHive's `Escape`, keys back to back, exited in every case but one race: a turn interrupted before any output puts its prompt back in the input box, and with a pause after `Escape` `/exit` lands after it and is sent as part of a new prompt. So the quit keys are `C-c` (clears the box) `/exit` `Enter`, sent with 150 ms between keys; this exited at rest, with an approval open (declined, no file) and while working (TD §5.5).

### S1.10 Paste

`load-buffer` of a two-line task, `paste-buffer -p` (bracketed paste), then `Enter`: both lines land in the input box without submitting (`screens/paste-before-enter.txt`), and `Enter` submits them as one turn: one `UserPromptSubmit` whose `prompt` is `"This is a two-line task.\nReply with the single word OK and use no tools."` (`hooks/UserPromptSubmit-4.json`), reply `OK` (`replies/Stop-3.last_assistant_message.txt`). Submit key: `Enter`.

### S1.11 Approvals untouched

The launch command (`/tmp/duohive-spike/run/<agent>/command.txt`) is `claude --append-system-prompt … --settings … --mcp-config … --model haiku [--effort low] [task]`: no `--dangerously-skip-permissions`, `--allow-dangerously-skip-permissions`, `--permission-mode` or `--allowedTools`. Every payload has `permission_mode: "default"`, and a file write prompted both times (`screens/approval-write.txt`, `screens/approval-write-2.txt`, `hooks/PermissionRequest-1.json`). Option 2 of the prompt ("Yes, and switch to accept edits … for this session") is the user's to choose.

### S1.12 Global config untouched

| File | Before | After a full cycle (2 launches, 6 turns, `/exit`, `kill -9`) |
|---|---|---|
| `~/.claude/settings.json` | `347192aa21dc3e027cbd40f7f1812787cd0d0d65` | `347192aa21dc3e027cbd40f7f1812787cd0d0d65` (equal) |
| `~/.claude.json` | `17702bf40022d9cc7ddb1276f7b921ce02e40fd1` | `59551d442f544281ce910ac47f2d7a62d32ceb96` (changed) |

There is no `~/.claude/settings.local.json`. `~/.claude.json` is Claude Code's own state file, rewritten by every running session: it changed between two checksums taken before any spike launch (`5057922…` → `17702bf…`) while other sessions ran. A key-level diff of before and after shows, from the spike's launches:

- `projects["/private/tmp/duohive-spike/work"]` added: `hasTrustDialogAccepted: true` (from answering the trust dialog), the last session's cost, tokens, durations and id, `lastGracefulShutdown: false` (after the `kill -9`), and empty `allowedTools`, `mcpServers`, `enabledMcpjsonServers`;
- counters: `numStartups`, `tipsHistory`, `tipLifetimeShownCounts`, `pluginUsage.*`.

The rest of the diff (another project's stats, cache slots) came from other sessions. All of it is Claude Code's normal bookkeeping for any launch; nothing DuoHive passes per launch (hooks, MCP server, instructions, model, effort) was persisted. So the S1.12 check for the adapter is: `~/.claude/settings.json` byte-equal, and in `~/.claude.json` the launched directory's `allowedTools` and `mcpServers` stay empty.

### S1.13 Fallbacks and TD changes

No mechanism is missing: instructions, hooks, MCP, model and effort are all per-launch flags, so no temporary file in `run/<agent>/` is needed beyond the `--settings` and `--mcp-config` files themselves. The gaps and their fallbacks:

| Gap | Fallback | Fixture |
|---|---|---|
| Approval answered No: no hook leaves waiting | tmux activity, then the settle read: input box, no working line → at rest; applied while waiting whatever the coverage (D2) | `hooks/index.log`, `screens/after-approve-no.txt` |
| Approval answered Yes: no hook at the answer itself | `PostToolUse` (or `Stop`) when the tool ends; before that, a settled busy screen while waiting → working (D2) | `hooks/PostToolUse-1.json` |
| Trust dialog before `SessionStart` | screen rule → waiting `~`; the user answers it (`startup_prompts` true) | `screens/startup-trust.txt` |
| Crash: no `SessionEnd` | pane death from the activity poll (tmux 3.7c in the spike); a signal death has an empty `#{pane_dead_status}`, so it is errored "exited unexpectedly" with no status; the signal can be named only where tmux ≥ 3.3 provides `#{pane_dead_signal}` | `screens/after-kill9.txt` |
| No model listing | `--model` aliases and `--effort` choices from `claude --help`; other models typed | `screens/model-picker.txt` |

TD edits (`docs/design/technical-design.md`):

- **§5.2 Claude Code row:** hooks column names the hook events; "effort setting" → `--effort`; replies column → `last_assistant_message` in the `Stop` payload, with the transcript as fallback.
- **§5.2 notes:** a "Spike S1" bullet (no fallback file needed; the three gaps above and where they are covered; no model listing and the picker writes the user's default); the model-and-effort bullet says where Claude Code's lists come from.
- **§6.5 Replies:** Claude Code's reply comes from `last_assistant_message` in the `Stop` payload; the transcript is the fallback.
- **§4.1 tmux-activity row:** the poll format is unchanged; it notes that a CLI killed by a signal leaves `#{pane_dead_status}` empty, has no exit status and is errored "exited unexpectedly".
- **§4.2:** the intro adds the waiting exception (settled screen reads apply while waiting whatever the hook coverage); the unexpected-exit row says "non-zero status or no status (killed by a signal)".
- **§5.5 Failed launch or crash:** a signal death has no exit status and shows "exited unexpectedly", naming the signal only where tmux ≥ 3.3 provides `#{pane_dead_signal}`.

Plan edits (`docs/plans/phase-1-plan.md`, review fixes): D2 and Task 12's screen-read rules and test descriptions add the waiting exception; D22 and Task 20 take Claude Code's reply from `last_assistant_message` in `parse_hook`, with the transcript read by `enrich_hook` only when the field is missing.

### S1.14 Addendum: DuoHive's own MCP tools on Claude Code 2.1.302 (Task 3.2)

Measured 2026-10-18 on macOS. A throwaway tmux server and a temporary data directory; a stand-in `run.sock` server logged each request with its token; Claude Code was launched with DuoHive's per-launch files (`--settings` with `permissions.allow`, `--mcp-config` naming `duohive mcp`). The author's own default mode is auto, so the check switched the session to manual (`shift+tab`, not saved). The author's configured model ran the turns.

| Check | Result |
|---|---|
| Tool name | `mcp__duohive__list_agents` |
| Pre-approval | `mcp__duohive__*` in the per-launch `--settings` file's `permissions.allow` runs the tool with no prompt in manual mode |
| Other tools | A Write still prompts |
| Identity | The helper got `DUOHIVE_TOKEN`: the stand-in server's log shows the launch's token |
| `~/.claude/settings.json` | Byte-equal before and after |
| `~/.claude.json` | The launched directory's entry has `allowedTools: []` and `mcpServers: {}`; the trust record in it is Claude's own |
| Silent calls | Claude Code moved a DuoHive call to a background task after 120 s, and ended a silent one at 1800 s (`sent no response or progress for 1800s; aborting … set a per-server "timeout" (ms)`) |
| Per-server `timeout` | Honoured in the per-launch `mcp.json`: with `120000` the call ended at 309 s instead of 1800 s |

The adapter writes `"timeout": 3690000` (61.5 min, past the helper's 60 min 30 s wait for `wait_for_agent`; commit `46fd597`). With `"timeout": 3690000` in the per-launch `mcp.json`, Claude Code 2.1.302 ended the 60-minute `wait_for_agent` at its own limit: "timed out after 3690s" (started 11:56:58, ended 12:58). The call had moved to a background task after 120 s. The run also showed that the helper answered requests one at a time, so a long call blocked the agent's other calls; fixed in `c5b4a6c` (each request in its own task).

## S2 OpenCode

Code: `spikes/s2-opencode/` (`launch.sh`, `plugin.js`, `record-hook.sh`, `mcp-dummy.py`, `cap.sh`, `keys.sh`, `export.py`). `launch.sh <agent> [task]` writes `opencode.json` (the per-launch config), `instructions.md` and `command.txt` to `/tmp/duohive-spike/run/<agent>/` and starts `opencode` in a window of `tmux -L duohive-spike` (tmux 3.7c, 120×40, `remain-on-exit on`, a clean environment), with `OPENCODE_CONFIG=<run>/opencode.json`, `DUOHIVE_TOKEN` and the plugin's own variables set on the window. The provider key `PROVIDER_API_KEY` (from the user's `~/.zshenv`) is passed to the window and never written to a file; DuoHive's own tmux server inherits it the same way. `plugin.js` appends every bus event to `events.jsonl` and runs `record-hook.sh <agent> <name>` with the event's JSON on stdin for the events below; `record-hook.sh` saves stdin to `hooks/<name>-<n>.json` and a line to `hooks/index.log`. `export.py` copies the raw captures into the fixtures with home paths changed to `/HOME` and the user name replaced, drops `message.part.delta` and `plugin.added` from the event log, and writes one reply file per turn.

Fixtures: `crates/duohive-cli/tests/fixtures/opencode/1.18.34/` (paths below are relative to it). Screens are raw `capture-pane -p -J` output, padding included. `hooks/events.jsonl` is the full ordered event stream (minus streaming deltas), with a millisecond time `t` on each line.

Scenarios, all with `--model example/test-model-01` (the cheapest model configured: the user's `small_model`, a Example-proxied "Test Model 01", cost reported as 0) in the throwaway directory `/private/tmp/duohive-spike/work-oc` (new to OpenCode, not a git repo), on 2026-10-04. a1 ran the first plugin version, which forwarded `session.idle` as is; from a2 on the plugin attaches the reply to it (`session.idle.reply`) and also probes `dispose` and process exit. a5–a7 ran after the review with the plugin's `config` hook enabled (`SPIKE_COMPOSE=1`); their captures are the `review-` files (`hooks/review-index.log`, `hooks/review-events.jsonl`, `screens/review-*.txt`).

| Agent | Scenario | Hooks (`hooks/index.log`) |
|---|---|---|
| a1 | start with no task, default permissions | `plugin.init-1` |
| a1 | sentinel turn | `session.created-1`, `hook.chat.message-1`, `session.status-1` (busy) … `session.idle-1` |
| a1 | write `hello.txt`: **no approval prompt**, written at once | `hook.chat.message-2`, `hook.tool.execute.before-1`, `hook.tool.execute.after-1`, `session.idle-2` |
| a1 | quit with `/exit` `Enter` (first plugin version: no `dispose` handler) | nothing |
| a2 | start with a task (write `yes.txt`), per-launch `permission: {edit: ask, bash: ask}`; approval answered "Allow once" | `plugin.init-2`, `hook.chat.message-3`, `session.created-2`, `hook.tool.execute.before-2`, `permission.asked-1`, `permission.replied-1` (`once`), `hook.tool.execute.after-2`, `session.idle.reply-1` |
| a2 | write `no.txt`, approval answered "Reject" | `hook.chat.message-4`, `hook.tool.execute.before-3`, `permission.asked-2`, `permission.replied-2` (`reject`), `session.idle.reply-2` |
| a2 | two-line task pasted with `paste-buffer -p`, then `Enter` | `hook.chat.message-5`, `session.idle.reply-3` |
| a2 | MCP tool name turn | `hook.chat.message-6`, `session.idle.reply-4` |
| a2 | quit with `/exit` `Enter` | `hook.dispose-1` |
| a3 | start with a hostile task (`--prompt=-rf $(id) …`) | `plugin.init-3`, `hook.chat.message-7`, `session.idle.reply-5` |
| a3 | turn, then `kill -9` of the `opencode` process mid-turn | `hook.chat.message-8`, `session.status-32`, `-33` (busy), then nothing |
| a4 | start with no task, then `C-c` at the empty prompt | `plugin.init-4`, `hook.dispose-2` |
| a5 (review) | no `permission` key in the file; the plugin's `config` hook composes it (S2.11); start-up timing at 0.1 s; write `c.txt`, prompt answered Reject; `/exit` | `review-plugin.init-1`, `review-permission.asked-1`, `review-permission.replied-1`, `review-session.idle.reply-1`, `review-hook.dispose-1` |
| a6 (review) | paste `Reply with the single word EARLY.` + `Enter` 0.02 s after the plugin loaded: **lost** | `review-plugin.init-2`, then nothing until `review-hook.dispose-2` |
| a7 (review) | the same paste right after the first `catalog.updated`: submitted and answered | `review-plugin.init-3`, `review-session.idle.reply-2` (`EARLY`), `review-hook.dispose-3` |

### S2.1 Version

`opencode --version` → `1.18.34` (a bare version, no name). Regex: `^(\d+)\.(\d+)\.(\d+)$`; the tested major.minor is `1.18`. The binary is `~/.bun/bin/opencode` (a Bun-compiled executable; the pane process shows as `opencode.exe` in `#{pane_current_command}`). The session carries the version: `session.created` → `properties.info.version` = `"1.18.34"` (`hooks/session.created-1.json`), and the TUI's start screen shows it bottom right (`screens/at-rest-no-task.txt`).

### S2.2 Standing instructions

The per-launch config file's `instructions` list: `OPENCODE_CONFIG=<run>/opencode.json` with `"instructions": ["<run>/instructions.md"]`. OpenCode merges the `OPENCODE_CONFIG` file over the user's global `~/.config/opencode/opencode.jsonc` (`opencode debug config` showed the global `model`, `provider` and `plugin` entries kept, and DuoHive's `instructions`, `mcp` and plugin added), and adds instruction files to the system prompt the way it adds `AGENTS.md`, so OpenCode's own build prompt and the user's rules stay. Verified by the sentinel: instructions "If you are asked for the sentinel, reply with the single word HIVE-SENTINEL and nothing else", task "What is the sentinel?", reply `HIVE-SENTINEL` (`replies/a1-turn-1.from-events.txt`, `screens/at-rest-after-turn.txt`). a1 ran in a directory with no earlier session.

No DuoHive-owned agent definition is needed (the TD's starting point): the default `build` agent with an added instructions file is the same model as Claude Code's `--append-system-prompt`. An agent definition with its own `prompt` was not tried. `OPENCODE_CONFIG_DIR` is not needed either.

### S2.3 Hooks

OpenCode has no command hooks; its extension point is a JS plugin, loaded per launch from the same config file: `"plugin": ["file://<path>/plugin.js"]`. The list is **concatenated** with the user's global plugins (here `superpowers` stays loaded; the TUI's `/status` lists "2 Plugins", `screens/status-dialog.txt`). The plugin is an `async (ctx) => hooks` function; it receives every bus event through its `event` hook and has typed hooks (`chat.message`, `tool.execute.before`/`after`, `permission.ask`, `dispose`, …). The plugin runs inside the `opencode` process (Bun), which inherits the window's environment, so `DUOHIVE_TOKEN` and the plugin's own variables reached every hook (`token=set` on every line of `hooks/index.log`, and the hook's parent is the `opencode` process, the pane process).

**How a payload reaches `duohive hook`:** the plugin spawns the hook command itself, `Bun.spawn([<hook_exe>, "hook", <agent>, <event>], {stdin: <JSON bytes>})`, as an argv (no shell), and writes the event's JSON to its **stdin** then closes it, so `duohive hook` reads the payload exactly as it does for Claude Code (TD §4.1 holds). The hook exe and agent name reach the plugin through environment variables set on the window (the spike used `SPIKE_HOOK` and `SPIKE_AGENT`; the adapter's names are its own).

| OpenCode source (plugin) | DuoHive event | Fires | Payload fields used | Fixture |
|---|---|---|---|---|
| the first `catalog.updated` bus event after the plugin loads, or the first prompt's event (`session.created` or the `chat.message` hook), whichever comes first; 3 s after load if neither has come | `session-start` | once per launch. **Not** the plugin load itself: that comes about 0.8–1 s before the input box is drawn, and a paste sent then is lost (S2.8). The first `catalog.updated` came 1.05–1.23 s after load, after the input box (a1, a5, a6, a7); with a first prompt, `session.created` and `chat.message` came about 0.8 s after load and before any `catalog.updated` (a2, a3). OpenCode's `session.created` comes only with the first prompt, so it cannot be the start signal alone | none needed | `hooks/review-events.jsonl` (a5–a7 `plugin`/`catalog.updated` times), `hooks/events.jsonl`, `hooks/plugin.init-1.json` … `-4.json` |
| `event` `session.status` with `status.type` = `busy` | `busy` | when a prompt is submitted (a first-prompt task included) and at each model step, several times per turn | `sessionID` | `hooks/session.status-1.json`, `-11.json` |
| `chat.message` hook | `busy` | when a prompt is submitted, before its `session.status` | `output.parts[].text` (the prompt, multi-line kept) | `hooks/hook.chat.message-1.json` … `-8.json` |
| `tool.execute.before` / `tool.execute.after` hooks | `busy` | around each tool call; `before` comes before the permission prompt | `input.tool`, `output.args` | `hooks/hook.tool.execute.before-2.json`, `hooks/hook.tool.execute.after-2.json` |
| `event` `permission.asked` | `needs-input` | at once when the approval prompt is shown (same second as `tool.execute.before`) | `permission` (`edit`), `metadata.filepath`, `metadata.diff` (the card's prompt text), `id` | `hooks/permission.asked-1.json`, `-2.json` |
| `event` `permission.replied` | `busy` | at once when the user answers; `reply` is `once`, `always` or `reject` | `reply`, `requestID` | `hooks/permission.replied-1.json` (`once`), `-2.json` (`reject`) |
| `event` `session.idle` | `turn-end` | once when a turn ends, normally or after a "Reject" (the rejected turn ends at once with no reply) | `sessionID`; the plugin adds the reply (S2.4) | `hooks/session.idle-1.json`, `-2.json`, `hooks/session.idle.reply-1.json` … `-5.json` |
| `dispose` hook | `session-end` | on `/exit` and on `C-c` at the empty prompt, before the process exits 0 | none (`{}`) | `hooks/hook.dispose-1.json`, `-2.json` |

Also recorded and not mapped: `session.created` (first prompt only), `session.updated`, `message.updated` (`message.updated.completed-*.json`: a finished assistant message, `finish` is `stop` or `tool-calls`); `session.status` `idle` (just before `session.idle`, redundant). The `permission.ask` plugin hook **never fired** in 1.18.34 although a prompt was shown twice (the plugin package installed globally is `@opencode-ai/plugin` 1.17.9; the bus event `permission.asked` is the working path); the adapter must not rely on it, and must never set a permission decision from the plugin (TD §2). A `process.on("exit")` handler in the plugin did not run on `/exit` (only `dispose` did, `hooks/events.jsonl`). Not observed in the spike, so not mapped from evidence: `question.asked` / `question.replied` / `question.rejected` (OpenCode's `question` tool, which also waits for the user; by the same logic `needs-input` and `busy`) and `session.error` (a failed model call).

**Order:** the plugin's hook calls race. Spawning one process per event without waiting delivered 19 of 83 forwarded events out of bus order, and once a `session.status` `busy` sent before `session.idle` arrived **after** it (`hooks/session.status-22.json` after `hooks/session.idle.reply-3.json` in `hooks/index.log`; bus order in `hooks/events.jsonl`), which would leave a finished agent marked working. The adapter's plugin must therefore deliver hooks in event order, and should forward `busy` only on a change (one per idle → busy transition, plus after `permission.replied`), since `session.status` `busy` repeats at every step.

**Never disturb OpenCode (plan Review Focus 1, applied to the plugin):** the plugin's hooks return to OpenCode at once; each delivery is queued on one internal promise chain, so deliveries run in event order without OpenCode waiting for any of them. A delivery that throws (`Bun.spawn` throws synchronously when the exe is missing), rejects or exits non-zero is caught and dropped; nothing is ever thrown into OpenCode. The child's stdout and stderr are ignored. A delivery that hangs is killed after a bound (2 s; `duohive hook` itself finishes in under 1 s) and the chain goes on. In `dispose`, the plugin waits for the pending chain for at most 1 s, then sends `session-end` with a synchronous spawn (`spawnSync`, also bounded), because an async child started during shutdown may not run: the spike's `dispose` used `Bun.spawnSync` and its hook arrived both times (`hooks/hook.dispose-1.json`, `-2.json`).

**Coverage:** all five DuoHive events have a source (`HookCoverage` complete, `last_reply` from a hook). Unlike Claude Code, OpenCode also reports the user's answer to an approval prompt (`permission.replied`), and a "Reject" ends the turn with `session.idle` (`hooks/index.log` lines for `permission.replied-2`, `session.idle.reply-2`; `screens/after-approve-no.txt`), so neither answer needs the screen. The waiting exception (TD §4.2) still applies to OpenCode and is harmless here. The remaining gaps are in S2.13: a crash (`kill -9`) fires no `dispose`; no OpenCode event marks the start, so the plugin sends `session-start` on the first `catalog.updated` (or the first prompt), not at its own load, which comes before the input box is drawn (S2.8).

**Global settings still apply:** the user's global plugins and permissions stay in force (DuoHive's config is merged over them, S2.11). DuoHive's plugin is additional and does not depend on them. The plugin is also loaded by OpenCode's non-TUI subcommands given the same config (`opencode mcp list` and `opencode debug config` ran it, with `dispose` at the end); DuoHive runs only the TUI with this config.

### S2.4 Last reply

- **Hook (the plugin):** at `session.idle`, the reply is the text of the last assistant message of the turn. The plugin keeps it from the event stream: for each `message.part.updated` whose `part.type` is `text`, with `part.time.end` set and not `synthetic`, it stores `part.text` by `messageID` and `part.id`; a `message.updated` with `info.role` = `user` starts a new turn (no reply yet); at `session.idle` for that `sessionID` the reply is the stored text parts of the last assistant message that had any, joined in order, or none. The plugin adds it to the `session.idle` payload as `duohive_last_reply` (the field Task 20's `parse_hook` already reads), so `parse_hook` reads it from the payload and `enrich_hook` stays a no-op.
- **Check against the server API:** the plugin also asked OpenCode's own API (`ctx.client.session.messages({path: {id}})`; last assistant message after the last user message with any text part). Both gave the same text for all five a2/a3 turns (`hooks/session.idle.reply-1.json` … `-5.json`: `"Created yes.txt"`, `null` after the Reject, `"OK"`, `"duohive_ping"`, `"OK"`; `replies/session.idle.reply-<n>.duohive_last_reply.txt`). The event-stream rule needs no API call, so it is the one to use; the API is the fallback inside the plugin.
- **Offline (fallback):** the same rule applied to a1's event log gives `HIVE-SENTINEL` and `Created hello.txt.` (`replies/a1-turn-1.from-events.txt`, `-2`), and `opencode export <sessionID>` gives the session as JSON (`info`, `messages[]` with `info.role` and `parts[]`; `replies/export-a1.json`), where the same rule (the `text` parts of the last assistant message of a turn; tool-call steps are separate assistant messages with `finish: "tool-calls"` and no text) gives the same replies. Sessions live in `~/.local/share/opencode/opencode.db` (SQLite), not in a per-session file, so DuoHive does not read them directly.
- A turn rejected at the approval prompt has no reply (`null`).

### S2.5 MCP

The same per-launch config file: `"mcp": {"duohive": {"type": "local", "command": ["python3", "<path>/mcp-dummy.py"], "enabled": true}}`. Listed as connected by the TUI's `/status` dialog ("1 MCP Servers · duohive Connected", `screens/status-dialog.txt`) and the start-screen footer ("⊙ 1 MCP", `screens/startup-a1-6s.txt`), and by `OPENCODE_CONFIG=<run>/opencode.json opencode mcp list` ("✓ duohive connected"). The tool's name for the model is `duohive_ping` (`<server>_<tool>`): asked for it without calling it, the model replied `duohive_ping` (`replies/session.idle.reply-4.duohive_last_reply.txt`, `screens/mcp-tool-name.txt`); it was not called. With the build agent's default `"*": "allow"`, an MCP tool call would not prompt (S2.11). Nothing was written to the global config (S2.12). The dummy server process ended with OpenCode, even after `kill -9`.

### S2.6 Model and effort

- **Model:** `--model <provider>/<model>` (`-m`), e.g. `example/test-model-01`; shown in the input box ("Build · Test Model 01 (Example)", the provider's display name shortened in the fixtures) and in every assistant message (`modelID`, `providerID`, `hooks/message.updated.completed-1.json`).
- **Effort:** OpenCode calls it a model *variant* (provider-specific: e.g. `low`/`medium`/`high`/`xhigh`/`max` for Anthropic models, none for the Example models here). `--variant` exists only on `opencode run`, not on the TUI. For the TUI it is set in the per-launch config on the agent: `"agent": {"build": {"variant": "<v>"}}`; `opencode debug agent build` with such a file shows `variant` resolved on the build agent (checked with `anthropic/claude-opus-4-8` and `low`, config only; no turn was run with a variant, to save usage, and the model used has no variants). The TUI remembers per-model variant picks in `~/.local/state/opencode/model.json` (user state, never written by DuoHive).
- **Listing:** non-interactive. `opencode models [provider]` prints one `provider/model` per line (0.6 s here; 117 models across 6 providers); `opencode models --verbose` adds a JSON object per model, whose `variants` keys are the efforts that model takes (empty for the Example models, e.g. `["low","medium","high","xhigh","max"]` for `anthropic/claude-opus-4-8`). `--refresh` refetches the catalog from models.dev; DuoHive does not pass it.

### S2.7 Screens

Rules match the screen with trailing blank rows dropped and each line's trailing whitespace trimmed, read from the last non-empty line up. The TUI fills the pane; the last non-empty line is OpenCode's footer, except under an approval prompt, which replaces the input box and footer.

| State | Distinguishing text | Fixture |
|---|---|---|
| Approval prompt | `△ Permission required` and a line with `Allow once`, `Allow always`, `Reject` (and `enter confirm`); no input box, the last non-empty line is a bare `┃`. The selected choice is shown by colour only (`capture-pane -p` cannot see it; Reject was checked with `-e`) | `screens/approval-write.txt`, `screens/approval-write-2.txt`, `screens/approval-reject-selected.txt` |
| Working | the input box's bottom border (`╹▀▀…`) is present and the footer line just below it contains `esc interrupt`, after a progress bar of `■`/`⬝` glyphs, e.g. `■■■⬝⬝⬝⬝⬝  esc interrupt … ctrl+p commands` | `screens/working-1.txt`, `screens/working-2.txt`, `screens/write-default-3s.txt`, `screens/after-approve-yes-1s.txt`, `screens/startup-with-task-5s.txt` |
| At rest | positive marker: the input box's bottom border, a line of `╹` then only `▀`, is present, and the line just below it (the footer) does not contain `esc interrupt`. After a turn the footer is `<cwd>  <tokens>  ctrl+p commands`; at start it is `tab agents  ctrl+p commands`, with the logo and an `Ask anything…` input box above. After a turn the last assistant block ends with `▣  Build · <model> · <n>s` (with a duration; without one while working) | `screens/at-rest-no-task.txt`, `screens/at-rest-after-turn.txt`, `screens/after-approve-yes.txt`, `screens/after-approve-no.txt`, `screens/after-paste.txt`, `screens/with-task-done.txt` |
| Exited | `Session   <title>` and `Continue  opencode -s ses_…` (after `/exit`; `C-c` leaves a cleared pane), then tmux's `Pane is dead (status 0, …)` | `screens/after-exit.txt`, `screens/after-ctrl-c.txt` |
| Killed | the last frame, then tmux's `Pane is dead (signal kill, …)` | `screens/after-kill9.txt` |

These three rules (approval first, then the border and its footer) classified all 37 captures of the spike as the tables say: approval → NeedsInput, a footer with `esc interrupt` → Busy, every other screen with the border → AtRest, and no state for the blank start-up frames and dead panes (`screens/after-exit.txt` and `screens/after-ctrl-c.txt` have no border; `screens/after-kill9.txt` keeps the last busy frame, which the pane death overrides). The `Ask anything… "<example>"` placeholder changes from launch to launch (`"Fix broken tests"`, `"What is the tech stack of this project?"`), so a rule uses only `Ask anything…`. Other screens: the slash-command menu while `/exit` is typed (`screens/exit-typed.txt`), the `/status` dialog (`screens/status-dialog.txt`), a typed prompt before `Enter` (`screens/typed-before-enter.txt`), the multi-line paste in the input box (`screens/paste-before-enter.txt`), and a write with default permissions, no prompt (`screens/write-default-done.txt`).

### S2.8 Ready

- **Without a first prompt:** the plugin is loaded about 1.8–1.95 s after launch, and the input box is drawn about 0.8 s later (a5, screen polled every 0.1 s: plugin load +1.95 s, input box first seen +2.74 s, `screens/review-a5-first-box.txt`; a4: +1.84 s and ≤ +2.77 s). **A paste at plugin load is lost:** a6 pasted a one-line task with `paste-buffer -p` and `Enter` 0.02 s after the plugin loaded, and nothing was submitted (no `chat.message`, an empty input box 1.5 s later: `screens/review-early-paste-1.5s.txt`, `hooks/review-index.log`). Task 11 pastes as soon as an idle agent gets work, so `session-start` cannot be the plugin load. No OpenCode event marks the input box ready either, but the first `catalog.updated` after load came after it in every launch without a task (+1.05 to +1.23 s after load), and a7's paste sent right after it was submitted and answered (`screens/review-paste-after-catalog-1.5s.txt`, `hooks/review-session.idle.reply-2.json`: `EARLY`). So the plugin sends `session-start` on the first `catalog.updated`, or on the first prompt's event if that comes first (a launch with a task), or 3 s after load if neither comes. This was measured on 3 launches; it is an observed order, not a documented signal.
- **With a first prompt:** `--prompt=<task>` (a single `--prompt=` argument). OpenCode pre-fills the input box with the task and submits it itself, with no keys: the screen shows it in the box at +2.5 s (`screens/startup-with-task-5.txt`), then working (`screens/startup-with-task-6.txt`); hooks `plugin.init`, then `hook.chat.message` and `session.created` within a second (`hooks/index.log` 08:27:57 → 08:27:58). The positional argument is the **project directory**, not the task, so `--` cannot be used before the task; the `--prompt=<task>` form keeps a task that starts with `-` intact: `--prompt=-rf $(id) \`x\` it's reply with the single word OK` arrived verbatim as the prompt (`hooks/hook.chat.message-7.json`) and was answered (`replies/session.idle.reply-5.duohive_last_reply.txt`). A task containing a newline was checked through the paste path (S2.10) only, not through `--prompt=`.
- **Start-up prompts:** none. The directory was new to OpenCode and not a git repo, and no trust, login or update prompt appeared (the providers were already configured; OpenCode keeps no per-directory trust). `startup_prompts` is false. Not covered: a first run with no provider configured, and an update notice for a newer version.

### S2.9 Quit

`/exit` typed (`send-keys -l /exit`), then `Enter`: exit status 0 (`#{pane_dead_status}` 0), the plugin's `dispose` fires (`hooks/hook.dispose-1.json`), and the screen keeps `Continue  opencode -s ses_…` (`screens/after-exit.txt`); the slash-command menu that opens while typing does not change what `Enter` runs (`screens/exit-typed.txt`). Quit keys: `Text("/exit")`, `Enter`. A single `C-c` at the empty prompt also exits 0 at once and fires `dispose` (`hooks/hook.dispose-2.json`, `screens/after-ctrl-c.txt`); DuoHive does not use it (with text in the box or a turn running it may do something else; not tested). `/exit` while an approval prompt is shown was not tested; the stop path's kill after the grace period covers it. Killed with `kill -9`: `#{pane_dead}` 1, `#{pane_dead_status}` empty (`#{pane_dead_signal}` `kill` on tmux 3.7c), no `dispose` (`screens/after-kill9.txt`, `hooks/index.log`), the same as Claude Code (S1.9).

**Stop check (2026-10-04):** keys sent back to back fail. `/exit` and `Enter` with no gap left `/exit` in the box (3 of 3 at rest; 20 ms or more was enough). DuoHive's `Escape` sent with them was read with `/` as one Alt-key: with a write approval open, `Escape` `/exit` `Enter` answered `Allow once` (the external-directory prompt, then the edit prompt opened; 2 of 2). With 150 ms between keys (`Escape`, `/exit`, `Enter`) OpenCode declined the approval (no file) and exited 0, also at rest and while working; `Escape` alone declines the prompt (TD §5.5).

### S2.10 Paste

`load-buffer` of a two-line task, `paste-buffer -p` (bracketed paste), then `Enter`: both lines land in the input box without submitting (`screens/paste-before-enter.txt`), and `Enter` submits them as one turn: one `chat.message` whose text is `"This is a two-line task.\nReply with the single word OK and use no tools."` (`hooks/hook.chat.message-5.json`), reply `OK` (`replies/session.idle.reply-3.duohive_last_reply.txt`). Submit key: `Enter`.

### S2.11 Approvals untouched

The launch command (`/tmp/duohive-spike/run/<agent>/command.txt`) is `OPENCODE_CONFIG=<run>/opencode.json opencode --model example/test-model-01 [--prompt=<task>]`: no `--auto` (OpenCode's only approval-bypass flag: "auto-approve permissions that are not explicitly denied (dangerous!)"), and no `permission` key unless the spike asked for one (`SPIKE_PERMISSION=ask`, used for a2 and a3). DuoHive's adapter always sets it (decision in S2.13).

**OpenCode's default does not ask before a file write.** The resolved `build` agent (`opencode debug agent build`, with the user's config and DuoHive's file) starts with `{"permission": "*", "action": "allow"}`; it asks only for `doom_loop`, `external_directory` (outside the project and a list of allowed paths), and reading `*.env` files. The user's global config sets no `permission`. So with DuoHive's launch command and no permission key, a1's "Create a file hello.txt" was written at once with no prompt and no `permission.asked` (`screens/write-default-done.txt`, `hooks/index.log` a1 lines). That is OpenCode's own behaviour under the user's settings, not something DuoHive passes; DuoHive passes no bypass.

**Making it ask:** `"permission": {"edit": "ask", "bash": "ask"}`. With it as a static key in the `OPENCODE_CONFIG` file, both writes prompted (`screens/approval-write.txt`, `screens/approval-write-2.txt`, `hooks/permission.asked-1.json`, `-2.json`). `edit` covers the `write` tool (the payload's `permission` is `edit` for a `write` call, `hooks/hook.tool.execute.before-2.json`). In OpenCode the PRD's commit, push, merge, publish and delete approvals go through `bash`, which the default also allows.

**A static key can loosen the user's rules.** Checked without touching the real global config: a user config simulated in a temporary `XDG_CONFIG_HOME`, read with `opencode debug agent build` (no model call; `spikes/s2-opencode/merge-check.sh`, output in `spikes/s2-opencode/out/summary.txt`). A top-level `permission` key in the `OPENCODE_CONFIG` file **replaces** the user's value for that key: the user's `"edit": "deny"` became `ask`, and the user's `"bash": {"*": "allow", "rm *": "deny", "git push*": "ask"}` became a bare `ask`, losing the `rm *` deny. The object form (`{"*": "ask"}`) is merged key by key, which keeps the user's patterns, but still replaces a string (`"edit": "deny"` became `ask`) and the user's `*`. Agent-level rules (`agent.build.permission`) are applied after the top level and are not touched by the file: a user's `agent.build.permission.bash` `{"git commit*": "deny"}` survived every variant, and a user's `agent.build.permission.edit: "allow"` overrode DuoHive's static `ask` (writes would not prompt).

**So DuoHive composes it in the plugin's `config` hook** instead of a static key. The hook gets the user's resolved config before the agents are built, and for `edit` and `bash`: a value that is `allow` or absent at the top level becomes `ask`; a value that is `allow` at an agent's level becomes `ask`; `ask`, `deny` and every pattern other than `*` stay as the user wrote them; in a pattern object only `*` is changed, and only when it is `allow` or absent; a string shorthand `"permission": "allow"` is read as `{"*": "allow"}`. Checked by `merge-check.sh` against four user configs (none; top-level deny and patterns plus an agent-level deny; agent-level allow; `"permission": "allow"`): every `deny` and every pattern stayed, and every `allow` or absent value for `edit` and `bash` became `ask` (`out/summary.txt`, the "plugin config hook (compose)" lines). Live, with no `permission` key in the file and the hook on, a write prompted (a5: `screens/review-approval-write-composed.txt`, `hooks/review-permission.asked-1.json`). This is what was tested: the `edit` and `bash` keys at the top level and in `agent.<name>.permission`; other permission keys are not touched.

### S2.12 Global config untouched

`shasum` of every file in `~/.config/opencode/` (outside `node_modules`), and one checksum over all of `node_modules`, before the first spike command and after the last (4 launches, 7 turns, `/exit`, `C-c`, `kill -9`, and the `debug`/`mcp list`/`models`/`export` subcommands), and again after the review runs (3 more launches, 2 turns, `merge-check.sh`), equal both times:

| File | Before | After |
|---|---|---|
| `opencode.jsonc` | `3f62feb027442034dddc8cb1923d15eace10a04e` | equal |
| `opencode.jsonc.bak-20261003` | `1cfe7f3d63d9be0ba4308805d31f25bc98b5062c` | equal |
| `package.json` | `11b8cfb5b1b83becfab7fa15e28ee07440f35495` | equal |
| `package-lock.json` | `a61f6156fa84431d2cd344b0a869ad264e135fe6` | equal |
| `bun.lock` | `d068852b4110d6027f7cbad1111c1bf6f0d5ba56` | equal |
| `.gitignore` | `2b674e4135ea16ebd11f71dc62f0679a47336616` | equal |
| `node_modules/**` (all files) | `dad17a07a988b034cb043baa1751a9998df8a1ba` | equal |

A `file://` plugin is loaded in place; nothing was installed into the global config's `package.json` or `node_modules`.

OpenCode's own state files changed, as for any launch (observations; not snapshotted before, so not attributed key by key):

- `~/.local/share/opencode/opencode.db` (+ WAL): the spike's sessions and messages (all sessions live here; `opencode export` reads them).
- `~/.local/state/opencode/prompt-history.jsonl`: every prompt typed or passed with `--prompt=` was appended, so DuoHive's tasks will show in the user's OpenCode prompt history (up-arrow in the TUI).
- `~/.local/state/opencode/model.json`: rewritten; its `recent` list does not include the spike's model, and its `variant` map has an entry `"example/test-model-01": "default"`.
- `~/.cache/opencode/models.json`: the models.dev catalog cache, refreshed.

OpenCode also wrote to a config file it loaded: the **simulated** user config in `merge-check.sh`'s temporary `XDG_CONFIG_HOME` gained a `"$schema"` key, so OpenCode adds `$schema` to a global config file that lacks it. The real `opencode.jsonc` already has `$schema`, which is why its checksum held; DuoHive does not cause this and cannot prevent it.

Nothing DuoHive passes per launch (instructions, plugin, MCP server, permissions, model) was persisted in any of them. So the S2.12 check for the adapter is: every file in `~/.config/opencode/` byte-equal.

### S2.13 Fallbacks and TD changes

No mechanism is missing: instructions, hooks, MCP, permissions and effort all go in the one per-launch config file named by `OPENCODE_CONFIG` (a `LaunchFile` in `run/<agent>/`), the plugin is a second `LaunchFile` beside it (the asset `opencode-plugin.js`, loaded as `file://<run_dir>/opencode-plugin.js`), and the model is a flag. The gaps and their fallbacks:

| Gap | Fallback | Fixture |
|---|---|---|
| No OpenCode event at start, and the plugin load comes about 0.8 s before the input box: a paste then is lost | the plugin sends `session-start` on the first `catalog.updated` (seen after the input box every time), or on the first prompt's event, or 3 s after load | `screens/review-early-paste-1.5s.txt`, `screens/review-paste-after-catalog-1.5s.txt`, `hooks/review-events.jsonl` |
| Crash: no `dispose` | pane death from the activity poll, no exit status for a signal death (as S1) | `screens/after-kill9.txt` |
| Hook calls race (a `busy` arrived after `turn-end`) | the plugin awaits each `duohive hook` before the next, and sends `busy` only on change | `hooks/index.log`, `hooks/events.jsonl` |
| `permission.ask` plugin hook never fires | use the `permission.asked` / `permission.replied` bus events | `hooks/permission.asked-1.json` |
| File writes and shell commands do not prompt by default | the plugin's `config` hook makes `edit` and `bash` `ask` where the user's value is `allow` or absent, keeping `deny` and patterns (decision below) | `screens/write-default-done.txt`, `screens/review-approval-write-composed.txt`, `spikes/s2-opencode/out/summary.txt` |
| A static per-launch `permission` key replaces the user's value (can turn a `deny` into `ask`) | not used; the `config` hook composes instead | `spikes/s2-opencode/out/summary.txt` |
| No TUI flag for effort | `agent.build.variant` in the per-launch config | `opencode debug agent build` (S2.6) |
| Permission rules are decided by the last matching rule in key order (`rules.findLast`), with each agent's built-in rules before the user's top level and the user's agent block last (found in the Task 21 review). A key composed at the top level can therefore loosen a built-in: with `edit: ask` at the top level, plan's built-in `edit * deny` became `ask`. A `"*"` the user wrote after `edit`/`bash` also decides for them | the `config` hook leaves the top level alone. For each agent (the seven of `opencode agent list`, plus any in the user's `agent`), it rewrites the user's rules that match `edit` and `bash` (top level, then the agent's) into one pattern object placed last in that agent's block: same patterns and decisions, with `"*"` raised from `allow` to `ask`, and `"*": "ask"` added first only where the agent's built-in does not restrict the key (plan and explore `edit`; compaction, summary and title both). It only ever tightens | `opencode debug agent <name>` with a temporary `XDG_CONFIG_HOME`. With no user config, plan's edit stays `deny` (plan files `allow`), explore's edit and title's bash stay `deny`, and build's edit and bash are `ask`. `{"edit":"ask","*":"deny"}`, `{"bash":"allow","*":"deny"}`, agent plan `{"edit":"allow","*":"deny"}` and `{"edit":{"*":"ask"},"*":"deny"}` stay `deny`; `{"edit":"allow","*":"allow"}` gives build and plan `ask`. An agent defined elsewhere and absent from the config the hook sees is not composed (not measured). The launch pins `--agent=build` unless the user's flags pass `--agent` themselves (their choice; only the agents the hook composes are guarded). All-digit pattern keys (`"5"`) come first in a JS object whatever their place, so the pattern that would then decide for one is raised to keep its decision: `{"edit": {"5": "deny"}}` gave build `5`, `* deny` (edit `5` deny, every other edit deny rather than ask), and top `{"edit": {"?": "allow"}}` with build `{"edit": {"5": "deny"}}` gave `?`, `5 deny`, `* ask`, `? deny` (edit `5` deny, `a.txt` ask), both by `opencode debug agent build` |
| Subagent sessions (a `session.created`/`session.updated` with `info.parentID`) report their own `session.status` and `session.idle` | the plugin ignores `session.status` and `session.idle` for those sessions, so only the agent's own session reports busy and turn-end. **Not measured** in this spike (no subagent ran); `permission.asked` from any session still reports needs-input | none |

**Decision (controller ruling after the spike):** DuoHive makes OpenCode's `edit` and `bash` ask in every launch. Reason: with OpenCode's defaults an OpenCode agent commits, pushes and deletes without asking, so the PRD's Must and Decisions-table rule ("commit, push, merge, publish and delete wait for you, for every agent … through each CLI's own prompts") would be unmet. Mechanism (after review): not a static `permission` key, which was shown to replace a user's `deny` and patterns (S2.11), but the plugin's `config` hook, which changes only values that are `allow` or absent and keeps every `deny`, `ask` and pattern, so it never loosens one of the user's rules in the configurations tested (`out/summary.txt`). Evidence that writes prompt: a2 and a3 with the static key (`screens/approval-write.txt`, `screens/approval-write-2.txt`), and a5 with the `config` hook alone (`screens/review-approval-write-composed.txt`, `hooks/review-permission.asked-1.json`).

TD edits (`docs/design/technical-design.md`):

- **§5.2 OpenCode row:** instructions → `instructions` file list in the per-launch `OPENCODE_CONFIG` file; hooks → DuoHive's JS plugin, loaded from that file, which runs `duohive hook` with the event JSON on stdin; MCP → the same file's `mcp`; model and effort → `--model <provider>/<model>`, effort as `agent.build.variant` in the file; replies → `duohive_last_reply`, which the plugin adds to the `session.idle` payload.
- **§5.2 notes:** a "Spike S2" bullet (the event mapping, the start signal on the first `catalog.updated`, ordered delivery and the plugin's never-disturb rules, the crash gap, the default permissions and the decision); the model-and-effort bullet says where OpenCode's lists come from (`opencode models --verbose`).
- **§6.5 Replies:** OpenCode's reply comes from `duohive_last_reply` in the `session.idle` payload, added by the plugin from the event stream.

Plan edits (`docs/plans/phase-1-plan.md`, Tasks 20–21, where the measured mechanism contradicts the text): the task goes last as `--prompt=<task>` for OpenCode (no `--`; the positional is the project directory), and `launch_snapshot_with_task_model_effort_flags` and `launch_snapshot_hostile_text` check that one argument; effort for OpenCode is a config key, not a flag; `hook_config_points_at_duohive_hook` checks, for OpenCode, the config file's `plugin` entry, the plugin file in `run_dir`, and the environment that names the hook exe and agent (the plugin runs `duohive hook` as an argv, so `hook_command`'s shell string is not used for it); the OpenCode plugin delivers hooks in order and sends `busy` only on change; and OpenCode's `parse_hook` reads `duohive_last_reply` from the `session.idle` payload, so its `enrich_hook` stays the no-op. TD §4.2's waiting-exception sentence now says that only Claude Code lacks a hook for the answer. After the ruling and its review: TD §5.2's OpenCode row and "Spike S2" note, and Task 21's launch text and `launch_snapshot_no_task` / `no_auto_approve_flags` descriptions, say that the plugin's `config` hook composes `ask` for `edit` and `bash` (no static `permission` key); Task 21 gains the plugin's never-disturb rules, the `session-start` trigger, `plugin_replays_recorded_events`, and the fixture list and `NeedsInput` prompt for `parses_recorded_hooks`; plan D2 mirrors TD §4.2's wording on approval answers.

### S2.14 Addendum: OpenCode 2.0.29

OpenCode 2.0 (measured on 2.0.29, 2026-10-16, macOS, tmux 3.7c) no longer loaded DuoHive's 1.18 plugin, so OpenCode agents reported no status. The spike was re-run against real TUI sessions with a probe plugin that logs every event and hook call, then with a skeleton of the new DuoHive plugin and a fake `duohive hook` that logs each delivery. A local server answering 400 or 500 (`plugin/errserver.py`) stood in for a failing provider.

Fixtures: `crates/duohive-cli/tests/fixtures/opencode/2.0.29/` (paths below are relative to it), with the spike's temporary directory replaced by `/private/tmp/duohive-spike/oc2`. `hooks/probe-*.jsonl` are the probe's full logs, one launch each (`event.iter` lines are the events, `permission.evaluate` the evaluate calls); `hooks/<event>-<n>.json` are single events cut from them; `hooks/duohive-hooks-*.jsonl` are the skeleton's deliveries, and `replies/turn-end-<n>.<log>.duohive_last_reply.txt` each turn-end's reply (empty: none). `plugin/` holds the probe, the skeleton and the error server; `config/` the per-launch configs tried. The 1.18.34 fixtures stay as S2's evidence; no test reads them.

| Mechanism | 1.18.34 | 2.0.29 | Evidence |
|---|---|---|---|
| Launch | `opencode [--model=m] [--agent=build] --prompt=<task>` | `opencode --standalone [--prompt=<task>]`. Without `--standalone` the TUI attaches to the user's shared background service, which never reads `OPENCODE_CONFIG`, so the plugin never loads in it and every hook is lost. `--model` and `--agent` exit 1 (`Unrecognized flag`). `--prompt=` still takes the task verbatim (a newline, non-ASCII, a leading `-`, `/`) | `screens/tui-shared-*.txt`, `screens/model-flag-rejected.txt`, `hooks/probe-tui2.jsonl` |
| Config keys | `instructions`, `plugin`, `agent`, `permission` | `plugins` (each `{"package": "file://<dir>", "options": {…}}` or a string), `agents`, `permissions`, `model` (`provider/model#variant`), `default_agent`, `update`. The `instructions` key is not applied | `config/*.json`, `hooks/probe-run1.jsonl` |
| Plugin | a file exporting an async factory of hooks | a **directory** holding `index.js` (no `package.json`; a single file is refused) whose default export is `{ id, setup(ctx) }`. `setup` runs in the server child (`serve --stdio --port 0`), sees the `DUOHIVE_*` environment, and can spawn. It may return a cleanup function, which runs at shutdown, also after `kill -9` of the TUI, and where `spawnSync` works | `hooks/module.loaded-1.json`, `hooks/setup-1.json`, `hooks/cleanup*.json`, `hooks/probe-kill9.jsonl` |
| Events | `event` hook | `for await (const ev of ctx.event.subscribe())`, each `{type, data}` | `hooks/probe-*.jsonl` |
| Instructions | `instructions` file list | the plugin reads the file named in its `options` and pushes it in `ctx.session.hook("context", i => i.system.push({type: "text", text}))`, skipping child sessions | `hooks/probe-run1.jsonl` (`session.hook.context`) |
| Model and effort | `--model`; `agent.build.variant` | `"model": "provider/model#variant"` at the top level; effort exists only inside a model. An unknown model is silently replaced by the default | `screens/model-variant-from-config.txt`, `screens/unknown-model-silently-default.txt`, `hooks/probe-tui3-bad.jsonl` |
| Ready | first `catalog.updated` | no event comes after the input box draws. `plugin.updated` comes about 0.8 s after launch and the box about 1.5 s; a paste sent at `plugin.updated` was lost | `screens/early-paste-lost-1.5s.txt`, `hooks/plugin.updated-*.json` |
| Busy | `session.status` busy | `session.execution.started`, `permission.replied` (not `reject`), `form.replied`. There is no `session.status` or `session.idle` | `hooks/session.execution.started-*.json`, `hooks/form.replied-1.json` |
| Needs input | `permission.asked` | `permission.asked` `{id, sessionID, action, resources, save, metadata}`; `form.created` for the question tool | `hooks/permission.asked-*.json`, `hooks/form.created-1.json` |
| Turn end | `session.idle` | `session.execution.succeeded`, `.failed` `{error: {type, message, status}}`, `.interrupted` `{reason}` (`user` for `Escape` twice, `shutdown` at exit) | `hooks/session.execution.*.json` |
| Last reply | text parts from `message.part.updated` | `session.text.ended` `{assistantMessageID, ordinal, text}`: the last assistant message's parts in ordinal order | `hooks/session.text.ended-*.json`, `replies/` |
| Child sessions | `info.parentID` (not measured) | `session.created` with `parentID` (a subagent); its execution events are its own | `hooks/session.created.child-1.json`, `hooks/probe-tui5.jsonl` |
| Approvals | `config` hook composing `edit` and `bash` | `ctx.permission.hook("evaluate", i => …)` sees each request's final `effect`; setting it from `allow` to `ask` prompts. 2.0's actions are `edit` (write, edit, patch) and `shell`. OpenCode's own "Always allow" saves an allow the hook would raise again, so the plugin remembers the request's `save` patterns on an `always` reply | `hooks/permission.evaluate-*.json`, `screens/evaluate-hook-reprompts-after-always.txt`, `screens/approval-*.txt` |
| Quit | `/exit` `Enter` | unchanged: exits 0, the cleanup runs | `screens/after-exit.txt`, `hooks/cleanup.spawnSync-*.json` |
| Screens | border `╹▀…`, footer `esc interrupt` | the same, except: after one `Escape` while working the footer reads `esc again to interrupt`; the approval reads `△ Permission required` with `Allow once   Always allow   Reject`; the question form reads `Questions` with `enter submit  esc dismiss`, with no input box below | `screens/esc-again-to-interrupt.txt`, `screens/approval-write.txt`, `screens/question-form.txt` |
| Update dialog | opened over the session (1.18.35) | not seen. One `Escape` at rest changes nothing on screen (it acts only while working) | `screens/at-rest-*.txt` |

Failed turns: a 400 from the provider ends the turn with `session.execution.failed` (`{type: "provider.invalid-request", message, status: 400}`) and an `Error: …` line; the TUI is at rest (`screens/turn-error-400.txt`, `hooks/duohive-hooks-g2.jsonl`). A 5xx is retried without end (`session.retry.scheduled`, `⚠ Retrying in 7s · attempt 5`), so no turn end comes and the agent shows working until it goes quiet (`screens/retrying-500.txt`, `hooks/session.retry.scheduled-*.json`).

Decisions (P2-D24): DuoHive launches `opencode --standalone`; the config sets `plugins` (the plugin directory, with the instructions path in `options`), `model` (`<model>#<effort>` when both are set; an effort with no model is left out) and `default_agent: "build"` unless the user's flags pass `--agent`; the plugin maps the events above and raises `edit` and `shell` from `allow` to `ask`; a failed turn makes the agent errored with the error on its row; an interrupted one is a normal turn end. `before_paste_keys` keeps its single `Escape`: harmless at rest, and a guard should an update dialog return.

Risks, not fixed: an unknown model silently runs on the default; a 5xx retried without end leaves the agent working, then quiet, never errored.

### S2.15 Addendum: DuoHive's MCP server on OpenCode 2.0.29 (Task 3.2)

Measured 2026-10-18 on macOS with `opencode --standalone`. A throwaway tmux server and a temporary data directory; a stand-in `run.sock` server logged each request with its token; OpenCode was launched with DuoHive's per-launch config and plugin. The author's configured model ran the turns.

| Check | Result |
|---|---|
| Config shape | S2.5's `mcp` shape loads: `{"duohive": {"type": "local", "command": ["<exe>", "mcp"], "enabled": true}}`; the start-screen footer reads `1 MCP` |
| Without `--standalone` | `opencode mcp list` shows none: the shared background service never reads the per-launch config |
| `evaluate` input | `{sessionID, agent, action: "duohive_list_agents", resources: ["*"], metadata, source, effect: "allow"}` |
| Tool name | The model shows the tool as `duohive.list_agents` |
| Approvals | An `edit` request arrives with `effect: "ask"` and the TUI shows `Permission required` |
| Identity | The token reached the helper: the stand-in's log shows the launch's token |
| Global config | The files under `~/.config/opencode` are byte-equal before and after |
| Long call | OpenCode waited the full hour for a silent call. The helper's own 60 min 30 s limit ended it, and it answered `interrupted` (the message now reads "DuoHive sent no answer within 3630 s") |

## S3 Live view of one pane at 100 agents

Code: `spikes/s3/` (`run.sh`, `view.py`, `bench.sh`, `bench-isolated.sh`, `analyze.py`, `record.sh`, `export.py`, `fidelity/`, `resize.sh`, `trust.sh`, `probe-cut.py`, `probe-closed.py`, `probe-blocks.sh`). Every figure below comes from `out/summary.txt` (`analyze.py` over `out/`), which also carries the outputs of the other checks. Per-run logs are `out/<version>-<candidate>[-n1][-heavy][-r<n>]-{result.json,latency.txt,windows.txt}`.

### S3.0 Setup

- **Machine and tmux:** as S0: Apple M4 (Mac16,12, 10 cores), macOS 26.4.1 (25E253); tmux 3.2a (`~/.local/tmux-3.2a`) and 3.7c (Homebrew). Every run is a throwaway `-L duohive-s3-<pid>` server started with `-f /dev/null`. Other work ran on the machine (load average 2.3 to 3.7).
- **Windows:** S0's generator: a keeper window and 100 noisy windows (`while :; do date; sleep 0.1; done`). Two more: an echo window (`stty -icanon; exec cat >/dev/null`, so the tty's echo is the only thing on its screen) and a history window (3,000 coloured lines, then `cat`).
- **Main connection:** S0.5's, as TD §4.1 runs it: `attach-session -f no-output,ignore-size`, `refresh-client -C 160x48`, and `list-windows -F …` once a second.
- **One run** (`run.sh <tmux> <candidate>`, driven by `view.py`):
  1. a baseline phase: the main connection only (60 s);
  2. a view of the echo pane, with 200 `send-keys -t %P -l Z`, 20 to 60 ms apart. Each key is timed from writing the command to the reader seeing the `Z`;
  3. a view of a noisy pane (60 s): CPU over the baseline, and `%output` lines per pane on both connections;
  4. 50 `capture-pane -e -p` and 50 `capture-pane -e -p -S -2000` of the history pane.
- **Candidates (P2-D2):**
  - (a) a second control client with `no-output`, then `refresh-client -A '%P:on'` and `'%P:continue'`;
  - (b) a second control client: `!no-output`, every other pane `off`, the viewed pane `on`, all on one command line (see S3.3);
  - (c) `pipe-pane -O -t %P 'exec cat > <fifo>'`, read from the FIFO;
  - (d) `capture-pane -e -p -t %P` every 50 ms on a second control client, keeping changed frames only.

  Keys go over a second control client for every candidate. The first frame is always `capture-pane -e -p` plus `display -p '#{cursor_x} #{cursor_y}'`.
- **Runs:** `bench.sh`: (a) once per version; (b), (c) and (d) twice per version (`-r1`, `-r2`). `bench-isolated.sh`: `NOISY=1` keeps only the viewed noisy window, to isolate the view's own cost from the other 99 panes' noise (40 s phases); `HEAVY=1` makes that window print about 1,000 lines a second.
- **CPU:** the server, the view's `tmux -C` client and any pipe process by `ps` cumulative time (0.01 s resolution, so ±0.025 % over 40 s); the Python reader by `getrusage`. **Extra** = view phase − baseline phase of the same run: server + reader + view client + pipe process.

### S3.1 Keystroke-to-echo latency

200 keys per run (`out/*-latency.txt`), at 100 noisy windows:

| Candidate | 3.2a p50 / p95 / max (ms), r1; r2 | 3.7c p50 / p95 / max (ms), r1; r2 | Echoes |
|---|---|---|---|
| (a) `no-output` + `-A on` | none | none | 0 of 3 on each version: the keys reached the pane (3 `Z` on its screen), and nothing streamed |
| (b) second client, others `off` | 0.56 / 1.12 / 6.60; 0.55 / 1.72 / 3.37 | 0.82 / 1.92 / 33.24; 0.52 / 0.80 / 1.16 | 200 of 200 in every run |
| (c) `pipe-pane -O` to a FIFO | 0.58 / 1.92 / 5.58; 0.49 / 1.47 / 9.48 | 0.50 / 0.98 / 3.96; 0.45 / 0.70 / 0.89 | 200 of 200 |
| (d) `capture-pane` every 50 ms | 20.30 / 48.99 / 67.86; 20.63 / **52.07** / 57.41 | 18.27 / 49.03 / 54.07; 20.38 / 49.88 / 57.69 | 200 of 200 |

The isolated runs (one noisy window) agree: (b) p95 0.41 to 0.44 ms, (c) 0.48 to 0.49 ms, and (d) **50.46 to 51.08 ms** (all four over 50).
- **(a) is not honoured:** with `no-output` set, `-A '%P:on'` and `:continue` give no output on either version, as S0 found (`selected.py`).
- **(d) is bounded by its timer:** about 50 ms plus the read. Its p95 sits at the 50 ms limit, and was over it in 5 of 8 runs.

### S3.2 CPU of viewing one noisy pane

At 100 noisy windows (`bench.sh`), the server's own noise (±1.5 points between phases) is larger than a view's cost:

| Candidate | Baseline server, 3.2a / 3.7c | Extra, 3.2a r1, r2 | Extra, 3.7c r1, r2 | Reader extra, 3.2a / 3.7c |
|---|---|---|---|---|
| (b) | 11.8–12.7 % / 13.9–14.2 % | +0.60, +0.75 | +0.78, +0.60 | +0.03 / +0.03 |
| (c) | 12.3–13.6 % / 12.8–14.0 % | −1.64, −1.40 | −1.48, +0.12 | +0.02 (+0.017 `cat`) / +0.02 (+0.017) |
| (d) | 11.3–11.6 % / 13.3–14.0 % | +2.78, +2.71 | +1.74, +0.78 | +0.26 / +0.25 |

S0's baseline (100 noisy windows, no client) was 10.16 % (3.2a) and 10.64 % (3.7c). The extra is the server's run-to-run swing more than the view's cost, so the view's own cost was measured with one window (`bench-isolated.sh`, % of one core):

| Candidate | S0's noisy pane, 3.2a / 3.7c: extra (server, reader, pipe) | Heavy pane (about 1,000 lines a second), 3.2a / 3.7c |
|---|---|---|
| (b) | **+0.08** (0.025, 0.052, –) / **+0.09** (0.025, 0.062, –) | +0.22 (0.150, 0.070, –) / +0.15 (0.075, 0.075, –) |
| (c) | +0.12 (0.050, 0.046, 0.025) / +0.09 (0.025, 0.043, 0.025) | +0.10 (0.025, 0.053, 0.025) / +0.09 (0.025, 0.038, 0.025) |
| (d) | +1.20 (0.80, 0.40, –) / +1.34 (0.95, 0.39, –) | +1.15 / +1.37 |

The `tmux -C` client processes measured 0.00 % in every run.
- **(b) and (c) cost about 0.1 % of a core** for S0's noisy pane, and the difference is at `ps`'s resolution.
- **On heavy output, (c) is lower by 0.06 to 0.12 points:** with (b), tmux octal-escapes the bytes into `%output` lines, and the reader unescapes them.
- **(d) costs about 15 times (b)'s:** 20 captures a second at about 0.4 to 0.6 ms of server time each, whether the pane changed or not (1,201 captures, 330 to 372 of them changed, per 60 s).

### S3.3 The other panes stay silent

- **Main connection:** 0 `%output` lines in every run, for every candidate, on both versions (`main_output_lines` in each `result.json`). No view changes what the main connection gets.
- **(b)'s viewer:** in the echo phase it carried only the echo pane (200 lines, one per key), and in the noisy phase only the viewed pane (0 lines from the other 102 panes, every run).
  - **Order matters.** The first version sent the `off` commands while `no-output` was still set, then cleared it. Every pane then streamed: 2,833 lines from all 100 noisy panes in 3 s (3.7c smoke run). Clearing `no-output` resets every pane's on/off state.
  - **The fix:** the open sends `!no-output` first and the `off`s after it, all on one line. tmux runs a line's commands in one pass, with no pane read between them, and replies with one `%begin`/`%end` block per command (`probe-blocks.sh`).
- **A window added while viewing** (`probe-closed.py`, `out/closed.txt`, both versions):
  - `%window-add @2` arrives, and the new pane streams (8 lines in 1 s) until `refresh-client -A '%2:off'`, then 0 lines.
  - The viewer drops any other pane's lines anyway, so the gap costs only those lines.
- **(c) and (d)** use no `%output` at all; their second client stays `no-output`.

### S3.4 Fidelity in `vt100` `=0.16.2`

`record.sh` started `claude --model haiku` (2.1.294) and `opencode` (1.18.34) at 80×20 in a throwaway server, with `TERM=xterm-256color` and `COLORTERM=truecolor` in a clean environment (the pane saw `TERM=tmux-256color`). It recorded the pane's raw bytes from the first byte with `pipe-pane -O` (attached while the window slept 1 s before `exec`).
- **Claude Code:** start, a typed prompt, "Reply with the single word OK and use no tools." (working, then at rest), the `/` menu, and the quit keys.
- **OpenCode:** no prompt: start, typed text, the `/` menu, and `/exit`.

At each checkpoint it saved the stream so far, `capture-pane -e -p`, `capture-pane -e -N -p`, `capture-pane -p` and `#{pane_width} #{pane_height} #{cursor_x} #{cursor_y} #{cursor_flag} #{alternate_on}`.

`fidelity/` replays the stream into `vt100::Parser::new(20, 80, 0)` and compares the result with tmux's screen. It also feeds the capture into a second parser, which is the first-frame path, and compares the two cell by cell: text, fg and bg colour, bold, dim, italic, underline and inverse (`out/summary.txt`, `out/fidelity-fixtures-*.txt`).

| Checkpoint | Text vs `capture-pane -p` | Cells: stream vs `-e -N` frame (vs `-e` frame) | Cursor, visibility, alternate screen | Colours on screen |
|---|---|---|---|---|
| Claude `at-rest-start`, `typed` | same | 0 of 1,600 (0) | same, same, same (on) | 12 indexed (256-colour), 0 RGB |
| Claude `working`, `at-rest-after-turn`, `slash-menu` | same | 0 of 1,600 (**31**) | same | 12–13 indexed |
| OpenCode `at-rest-start`, `typed`, `slash-menu` | same | 0 of 1,600 (**814**, **814**, **430**) | same, same, same (on) | 10 RGB |
| Claude / OpenCode `after-exit` (pane dead) | tmux's `Pane is dead (status 0, …)` line, which is not in the stream; Claude's exit text one row lower in `vt100` | 165 / 39 | cursor and visibility differ (tmux's own line); alternate screen off in both | – |

- **Live screens are exact:** the text, every cell's colour and attributes, the cursor, cursor visibility and the alternate screen match tmux, for both CLIs.
  - Claude Code 2.1.294 draws on the alternate screen too (`alternate_on` 1 from the first frame), as OpenCode does.
- **The first frame needs `-N`:** `capture-pane -e -p` drops the background of trailing blank cells:
  - OpenCode paints its whole screen with an RGB background, so half the screen lost its background (814 cells);
  - Claude's highlighted prompt row lost 31 cells.

  `capture-pane -e -N -p` reproduces the stream's screen exactly. So P2-D2's first frame becomes `capture-pane -e -N -p` (S3.8).
- **Dead panes:** the stream ends with the CLI's last bytes. tmux's own `Pane is dead` line comes only from a capture, so a view re-reads the pane with a capture when it dies.
- **Sequences `vt100` does not handle** (it ignores them; none changed a live screen):
  - synchronized output (`CSI ?2026h/l`, up to 29 pairs per fixture stream). The CLIs bracket every frame with it, so a renderer can draw only at `?2026l` to avoid half frames;
  - keyboard modes: kitty keyboard (`CSI >5u`, `CSI <u`, `CSI ?u`), modifyOtherKeys (`CSI >4;Nm`), focus events (`?1004`);
  - terminal queries, which tmux answers as the pane's terminal: DA, XTVERSION, DECRQM `CSI ?$…p`, DSR `CSI 6n`, `CSI 14t`, and OSC 4/10/11/12;
  - cursor shape (`CSI 0q`/`1q`), which a view loses;
  - `CSI 0s`/`CSI 0u`, `?1016`, `?2031`, OSC 22/66/99/112/1337, `ESC ( B` and `ESC \`.
- **Fixtures for Task 2.4:** `spikes/s3/fixtures/claude-2.1.294/` and `spikes/s3/fixtures/opencode-1.18.34/`:
  - `stream.bin`: the whole session;
  - `env.txt`;
  - one directory per checkpoint: `stream.bin` up to it, `capture-e.txt`, `capture-eN.txt`, `capture.txt`, and `meta.txt` (`width height cursor_x cursor_y cursor_flag alternate_on`).

  `export.py` copied them byte for byte, except the user's OpenCode model and provider names, which became `Model 1` and `Provider (Ex.)`, each the same length as the name it replaced, so every cursor move still holds. The Claude screens show the user's own plugins' start-up text, as S1's do.

### S3.5 `resize-window`

`resize.sh`, with DuoHive's server options (`duohive-tmux` `ensure_server`: `default-size 160x48`, `window-size` left at its default, `latest`) and the main connection attached. The same results on 3.2a and 3.7c, for both CLIs (`out/resize.txt`):
- **It works:** `resize-window -t <window> -x 100 -y 30` sets the window to 100×30, and sets that window's `window-size` to `manual`.
- **The size holds:** it held through the main client's `refresh-client -C 160x48`, a new window, and a second control client (`ignore-size`, `-C 120x40`).
- **The CLIs redraw within 2 s:**

  | Size | OpenCode: widest line, last row | Claude Code: widest line, last row |
  |---|---|---|
  | 100×30 | 98, 29 | 100, 30 |
  | 80×20 | 78, 19 | 80, 20 |
  | 120×36 | 118, 35 | 120, 36 |

### S3.6 `capture-pane -e -S -2000`

On the history pane (2,001 lines with `-S -2000`), 50 calls per run (`capture_cost` in each `result.json`):

| | 3.2a, 100 noisy windows | 3.2a, 1 window | 3.7c, 100 noisy windows | 3.7c, 1 window |
|---|---|---|---|---|
| `capture-pane -e -p` (visible, 48 rows): p50 / p95 | 0.43–0.57 / 0.58–1.37 ms | 0.13–0.29 / 0.13–0.39 ms | 0.58–0.69 / 0.76–1.01 ms | 0.34–0.36 / 0.43–0.49 ms |
| `capture-pane -e -p -S -2000`: p50 / p95 | 11.5–13.0 / 12.2–17.8 ms | 3.6–3.8 / 4.0–5.9 ms | 16.4–17.5 / 17.4–23.2 ms | 5.1–5.4 / 7.1–8.8 ms |
| Size of the `-S -2000` reply | 178,001 bytes | 178,001 bytes | 158,001 bytes | 158,001 bytes |
| Server CPU per `-S -2000` call | 11.0–11.4 ms | 3.4–3.8 ms | 15.6–16.2 ms | 5.2–5.4 ms |

A full-history read costs one call of up to about 23 ms at 100 noisy windows: fine once, when a view opens or the user scrolls, but not on a timer. The first frame itself (`capture-pane` plus `display`) took 0.35 to 1.1 ms.

### S3.7 Workspace trust in a new worktree

`trust.sh` (`out/trust.txt`):
- **Setup:**
  - a detached worktree of this repository (which Claude Code already trusts) at a new path shaped like TD §5.3's, `/private/tmp/duohive-s3-trust.*/duohive/worktrees/a1/t1`;
  - a fresh non-git directory beside it;
  - `claude --model haiku` (2.1.294) started in each.
- **Neither dialog was answered.** The server was killed and the worktree removed.
- **Result:**
  - **New worktree of a trusted repo:** no dialog. The session started.
  - **Fresh directory:** the dialog (`Quick safety check: Is this a project you created or one you trust?`).
  - Neither path gained an entry in `~/.claude.json` (checked before and after).

So Claude Code trusts a worktree through the repository it belongs to: an observed behaviour, not a documented one.
- **Phase-2 risk for Task 2.19:** a worktree of a repository the user has never opened in Claude Code still shows the dialog. That agent starts waiting (`~`, S1.8's screen rule), and the user answers in the pane. DuoHive does not answer it.
- **Not tested:** a repository trusted only through a parent directory.

### S3.8 Decision

**Path: (b), a second control client that streams only the viewed pane.**
- **Echo:** (a) fails (nothing streams). (d) is at or over the 50 ms limit (p95 48.99 to 52.07 ms, and over 50 in 5 of 8 runs), and costs about 15 times (b)'s CPU. (b) and (c) both meet it with a p95 under 2 ms.
- **S3.2:** (b) and (c) tie at about 0.1 % of a core, at the 0.025 % resolution of the measurement. On S0's noisy pane, (b) measured 0.08 and 0.09 against (c)'s 0.12 and 0.09. At 1,000 lines a second (c) is cheaper, by 0.06 to 0.12 points (S3.2).
- **The tie is broken on correctness:**
  - **An exact first frame:** (b)'s capture rides the same connection as its stream. The `%output` that follows the capture's `%end` continues exactly where the capture ends (`probe-cut.py` at about 1,500 lines a second: 100 of 100 opens exact on 3.7c, 99 of 100 on 3.2a). A FIFO has no order against a command reply, so (c) would drop or repeat the bytes around the capture.
  - **One connection:** keys, `resize-window` and the capture all go over (b)'s connection.
  - **Nothing outside it:** (b) needs no FIFO or `cat` per view, and doesn't take the pane's single `pipe-pane` slot.

**Choice rule.** The brief's rule is to pick the candidate with a p95 echo under 50 ms and the lowest S3.2. Applied as written:
- **Echo:** (b) and (c) pass.
- **S3.2:** the brief defines it as the extra CPU of one noisy pane over S0's baseline, and that is what the isolated runs measure. There, (b) is ahead on 3.2a (+0.08 against +0.12) and level on 3.7c (+0.09 against +0.09).
- **The 100-window cells**, where (c) looks lower (−1.64 to +0.12 against +0.60 to +0.78), don't decide it: they sit inside the server's ±1.5-point swing between phases.
- **Ruling:** with S3.2 tied, the tie is broken by first-frame alignment and the single connection (above), so (b) stands (controller ruling).
- **Fallback:** (c). It would be contained in `duohive-tmux`, behind `PaneView`, with no change to the port.

**Commands** (the viewer connection; `%P` is the viewed pane, `@W` its window):

1. **Connect** once, beside the main connection, and keep the connection:
   ```
   tmux -L duohive -C attach-session -f no-output,ignore-size -t =duohive
   refresh-client -C 160x48
   ```
2. **Open** (P2-D4: 100 ms after the selection settles):
   - Size the window to the agent pane's inner size (P2-D5):
     ```
     resize-window -t @W -x <cols> -y <rows>
     ```
   - Then send one line. `!no-output` comes first, because clearing it resets every pane's on/off state. The `off`s cover every other pane, from `list-panes -s -t =duohive -F '#{pane_id}'`:
     ```
     refresh-client -f '!no-output' ; refresh-client -A '%<other>:off' ; … ; refresh-client -A '%P:on' ; display -p -t %P '#{cursor_x} #{cursor_y} #{cursor_flag} #{alternate_on}' ; capture-pane -e -N -p -t %P
     ```
   - **The first frame:** the last two replies (`-N` keeps the background of trailing blanks, S3.4).
   - **The stream:** every `%output %P <data>` after the capture's `%end`, with `\ooo` octal escapes decoded, fed to `vt100`.
3. **While open:**
   - **Keys:** `send-keys -t %P -l '<text>'` and `send-keys -t %P <key>`.
   - **Resize:** `resize-window -t @W -x <cols> -y <rows>`.
   - **A new window:** on `%window-add @N`, send `refresh-client -A '%<its pane>:off'`. Drop `%output` from any pane but `%P`.
   - **Scrollback**, when asked: `capture-pane -e -p -S -2000 -t %P`.
4. **Close:**
   ```
   refresh-client -f no-output
   ```
   Every pane goes quiet at once.
5. **Window gone:**
   - `%unlinked-window-close @W` (S0: never `%window-close`) arrives on the viewer. A key or resize sent after it gets `%error` with `can't find pane: %P` (`probe-closed.py`, both versions).
   - tmux never reuses a pane id within a server, so a stream bound to `%P` can never type into a newer window. Both cases are `ViewError::Closed` (P2-D1).
   - **Pane dead** (`remain-on-exit`): the stream stops. The view re-reads `capture-pane -e -N -p` to show tmux's `Pane is dead` line.
   - **Server gone:** `%exit`, then EOF.

**Main connection:** unchanged (S0.5). It stays `no-output` and never carries a pane's output (S3.3).

### S3.9 TD changes

`docs/design/technical-design.md`:
- **§3.1, Ports row:** adds `Ids` and `DirProbe` (built in phase 1) and `PaneView` (P2-D1). A note under the table describes them.
- **§3.1, Adapters row:** "tmux runtime and pane view".
- **§4.1, source 2:** the live view of the selected pane takes its own path, a second control client (§4.3, spike S3).
- **§4.3, "No pane streams in phases 0–1":** becomes "One pane stream, the viewed one", with S3.8's path and its measured cost.

## S4 OpenCode model and effort listing

Task 4.5, step 1. The plan assumed OpenCode 2.0's `opencode models --verbose` gives each model's variants (its efforts).

- **Machine:** OpenCode 2.1.1 was the only build installed; the pinned 2.0 was not available.
- **Finding:** `opencode models --verbose` is rejected (`Unrecognized flag: --verbose`). Plain `opencode models` lists 381 `provider/model` ids, one per line, with no variants.
- **Fixtures:** `crates/duohive-cli/tests/fixtures/models/opencode-models.txt` (plain list) and `claude-help.txt` (`claude --help`, from which the aliases and `--effort` choices are read).
- **Decision:** `parse_opencode_models` returns models with empty `efforts`; OpenCode's Effort field takes typed text, and an existing `model#effort` value still launches. TD §5.2 and UI §4.4.1 say so.
- **Open (P4-Q7):** re-check on a build that lists variants; until then there is no effort dropdown for OpenCode.

## R1 Claude Code `--resume`

Task R.1 of the [resume plan](resume-plan.md). Claude Code **2.1.316** (the installed build; DuoHive's adapter lists `2.1`). Run on 2026-10-31 in a throwaway tree `/tmp/duohive-r1.q12J8s/` (`proj`: a git repo on branch `feature-x` with one commit; `wt`: a `git worktree` of it on branch `wt-branch`; `we ird_é.dir`: a plain non-git directory). Hooks: a per-launch `--settings` file whose `SessionStart` and `Stop` commands append the payload to a file. `-p` calls used `--model haiku`; one interactive check used a throwaway tmux socket (`tmux -L duohive-r1-spike`). Nothing under `~/.claude` was edited by hand. The spike's sessions are in `~/.claude/projects/-private-tmp-duohive-r1-q12J8s-{proj,wt,we-ird---dir}/` (left in place). The one interactive launch had to answer Claude Code's trust dialog for the throwaway `proj` directory ("Yes, I trust this folder"), which Claude Code records in its own state; `-p` never shows that dialog.

### R1.1 `--resume` with the per-launch flags

| # | Command (in `proj`) | Result |
|---|---|---|
| 1 | `claude -p "Reply with just: ONE" --model haiku --settings $D/settings.json --append-system-prompt "You are tester." --mcp-config $D/mcp.json --output-format json </dev/null` | New session `81dd1d5a-cb77-4275-bf08-34e237ce08da`. `SessionStart` hook ran, `"source":"startup"`. |
| 2 | Same flags plus `--resume 81dd1d5a-…`, prompt "What exact text did I ask you to reply with in my first message?" | Accepted every flag. Answer: "You asked me to reply with just: ONE" (the old conversation is loaded). `init` and `result` `session_id` are `81dd1d5a-…`, the original id. The hooks file took a second `SessionStart` with `"source":"resume"` and the same `session_id`, and a `Stop`. No new `.jsonl`: the original file was appended to (623 511 to 645 065 bytes). |
| 3 | tmux, `claude --resume 81dd1d5a-… --settings … --append-system-prompt 'You are tester.' --mcp-config … --model=haiku` (DuoHive's `--model=m` form) | The pane shows the old turns ("Reply with just: ONE", "ONE", and the question and answer from run 2) above an empty prompt, and a `SessionStart` with `"source":"resume"` and the original id. |

Not run: `--effort=e` and the `mcp__duohive__*` permission entry were not combined with `--resume`; they go through the same option parser as the flags above, and an empty `mcpServers` config was used, so MCP tool loading on resume is untested here. `--resume` together with `-- <task>` was also not run; R.9 sends no task on resume anyway.

**`SessionStart` payload** (both `startup` and `resume`): `session_id`, `transcript_path` (`/Users/<user>/.claude/projects/<folder>/<session_id>.jsonl`), `cwd`, `hook_event_name`, `source` (`"startup"` or `"resume"`). `Stop` carries the same `session_id` and `transcript_path`.

**Verdict:** `session_id` is present, and after `--resume <id>` it is the original id (the same file is continued). So the in-use rule of TD §5.6 holds: the id recorded from the first hook payload of a launch is the resumed session's. `source` tells a resume from a fresh start.

### R1.2 Session files: the reader rules

- **Folder:** `~/.claude/projects/<folder>/`, with `<folder>` = the session's working directory after symlinks are resolved (`/tmp/…` became `/private/tmp/…`), then every character that is not `[A-Za-z0-9]` replaced by `-`, one `-` per character: `/private/tmp/duohive-r1.q12J8s/proj` is `-private-tmp-duohive-r1-q12J8s-proj`; `/…/we ird_é.dir` is `-private-tmp-duohive-r1-q12J8s-we-ird---dir` (space, `_`, `é` and `.` each give one `-`). The leading `/` gives the leading `-`. Not tested: directories whose encoded name is very long (Claude Code is believed to truncate such names and add a hash). Safer rule for the reader: derive the folder as above, and take a session's directory from the `cwd` field of its records rather than from the folder name.
- **Glob:** `<folder>/*.jsonl`; the file stem is the session id (a UUID). The folder also holds a `memory/` directory (skip it). A `-p` run writes its file too.
- **Format:** JSON Lines, one object per line, each with a `type`. Types seen: `user`, `assistant`, `attachment`, `system`, `queue-operation`, `last-prompt`, `mode`, `custom-title`, `agent-name`, `api-request*`, `atis-latch`, `cost-state`. Files are large (620 KB for a one-word reply, mostly `attachment` and `api-request` records), so read line by line and parse only the types needed.
- **Session id:** `sessionId` on nearly every record; equals the file stem and the hook's `session_id`.
- **Directory:** `cwd` on `user`, `assistant`, `attachment` and `system` records (not on `queue-operation`, `last-prompt`, `custom-title` or `mode`). It is the resolved path (`/private/tmp/…`); for a worktree session it is the worktree path.
- **Branch:** `gitBranch` on the same records, taken when the record was written: `feature-x` in `proj`, `wt-branch` in `wt`. In a directory that is not a git repository it is the string `HEAD`, not absent. Use the last record's value; treat `HEAD` as "no branch".
- **Last written:** the file's mtime (the resume updated it). Per-record `timestamp` (ISO 8601, UTC) also exists on `user`, `assistant`, `attachment` and `system` records.
- **Size:** the file's byte length.
- **Title:** a `custom-title` record `{"type":"custom-title","customTitle":"My Title","sessionId":…}`, written when the session is named (`-n "My Title"`, or `/rename`); an `agent-name` record `{"type":"agent-name","agentName":"My Title",…}` carries the same text. Several copies can be present (3 `custom-title` lines in a one-turn session), so take the last. No other title record appeared in these `-p` sessions; an automatic title for an interactive session was **not** observed and is unverified. The reader must accept a missing title.
- **First-prompt fallback:** the first `type:"user"` record's `message.content` (a string in these sessions; handle an array of blocks by taking the first text block). `{"type":"last-prompt","lastPrompt":"…"}` records hold the most recent prompt, not the first. The reader should skip meta prompts (starting with `<system-reminder>` or `<command-`); none occurred in these runs.
- **Worktree storage:** a session run from the worktree directory is stored under the worktree's own folder (`-private-tmp-duohive-r1-q12J8s-wt`, with `cwd` the worktree path and `gitBranch: wt-branch`), not under the main checkout's folder. The catalog must list each worktree path as its own directory, as TD §5.6 already plans (`dirs`).
- **Version:** each record carries `"version":"2.1.316"`, so the reader can check the version per file.

**Addendum (2026-11-01).** A scan of real session files found `ai-title` records (`{"type":"ai-title","aiTitle":"…","sessionId":…}`, repeated through a session) that the original spike missed. The reader now uses them: the last `custom-title` or `agent-name` record (a title the user set) wins, else the last `ai-title`, else the first prompt. Whether this matches the ordering Claude Code's own `/resume` uses exactly is to be confirmed by hand (R4).

A comparison with the author's Claude Code `/resume` list (17 sessions) on 2026-11-02 changed the fallback: titles now fall back to the last prompt (`last-prompt.lastPrompt`, else the last real user prompt) instead of the first, injected text (`isMeta` records, skill and caveat text, command wrappers, system reminders) is skipped, and a session of slash commands only shows the command name (`/clear`, `/effort`, `/doctor`). Also found: Claude Code hides sessions with `entrypoint: sdk-cli` (48 of the 66 files in this project); DuoHive does not yet filter them (open item for the author, see the [resume plan](resume-plan.md#open-items)).

### R1.3 Decision

- **Fallback applied:** none for the flags (`--settings`, `--append-system-prompt`, `--mcp-config` and `--model` are all accepted with `--resume`) and none for the hook id (present, and stable across a resume). The third fallback applies in part: a title exists only for a named session, so most lines show the last prompt (`last-prompt.lastPrompt`) when there is no `ai-title` (see the R1 addendum and TD §5.6); branch, size and last-written are always available.
- **Contradicts spec:** nothing outright. Corrections for R.9 and the reader: (1) the folder name is made from the *resolved* directory (`/tmp` is `/private/tmp` on macOS), so canonicalise the directory first; (2) outside a git repository `gitBranch` is `HEAD`, not missing; (3) there are two title records (`custom-title`, `agent-name`) and the title is often absent.
- **For R.6:** the first `SessionStart` of a launch carries the id to record; on a resume it has `source:"resume"` and the id equals the one launched with, so the V11-D4 fallback (newest file in the directory) is needed only for a fresh launch, if at all.
- **For R.9:** the launch is the §5.1 command with `--resume <id>` added and no `-- <task>`.

## R2 OpenCode session list and `--session`

Task R.2 of the [resume plan](resume-plan.md). OpenCode **v2.2.5** (the installed build; TD §5.2 was written against 2.0.29). Run on 2026-10-31 in a throwaway tree `/tmp/duohive-r2.bun7VK/`: `a` (git repo, branch `feat-a`), `wt` (a `git worktree` of `a`, branch `wt-branch`), `b` (a separate git repo, branch `feat-b`), `c` (a separate git repo with a different root commit, branch `feat-c`), `ng` (not a git repository). One session each was made with `opencode run -m opencode/big-pickle "Reply with just: ONE-<dir>"` (a free model), run in that directory. The resume check used a throwaway tmux socket (`tmux -L duohive-r2-spike`), a per-launch `OPENCODE_CONFIG` file in `/tmp/duohive-r2.bun7VK/run/` naming DuoHive's real plugin (`crates/duohive-cli/src/assets/opencode-plugin/index.js`, copied as `opencode-plugin/index.js`, loaded by `plugins: [{"package": "file://…/opencode-plugin"}]`), and a stub hook executable (`DUOHIVE_HOOK_EXE`) that appends its arguments and stdin to a log. The global OpenCode configuration was not touched. Sessions live in OpenCode's SQLite store `~/.local/share/opencode/opencode.db` (table `session_v2`); the spike's sessions were left there.

### R2.1 `opencode session list`

`opencode session list --help`: "List top-level sessions in the current project, newest first"; flags `--max-count, -n <integer>` (**default 100**) and `--format table|json`.

| # | Command | Result |
|---|---|---|
| 1 | `opencode session list --format json` in `a`, `wt` and `b` | The same three sessions each time. All three throwaway directories share one `projectId` by accident (a shared root commit, see below), so they list the same sessions; this accident is exactly why filtering by `directory` is needed. |
| 2 | same, in `c` | Only `c`'s session. |
| 3 | same, in `ng` | Only `ng`'s session. |
| 4 | same, in `/tmp` (not a project) | Empty output. |
| 5 | `opencode session list` (table) | Lines `<id>\t<title>\t<local time>`: no directory, no branch. |

**Scope: a whole project, not the current directory.** The project is identified by `projectId`, which is a hash of the repository's root commit. A worktree shares it with its main checkout, so running the command in `wt` lists the sessions made in `a` and the other way round (this is the wanted behaviour for DuoHive's worktrees). `b` was listed too only because my `git commit --allow-empty -m init` in `a` and `b` produced the same root commit hash (`877150…`), so both repos had one `projectId`; `c`, with a different root commit, was not listed under `a`. A real repository with its own history has its own project, but two clones of one repository (same root commit) would share one. A non-git directory is its own project (`ng` had a `projectId` of its own).

**Fields** (JSON array, newest `updated` first; every object had exactly these):

| Field | Type | Meaning |
|---|---|---|
| `id` | string | `ses_…`, 30 characters |
| `title` | string | Automatic: the model names the session after the first prompt ("ONE-b reply instruction"; "Reply with ONE-a"). Never absent in these runs; `opencode run --title` sets it. |
| `updated` | integer | Last-written time, **Unix epoch milliseconds** (`1793459244608`) |
| `created` | integer | Creation time, epoch milliseconds |
| `projectId` | string | 40-hex project id (root commit hash) |
| `directory` | string | The directory the session was created in, as a **resolved** path (`/private/tmp/…`, not `/tmp/…`); for a worktree session it is the worktree path |

Example (trimmed to one object):

```json
[
  {
    "id": "ses_e6d7fcb84ffeC5ncg10QkyYZTv",
    "title": "ONE-wt reply test",
    "updated": 1793459239991,
    "created": 1793459238035,
    "projectId": "877150657193f2f270f489ad12cd588db7e13fba",
    "directory": "/private/tmp/duohive-r2.bun7VK/wt"
  }
]
```

**Not present:** `branch` (nor anything git-related), and `size`. The store's `session_v2` table has token counts, `cost`, `summary_*` and `model`, but no branch column either, so there is nothing to read behind the command. Sessions with a `parent_id` (subagents) are not listed ("top-level"). Not tested: more than 100 sessions (the default cap applies, so R.10 must pass a large `--max-count`), sessions deleted or archived, and a session whose directory has since been removed.

### R2.2 `--session <id>` under `--standalone`

Command (in tmux, started from `ng`, a directory other than the session's):
`OPENCODE_CONFIG=$R/opencode.json DUOHIVE_HOOK_EXE=$R/hook.sh DUOHIVE_HOOK_AGENT=spike opencode --standalone --session ses_e6d7fea6effeljr0xQqmnat8Sf`
with `opencode.json` = `{"plugins":[{"package":"file://$R/opencode-plugin","options":{}}],"model":"opencode/big-pickle","default_agent":"build"}`. The DuoHive `mcp` entry and the `instructions` file were left out (not what is under test).

- **Resumes:** the pane shows the old conversation ("Reply with just: ONE-a" and the answer `ONE-a`) above an empty prompt, with the title in the header.
- **From the session's own directory:** although the process started in `ng`, the status line reads `/private/tmp/duohive-r2.bun7VK/a:feat-a`: OpenCode switched to the session's directory and branch. So DuoHive need not `cd` first, though R.10 may still launch in the session's directory.
- **Continues the same session:** asking "What did I ask you to reply with?" got `ONE-a` (history loaded); the hook payloads carry `sessionID` `ses_e6d7fea6effeljr0xQqmnat8Sf`, the original id, and `opencode session list` still shows three entries for the project, not four.
- **Hooks fire under `--standalone` with the plugin:** `session-start` (payload `{}`), `busy` (`session.execution.started`) and `turn-end` (`session.execution.succeeded`, with `duohive_last_reply: "ONE-a"`). Every line appeared twice in the log; I did not find out why (the stub, or the plugin loaded twice). The id on `busy` and `turn-end` is useful to R.11/R3: `sessionID` is in those payloads, but `session-start`'s is empty, so the id comes from the first `busy`.
- **Not verified:** the `--prompt=<task>` flag together with `--session` (R.9/R.10 send no task on resume anyway), `--session` with a model and effort set in the config (the config named a model; it was applied), the `mcp` and `instructions` entries on resume, and a `--session` id that no longer exists (the help says it is then *created*, so an unknown id starts a new empty session instead of failing; R.10 must only pass ids it has just listed).

### R2.3 Decision

- **Fields available:** `id`, `title`, `updated` (epoch ms), `created`, `directory`, `projectId`.
- **Filtering rule:** by directory **in the JSON**. One call lists the whole project, so run it once from any directory in the project, then keep sessions whose `directory` equals one of the agent's `dirs` (compare canonicalised paths; the JSON path is resolved). Running it once per directory would return the same list each time. A directory outside any git repository is its own project, so it needs a call run in that directory. Pass `--max-count` large (default 100).
- **Fallbacks applied:** *No branch:* not one of the brief's fallbacks. *No size:* the brief's fallback (the line omits size). Both are **proposed, pending the author's decision (V11-D2)**: R.10 will omit branch (`SessionInfo.branch` is `None`) and size for OpenCode, but the PRD, UI and TD wording is not changed here, and the author decides it before R.14. *Last-written time:* present (`updated`, epoch ms), so no forced 5-minute confirmation, provided `updated` moves when the session is used. Observed: session `a` was created at `…30112` and, after its `opencode run`, had `updated` `1793459237925`; after the `--session` resume and one new message in the TUI it read `1793459290663` (checked in both `session list` and the `session_v2.time_updated` column). So a new message bumps `updated`. Whether a bare resume (opening the session, sending nothing) bumps it was **not** verified, since the two actions were not separated; a message sent in the TUI is what the check covers, and the 5-minute confirmation should be treated as correct for sessions written to, unverified for ones merely opened. *No directory field:* does not apply. *`--session` not resuming under `--standalone`:* does not apply (it resumes), so no stop.
- **Contradicts spec:** (1) PRD/TD §5.6 expect the branch and size per OpenCode session; neither exists, so the OpenCode picker shows title, time and directory only. (2) `opencode session list` is project-wide, not per directory, and a worktree shares its main checkout's project (matches TD §5.6's `dirs` filter, but the filter must be applied to the JSON). (3) The default cap of 100 sessions needs `--max-count`. (4) Unknown ids create a session instead of failing.
- **Version difference:** this is 2.2.5; the TD was written against 2.0.29. The `--standalone` and `OPENCODE_CONFIG` plugin path still works as in S2.14 on 2.2.5; the list command was not run on 2.0.29.

## R3 OpenCode plugin session id

Task R.3 of the [resume plan](resume-plan.md). OpenCode **v2.2.5**. Run on 2026-10-31 in a throwaway tree `/tmp/duohive-r3.YtZrdE/` (`proj`, a git repo; a scratch copy of DuoHive's real plugin `crates/duohive-cli/src/assets/opencode-plugin/index.js` that additionally appends to a log file the keys of `ctx` in `setup(ctx)`, every bus event `{type, data}` and every hook delivery; a stub `DUOHIVE_HOOK_EXE`; a per-launch `OPENCODE_CONFIG` naming the plugin and the free model `opencode/big-pickle`). Three runs: `opencode run --standalone -m opencode/big-pickle "Reply with just: R3A"` (fresh), the same with `--session <that id> "…R3B"` (resume), and the interactive TUI on a throwaway tmux socket (`tmux -L duohive-r3-spike`), fresh and with `--standalone --session <id>`, each idle and then after one prompt. The global configuration was not touched; the 2 sessions made are in OpenCode's own store (`~/.local/share/opencode/opencode.db`) and were left there.

### R3.1 What carries the session id

- **`setup(ctx)` has no session id.** `ctx` has `app`, `location` (`directory`, and `project` with `id`/`directory`/`canonical`), `options`, `event`, `permission`, `session` (only `hook(…)`), `storage`, and others; none holds a session. The plugin is loaded per server, before any session exists.
- **Bus events carry it as `data.sessionID`** (a string, `ses_…`, the same name the plugin already reads): `session.created`, `session.inbox.enqueued`/`.delivered`, `session.execution.started`/`.succeeded`/`.failed`/`.interrupted`, `session.step.*`, `session.text.*`, `session.usage.updated`, `session.instructions.updated`. Before the first prompt no event has a `sessionID`: the events seen there are only `integration.updated`, `provider.updated`, `model.updated`, `vcs.branch.updated`, `agent.updated`, `command.updated`, `skill.updated`, `websearch.updated`, `reference.updated`, `plugin.updated`. Child (subagent) sessions are told apart by `parentID` in `session.created`; none were made here.
- **Hook payloads:** `busy` (from `session.execution.started`) and `turn-end` carry `sessionID`; `session-start` is always `{}` (the plugin sends it with `{}` and, on a timer, before any session exists).
- **`session.created`** is the earliest event with the id; in the TUI it fires at the first prompt, not at startup. The plugin does not map it to a hook today. Its data: `{sessionID, projectID, location:{directory}, subpath, slug, agent, model:{id, providerID}, version}`.

### R3.2 Ordering

| Launch | Events in order (hooks marked) |
|---|---|
| TUI, fresh, idle | `session-start` (`{}`) only, sent by the plugin's `START_DELAY_MS = 1500` timer (a source constant, not a measured delay); no session exists, no id anywhere |
| TUI, fresh, after the first prompt | `session.created` (id) -> `session.inbox.enqueued` -> `session.execution.started` (**`busy`**, has id) -> ... -> `session.execution.succeeded` (**`turn-end`**, has id) |
| TUI, `--session <id>`, idle | `session-start` (`{}`) only; **no event carries the resumed id until the first prompt** |
| `opencode run`, fresh or `--session` | `opencode run` emits **no `session.created` at all** (neither fresh nor with `--session`); `session-start` `{}` is sent when `session.execution.started` arrives, immediately before `busy` |

So the first hook that carries the id is the first `busy` (or `needs-input`, whichever comes first), which is after the first prompt; nothing before it could be mistaken for a session id (`session-start` is empty, and `ctx.location.project.id`/`projectId` is a 40-hex project id, not a `ses_…`; the plugin must not use it).

### R3.3 Does it equal the `list` / `--session` id?

Yes. The `sessionID` in `busy` and `turn-end` was byte-identical to the `id` that `opencode session list --format json` printed (`ses_e6d7a1bcdffekOFbucaSFUMjGm` for the `run` session, verified through `busy` and `turn-end` only since `opencode run` emits no `session.created`; `ses_e6d77e474ffe25V0Ho0JFad71a` for the TUI one), and `--session` accepted it.

On `--session <id>` (the `run` form, 3 hooks): `busy` and `turn-end` carry the **same original id** (`ses_e6d7a1bcdffekOFbucaSFUMjGm`), and `opencode session list` still showed one session for the project, not two: the id does not change on resume. (R2 saw the same in the TUI form.)

Trimmed hook payloads:

```json
{"type":"session.execution.started","sessionID":"ses_e6d77e474ffe25V0Ho0JFad71a"}
{"type":"session.execution.succeeded","sessionID":"ses_e6d77e474ffe25V0Ho0JFad71a","duohive_last_reply":"R3C"}
```

### R3.4 Decision

- **Field and event:** `sessionID` in the `busy`/`turn-end` payloads (and `needs-input`, under `properties.sessionID`: **from the plugin source, `d.sessionID ?? form.sessionID`, not observed**); originally `data.sessionID` of the `session.*` bus events. R.6's `cli_session_id` for OpenCode reads `sessionID` from the first hook that has it (V11-D4), never from `session-start`.
- **Recommended plugin change (for R.6/R.11, not done here):** nothing is needed for correctness, because `busy` already carries the id; to learn the id earlier (when the session is created, before the model answers) the plugin could add `sessionID` to a hook on `session.created`, but that still happens only at the first prompt.
- **Fallback applied:** the brief's *no id reaches the plugin* applies **partly**: the id does reach the plugin, but only after the first prompt. A fresh idle OpenCode session (no prompt yet, or a freshly launched agent with no task) has no session and thus no id; a resumed idle one has its id known from launch only because DuoHive passed it (`--session`).
- **Contradicts spec:** PRD/TD §5.6 (and V11-D4's wording "recorded from the first hook") assume the id is known from session-start. For OpenCode it is not: `session-start` is empty, a fresh session does not exist until the first prompt, so a session another DuoHive agent has started fresh but not yet prompted cannot be marked "in use" (it does not even exist in `session list` yet, so nothing is hidden by the refusal either). After the first prompt the id is recorded on `busy` and the "in use" refusal can hold. A session a user resumed with `--session` is known from launch.
- **Not verified:** (1) the `needs-input` hook (`permission.asked`, `form.created`): no such event appeared in any log, so its `properties.sessionID` rests on reading the plugin source. (2) A subagent (child) session's `parentID` in `session.created`: none was made. (3) A resumed TUI session after its first prompt: the idle log (resumed, `--session`) shows no id event, and the post-prompt id being the original rests on R2 (TUI) and on the `opencode run --session` check here. (4) `session.created` was seen only in the TUI fresh run, not in `opencode run`. (5) `session.execution.failed` and `.interrupted` payloads were not triggered. (6) Not tried: a `--session` id that no longer exists, and more than one project or worktree.

## R4 Hand check (author)

Task R.14 of the [resume plan](resume-plan.md), step 1. **This section is for the author.** An agent cannot do it: it needs iTerm2 and the real CLIs. Nothing below is checked yet. Run it once for Claude Code (2.1.316 was used for the readers) and once for OpenCode (2.2.5), on the branch `feat/resume-session`, at 80x24 and again at 160x48, and tick each box (or note what failed).

For each of Claude Code and OpenCode:

- [ ] Start a session outside DuoHive (the CLI in a plain terminal, in the agent's directory), send one prompt, then quit it.
- [ ] In DuoHive, `r` on the stopped agent opens the picker, and the session appears in it (newest first, with its title or first prompt).
- [ ] Resume it: the agent pane shows the old conversation, and DuoHive types no task.
- [ ] The 5-minute confirmation: a session written in the last 5 minutes shows `may be open elsewhere`, and `enter` asks first with Cancel focused.
- [ ] A session held by another agent is refused: it shows `in use by <agent>`, and `enter` says `<agent> is using this session`. (For OpenCode, the other agent must have had a first prompt.)
- [ ] An errored agent resumes after its session is closed (its old window is closed first, then the chosen session starts).
- [ ] A kept worktree's session resumes, and the worktree shows as in use again.
- [ ] The empty state (`No <CLI> sessions for <dir>`) and the unreadable state (`Couldn't read <CLI>'s sessions: <reason>` as a footer note) both look right.
- [ ] `r` on a running agent says `<agent> is running · stop it first (s)`; `s` still starts fresh.
- [ ] 80x24: the picker, the confirmation and the footer fit and read well.
- [ ] 160x48: the same.
- [ ] Claude Code only: compare the picker's titles for one directory against Claude Code's own `/resume` list for the same directory (5 to 10 sessions) and report any title that differs.

## G1 Session goals

Run on 2026-12-26 with Claude Code **2.1.355** (Haiku 5.5, `--setting-sources project`, manual permission mode, a hook recorder in `--settings`) and OpenCode **2.2.5** (`--standalone`, `OPENCODE_CONFIG`), each in a new folder under `/tmp`, in tmux 3.8 on a throwaway socket.
Text was pasted as DuoHive does (`load-buffer`, `paste-buffer -d -p`, then `Enter`). Each check ran once.

| Check | Claude Code | OpenCode |
|---|---|---|
| Multi-line `/goal` as the first prompt | Works (`-- "/goal …"`); starts a turn at once | Works (`--prompt=/goal …`); starts a turn at once |
| Goes on by itself when not met | Yes; `Stop` fired after each turn, the next `PreToolUse` 3 s later, no `UserPromptSubmit` | Yes; the turns are one execution, with one `session.execution.succeeded` at the end |
| Interrupt a turn | One `Escape`; the input box is empty after it and the goal still active | Two `Escape`s, 300 ms apart (`esc again to interrupt` after the first); the goal shows `goal paused` |
| New `/goal` after the interrupt | Replaces the old one | Replaces the old one |
| New `/goal` typed while working, no interrupt | The goal changes at once, but the running command finishes first | Not tried |
| `/goal clear` | Works at rest and while working; the turn itself goes on | Works at rest |
| Sign that it is met | Screen line `✔ Goal achieved (…)`, and no `/goal active` in the footer; transcript record `goal_status` with `met: true` and a `reason`. Both come about 1.5 s after the `Stop` hook (the check ran 1.3 to 1.5 s), and no hook follows | Event `rpc.opencode.goal.changed` with `status: "complete"` and `reason`; `active`, `rounds` and `maxRounds: 50` before that |

[Claude Code's documentation](https://code.claude.com/docs/en/goal) adds: at most 4,000 characters, unavailable with `disableAllHooks`, and an active goal comes back on `--resume`.

Goals after a resume, goals given up on and vim mode are in [G2](#g2-session-goal-edge-cases).

## G2 Session goal edge cases

Run on 2026-12-26 with the versions and setup of G1. Each check ran once; the screens and events are fixtures in `crates/duohive-cli/tests/fixtures/{claude,opencode}/goal/`.

| Check | Claude Code | OpenCode |
|---|---|---|
| Window killed mid-goal, then resumed | The goal is active (`◎ /goal active` in the footer), at rest; no turn starts by itself. The next message goes on with it | `◎ goal paused`, at rest; no turn starts by itself |
| A goal given up on | After one turn: `✘ Goal couldn't be achieved (…)`, the reason indented below it, and no goal in the footer | Event with `status: "paused"` and the check's `reason`. A pause by `Escape` has the reason `Stopped by the user` |
| `/goal clear` while working | Works (G1) | Works: event with `goal: null` at once; the turn goes on |
| `"editorMode": "vim"` | One `Escape` only leaves insert mode. The new goal still replaces the old one, but its message is queued until the running command ends | Not applicable |
| Goal in the footer | At 80 and 160 columns; at 80 on the line below the mode line. Also while `running Stop hooks…` | Not needed: the event says it |

A second `Escape` for vim mode is not worth it: on an agent that has just come to rest, two open Claude Code's rewind menu.

## G3 Early interrupts and long goals

Run on 2026-12-27 with the versions of G1, asking whether a goal interrupted before any output returns to the input box as an ordinary prompt does (S1.9).

| Check | Claude Code | OpenCode |
|---|---|---|
| Interrupt soon after `/goal` | 0.1, 0.4 and 0.8 s after `Enter`: the box is empty each time, and the goal stays | 0.1 and 0.8 s after: the box is empty, `goal paused` |
| New `/goal` 0.5 s after an interrupt at 0.3 s | Replaces the old one; the box needs no clearing | Not tried |
| `/goal …` pasted whole | Set up to 3 lines; from 6 lines, or 1,456 characters on one line, the box shows `[Pasted text #1 …]` and it runs as an ordinary prompt: no goal, though the hook's `prompt` starts with `/goal ` | Set, also at 3,900 characters |
| `/goal ` as keys, then only the text pasted | Set and met, up to 3,774 characters and 59 lines; the hook's `prompt` holds the whole text | Set and met, same sizes |
| `/goal` of 41 lines as the launch prompt | Set and met | Not tried |
| `/goal clear` typed the same way | Clears it; no `UserPromptSubmit` | Clears it |
| One `C-c` on the empty box | `ctrl+c again to exit` | Quits OpenCode |

So the box is not cleared before the new goal: a blind `C-c` could quit the CLI.
