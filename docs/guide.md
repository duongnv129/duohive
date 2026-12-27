# DuoHive user guide

Get from install to a working team in five minutes, then pick the use case that fits you. Press `?` in DuoHive at any time for the full key map.

## 1. Start

```sh
duohive          # or: dh
```

First run checks for tmux and for Claude Code or OpenCode, asks your name, then offers a template:

| Template | Pick it when |
|---|---|
| **Agent Squad** | You want several tasks running in parallel and don't care which agent does which |
| **Product Team** | You ship stories with a backend, a frontend and a QA agent |
| **Engineering Org** | You run several projects, each team with its own repo |
| **Blank** | You want to build the org yourself |

Choose the CLI and the directories, then select *Create org*. Everything can be edited later (`e`).

## 2. The screen

- **Org** (top left): your teams, roles and agents, each with a status (a tree you fold, one line per agent, with a colour per team): `●` working, `◆` waiting on you, `✓` finished, `◦` idle, `○` stopped, `✕` errored.
- **Needs you** (below it): everything blocked on you, oldest first. Start here.
- **Agent pane** (right): the live terminal of the selected agent.
- **Duo pane** (bottom): chat with Duo, your manager agent. It starts hidden; `c` shows it and hides it again, and the agent pane takes its rows while it is hidden. Select Duo's row and press `enter` to type to Duo without it.

`tab` moves between panes, `↑` `↓` move in the tree.

## 3. The daily loop

1. Select an agent and press **`space`**. Type the task. For a stopped agent, choose where it runs: its own directory or a fresh git worktree. A finished or idle agent takes the task as the next turn of its current session, where it already runs; to start in a fresh worktree, stop it first.
2. Watch the status. A click on a row selects it, so the arrows keep working; a click on its `▾` or `▸` folds or unfolds it. Press **`enter`** to type into the agent, `ctrl+q` to stop typing, `z` to zoom.
3. When something is waiting, it appears in **Needs you** and you get a desktop alert. Select it, answer, move on.
4. Quit with `q`. Agents keep running in tmux; the next start reconnects.

## 4. Use cases

### Run many tasks in parallel (Agent Squad)

Give each task to the **Generalist** role, not to a named agent. A free agent takes it. Worktrees are on by default, so agents never collide in the same directory.

### Ship a story with a team (Product Team)

Paste the story into the Duo pane: *"Story: let users retry a failed payment. AC: …"*. Ask Duo to split it by role. Review the breakdown, then let Duo hand each subtask to the right agent. Each action shows as a `→` line. DuoHive never approves anything for you: commits, pushes and merges follow each CLI's own permission prompts, so an approval you saved ("always allow") can let a matching command run without asking again.

### Find out who is stuck

Ask Duo: *"What's blocking the Payments team?"* or open **Needs you**. A working agent that goes silent shows `◷ quiet` there too.

### Talk to one agent without leaving the screen

In the Duo pane (`c` shows it), `@auth-service run the tests again` goes straight to that agent. It waits if the agent is busy and starts it if it is stopped.

### Continue an old session

Started work in Claude Code or OpenCode outside DuoHive? Select the stopped agent and press **`enter`**. If the agent has no sessions to continue, it starts a new one at once and no picker appears. Otherwise pick the session and the agent continues it with its full context. The picker lists only sessions of that agent's CLI and directory (and its kept worktrees), so use an agent set to the same CLI and directory as the original work.

### Give an agent a goal (v1.1)

A task is one turn; a goal keeps an agent working, turn after turn, until it is met. Set the org up like this:

| Level | Write | Example |
|---|---|---|
| **Team** | one project: its repo and rules | One repo; `make test` must pass before every commit. |
| **Role** | a position: the full prompt for how it works | You are the backend engineer. Write the test first. |
| **Agent** | what this one should achieve | Failed payments retry up to 3 times. Done when the retry tests and `make test` pass, or stop after 20 turns. |

1. Select the agent, press `e`, and write the goal in its prompt.
2. Above its prompt, set **Use as** to `session goal` (`→`, or `enter` for the list) and save. The org, team and role prompts stay its instructions; only its own prompt is the goal.
3. A stopped agent starts on the goal when you press `enter`. An idle one starts at once.

To change the goal, edit it and save: a working agent stops its current turn and takes the new goal. Set **Use as** back to `prompt` to clear it.

- **Give it an end and a limit.** "You are a backend engineer" is never finished, so the agent would keep going and spend tokens. Say how it proves it is done, and add "or stop after 20 turns".
- **It still asks you** for whatever its CLI needs approval for, in **Needs you**.
- **More work at once:** a role does as many tasks as it has agents, so add an agent to the role and give it its own goal.

### Learn from your own use

DuoHive records, on this machine only, how each agent's tasks end (finished, stopped by you, errored) and which features you use. Raw rows are kept 14 days and daily summaries about six months. Nothing is sent anywhere.

After 20 finished tasks a **review** card arrives in **Needs you**. Approve it and Duo reads the figures and proposes at most three changes, each an ordinary card with a `Why` row. Reject it and it asks again after 20 more tasks. Duo can read the figures only while a review you approved is open, and they go to its model provider, as anything Duo reads does.

`duohive stats` prints the same figures in the terminal (`--json` for a script). `duohive stats --erase` deletes everything recorded after asking. In Settings, *Learn* turns recording and the offers off, raises a review now and erases the data.

### Change the org

Ask Duo ("add a frontend agent to Payments") or use `n` new, `e` edit, `m` move. Duo's changes arrive as a card in **Needs you**: `enter` opens it, `y` approves, `n` rejects, `e` edits.

## 5. Keys

| Key | Does |
|---|---|
| `↑` `↓` · `tab` | move in the tree · change pane |
| `←` `→` | fold / unfold a team or role, or move to its parent / first child |
| `ctrl+q` | stop typing and go back to the tree with the agent selected; when zoomed, focus stays on the agent pane because the tree is hidden |
| `space` | give work to the selected agent: write the task, then `ctrl+s` |
| `enter` | type into the selected agent; start or resume it when it is stopped |
| `s` · `z` | stop · zoom |
| `n` · `e` · `m` | new · edit · move |
| `shift+enter` | add a line in a prompt, a task, the chat or an agent's input; this is the default key, changeable in Settings. `alt+enter` always works, also in a terminal that can't tell `shift+enter` from `enter` |
| `c` | show or hide the Duo chat |
| `w` · `,` · `o` | worktrees · settings · open `org.toml` |
| `?` · `q` | all keys · quit (agents keep running) |

## 6. When something looks wrong

- **`tmux` not found:** install tmux 3.2 or later and start again.
- **An agent shows `~`:** its state was read from the screen because the CLI reported nothing. Treat it as a good guess.
- **`ctrl+s` or another `ctrl` key does nothing on a non-Latin keyboard layout:** some terminals send the layout's own letter. Switch to a Latin layout, or use the button (`tab` to it, or click).
- **`org.toml` banner:** you hand-edited it and it doesn't parse. DuoHive keeps running and never overwrites it. Fix the file (`o` opens it).
- **See the raw sessions:** `tmux -L duohive ls`.

More: [README](../README.md) · [requirements](product/prd.md) · [UI/UX spec](ux/ui-spec.md)
