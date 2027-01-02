# DuoHive user guide

Get from install to a working team in five minutes, then pick the use case that fits you.
Press `?` in DuoHive at any time for the key map.

[Start](#1-start) · [The screen](#2-the-screen) · [The daily loop](#3-the-daily-loop) · [Use cases](#4-use-cases) · [Keys](#5-keys) · [When something looks wrong](#6-when-something-looks-wrong)

## 1. Start

```sh
duohive          # or: dh, when installed from source
```

First run checks for tmux and for Claude Code or OpenCode, asks your name, then offers a template:

| Template | Pick it when |
|---|---|
| **Agent Squad** | You want several tasks running in parallel and don't care which agent does which |
| **Product Team** | You ship stories with a backend, a frontend and a QA agent |
| **Engineering Org** | You run several projects, each team with its own repo |
| **Blank** | You want to build the org yourself |

Choose the CLI and the directories, then select *Create org*.
Everything can be edited later (`e`).

## 2. The screen

- **Org** (left): your teams, roles and agents as a tree you fold, with a colour per team and one line per agent.
- **Needs you** (below it): everything blocked on you, oldest first. Start here.
- **Agent pane** (right): the live terminal of the selected agent.
- **Duo chat** (bottom): hidden until you press `c`, which shows and hides it. You can also select Duo's row and press `enter` to type to Duo in the agent pane.

Each agent's row starts with its state:

| Sign | State |
|---|---|
| `●` | working |
| `◆` | waiting on you |
| `◷` | quiet: it should be working, but has shown nothing for a while (5 minutes, changeable in Settings) |
| `✓` | finished, and you haven't looked yet |
| `◦` | idle |
| `○` | stopped |
| `✕` | errored |

A `~` before a state means it was read from the screen because the CLI reported nothing. Treat it as a good guess.

## 3. The daily loop

1. **Give work.** Select an agent or a role, press `space`, write the task and press `ctrl+s`.
   - A stopped agent starts a new session with it, in its own directory or a fresh git worktree.
   - A finished or idle agent takes it as the next turn of its session, where it already runs. To use a fresh worktree, stop it first.
   - A working agent can't take a task; you can send it as a message, which waits until the agent is at rest.
2. **Watch.** A click on a row, or `↑` `↓`, selects an agent and shows its terminal. Press `enter` to type into it, `ctrl+q` to stop typing and `z` to zoom.
3. **Answer.** When an agent waits for you, it appears in **Needs you** and you get a desktop alert. Select it, press `enter`, answer and move on.
4. **Quit** with `q`. Agents keep running in tmux, and the next start reconnects.

## 4. Use cases

### Run many tasks in parallel (Agent Squad)

Give each task to the **Generalist** role, not to a named agent, and a free agent takes it.
Worktrees are on by default, so agents never collide in the same directory.
A worktree is removed once its branch is merged and it has no uncommitted changes; `w` lists them.

### Ship a story with a team (Product Team)

Show the Duo chat (`c`) and paste the story: *"Story: let users retry a failed payment. AC: …"*.
Ask Duo to split it by role, review the breakdown, then let Duo hand each subtask to the right agent.
Each action shows as a `→` line.

DuoHive never approves anything for you.
Commits, pushes and merges follow each CLI's own permission prompts, so an approval you saved there ("always allow") can let a matching command run without asking again.

### Find out who is stuck

Open **Needs you**, or ask Duo: *"What's blocking the Payments team?"*

### Talk to one agent without leaving the chat

In the Duo chat, `@auth-service run the tests again` goes straight to that agent.
It waits if the agent is busy, and starts the agent if it is stopped.

### Give an agent a goal

A task is one turn; a goal keeps an agent working, turn after turn, until it is met.
Set the org up like this:

| Level | Write | Example |
|---|---|---|
| **Team** | one project: its repo and rules | One repo; `make test` must pass before every commit. |
| **Role** | a position: the full prompt for how it works | You are the backend engineer. Write the test first. |
| **Agent** | what this one should achieve | Failed payments retry up to 3 times. Done when the retry tests and `make test` pass, or stop after 20 turns. |

1. Select the agent, press `e`, and write the goal in its prompt.
2. Above the prompt, set **Use as** to `session goal` and save. The org, team and role prompts stay its instructions; only its own prompt is the goal.
3. An idle agent starts on the goal at once. A stopped one starts on it when you press `enter`.

To change the goal, edit it and save: a working agent stops its current turn and takes the new goal, and one waiting on you takes it after you answer.
To clear it, set **Use as** back to `prompt`.

- **Give it an end and a limit.** "You are a backend engineer" is never finished, so the agent would keep going and spend tokens. Say how it proves it is done, and add "or stop after 20 turns".
- **It still asks you** for whatever its CLI needs approval for, in **Needs you**.
- **More work at once:** a role does as many tasks as it has agents, so add an agent to the role and give it its own goal.

### Continue an old session

Select a stopped agent and press `enter`.
A picker shows `＋ New session` first, then the agent's old sessions, newest first; pick one and the agent continues it with its full context.
An agent with no old sessions starts a new one at once.

This also works for work you started in Claude Code or OpenCode outside DuoHive.
The picker lists sessions of the agent's own CLI, in its directory and its kept worktrees, so use an agent set to the same CLI and directory.

### Come back after a reboot

Start DuoHive again.
The agents that were working, waiting or starting come back in their own sessions, and their rows say `resumed after restart`.
The turn each one was in is cut short, and DuoHive doesn't tell them to go on, so send each one a message to continue.
An agent with an unfinished session goal takes it up again with that message.

To leave them stopped instead, untick *Resume working, waiting or starting agents after a restart* in Settings (`,`).

### Change the org

Use `n` to add, `e` to edit, `m` to move and `d` to delete a team, role or agent, or ask Duo ("add a frontend agent to Payments").
Duo's changes arrive as a card in **Needs you**: `enter` opens it, then `y` approves, `n` rejects and `e` edits.

In a form:

- `tab` and `↑` `↓` move between fields, `ctrl+s` saves, and `esc` cancels.
- A field in brackets with a `▾`, such as `[ slate ▾ ]`, is a list: `←` `→` change the value, and `enter` opens the list.
- A directory field suggests folders as you type a path that starts with `~/` or `/`.
- A form widens with your window, up to 120 columns, so long prompts and paths are easier to read.
  *Give work* does the same.
- A prompt's border counts its lines and words, such as `line 3 of 9 · 164 words`.
- Changes to a running agent's instructions, model or directory apply at its next start. A changed goal applies at once.

### Learn from your own use

DuoHive records, on this machine only, how each agent's tasks end (finished, stopped by you, errored) and which features you use.
It keeps the detail for 14 days and daily summaries for about six months, and sends nothing anywhere.

After 20 finished tasks a **review** card arrives in **Needs you**.
Approve it, and Duo reads the figures and proposes at most three changes, each an ordinary card with a `Why` row.
Reject it, and it asks again after 20 more tasks.
Duo can read the figures only while a review you approved is open; they then go to its model provider, as anything Duo reads does.

`duohive stats` prints the same figures (`--json` for a script), and `duohive stats --erase` deletes everything recorded, after asking.
In Settings, *Learn* turns recording and the offers off, starts a review now, and erases the data.

## 5. Keys

You can change most single-key actions in Settings (`,`), under *Keys*.

| Where | Key | Does |
|---|---|---|
| Anywhere | `tab` · `esc` | next pane · back one level |
| | `c` | show or hide the Duo chat |
| | `f` | filter the tree by state |
| | `w` · `,` | worktrees · settings |
| | `?` · `q` | key map · quit (agents keep running) |
| Org | `↑` `↓` | move |
| | `←` `→` | fold or unfold a team or role, or move to its parent or first child |
| | `enter` | type into the selected agent; start or resume it when it is stopped |
| | `space` | give work to the selected agent or role |
| | `s` | stop the selected agent |
| | `n` · `e` · `m` · `d` | new · edit · move · delete (a stopped agent) |
| | `z` · `v` | zoom the agent · show or hide last replies |
| | `o` | open `org.toml` in your editor |
| Typing to an agent | `ctrl+q` | stop typing and go back to the tree (when zoomed, to the zoomed agent) |
| Writing text | `shift+enter` | add a line, in the chat and in an agent's input too; `alt+enter` does the same in every terminal |
| Forms and Give work | `ctrl+s` · `esc` | save or give the work · cancel |

With the mouse: click a row to select it, click its `▾` or `▸` to fold it, right-click for its menu, drag it to move it, and click in the agent pane to type.
The click also goes to the agent, so buttons in its own screen work, such as Claude Code's *Jump to bottom*; scroll back down first if the title says `scrolled`.
Drag over text in the agent pane, the chat or Needs you to copy it.
In Claude Code's full-screen mode (`/tui fullscreen`), hold the pointer at the top or bottom edge of the conversation to keep scrolling, so you can copy text longer than the screen; Claude Code itself shows what it copied.
In OpenCode, in Claude Code outside full-screen mode, over SSH, and while Claude Code waits for your answer, a drag copies only the text you can see.
An agent that was already running when you updated DuoHive also copies only visible text until you restart it.

## 6. When something looks wrong

- **`tmux` not found:** install tmux 3.2 or later and start again.
- **"Make the window at least 80×24":** the terminal is too small. Enlarge it, or use a smaller font.
- **`has a question open`:** the agent's terminal shows a permission prompt or a question, even if its row says finished, so DuoHive stopped typing. Press `enter` on the agent, answer it, and leave its terminal with `ctrl+q`. Your task waits meanwhile, and a line under the agent says `task waiting`: press `space` on the agent to open it, oldest first if there are several, and `ctrl+s` to give it. There, `esc` keeps it for later and *Cancel* discards it. Waiting tasks are lost when you quit DuoHive. A chat message comes back to your input, to send again. Messages from other agents, your answers to cards and a review you approved wait (`✉`) and go in by themselves. A chat message you send while others are already waiting for that agent waits its turn behind them. If the prompt opened while DuoHive was typing, the text can already be in the agent's input box: look there before you give the task or send the message again. A message from another agent, a card answer or a review caught that way doesn't go in by itself.
- **A resumed agent says `couldn't resume`:** its old session is gone, unreadable or in use by another agent. Press `enter` on it to start a new one.
- **`shift+enter` sends instead of adding a line:** the terminal can't tell it from `enter`. Use `alt+enter`.
- **`ctrl+s` or another `ctrl` key does nothing on a non-Latin keyboard layout:** some terminals send the layout's own letter. Switch to a Latin layout, or use the button (`tab` to it, or click).
- **An `org.toml` banner:** you edited the file by hand and it doesn't parse. DuoHive keeps running on the last good org and never overwrites your file. Press `o` to open it and fix it.
- **To see the raw sessions:** `tmux -L duohive list-windows -a`.

Your org and settings are in `~/.config/duohive`, and everything DuoHive records is in `~/.local/share/duohive`.

More: [README](../README.md) · [requirements](product/prd.md) · [UI/UX spec](ux/ui-spec.md)
