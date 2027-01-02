# DuoHive — Product Requirements

> Run your AI coding agents as a team, not a pile of terminals.
>
> **Vision: an Engineer Factory.** Define your team once, break each story into small, well-specified subtasks, and the right agent picks up each one and gets it done.

**Owns:** what DuoHive does, for whom and why; scope, release phases and product decisions.
**Does not own:** how screens look and behave (the [UI/UX spec](../ux/ui-spec.md)), how it is built (the [technical design](../design/technical-design.md)), or build status ([plans/status.md](../plans/status.md)).
Living document, edited in place; see [where each kind of fact lives](../README.md#where-each-kind-of-fact-lives).

**Conventions for this document:**
- **Priority and release tags:** requirements carry MoSCoW priority (Must, Should, Could, Won't); work left for a later release is marked *after v1*.
- **Feature sections** follow *Why*, *How it works*, *Not in scope*, and are added under Solution Detail.
- **A product decision** is recorded in the Decisions Log with its date, the alternatives and the reason, and not only in prose.
- **Open questions** are listed here until answered; the answer then moves to the Decisions Log.
- **No build status and no implementation detail:** link to the plans and the technical design instead.

---

## Problem Statement

Developers and engineering leads now run several AI coding agents at once (Claude Code, OpenCode, Codex), but every tool for that treats agents as a flat list of throwaway terminal sessions.
With 5–10 agents it is already hard to see who is working, who is stuck waiting for an approval, and what each one was told to do; with dozens, the tools themselves get heavy and slow.
The cost is idle agents nobody noticed, instructions retyped for every session, and a manager who spends their attention babysitting panes instead of directing work.

## Evidence

- The author runs **5–10 agents a day** today and expects to need **10–100** on a capable machine.
- **Every tool in the market is a session manager.**
  Claude Squad, Conductor, Crystal (now Nimbalyst), Vibe Kanban and similar tools give each task a fresh session, usually in its own git worktree.
  Agents don't keep a lasting identity, and coordination is routed through the user ([comparison](https://munderdiffl.in/blog/claude-code-orchestration-tools-compared/), [roundup](https://parallelcode.app/blog/multi-agent-coding-tools-2026/)).
- **Only one tool lets agents coordinate, and it covers one CLI.**
  Claude Code Agent Teams has a lead session that coordinates teammate sessions.
  It is Claude-only, experimental, and its teams last one run.
- **Plain tmux shows no status:** it neither shows agent status nor notifies when an agent needs input, which is the most-cited reason people adopt a manager ([HN discussion](https://news.ycombinator.com/item?id=49107749)).
- **The overhead grows with the agent count:** guides recommend 3–5 agents at most because of coordination overhead ([ClawTab](https://clawtab.cc/articles/claude-code-parallel-agents-tmux)), which DuoHive aims to remove rather than accept.
- **The primary user's own answers** (the author, an engineering manager):
  - **Same work, same agent:** the same kinds of work go to the same kind of agent again and again, for example a backend agent per repo.
  - **Same instructions:** most tasks reuse the same skill prompt.
  - **Teammates over tasks:** they would rather pick a teammate than start an anonymous task.
  - **One task per agent feels natural:** tickets should be small, with clear acceptance criteria and a spec, and a story splits into subtasks (backend, QA, frontend) that a manager assigns to the right agent on the team.
- *Assumption, needs validation (3–5 conversations with other leads running 5+ agents):* other managers work the same way.
  Developers who think only in parallel tasks may find the org set-up heavier; see Open Questions.

## Users & Context

**Primary user**

- **Who:** an engineering manager or tech lead who runs 5–10 AI coding agents on Claude Code or OpenCode across several repos, often for different projects or teams.
- **Current behaviour:** opens agents in tmux panes or a session-manager TUI, retypes each agent's instructions, and checks panes one by one to find who is stuck.
- **Trigger:** a new batch of work (a sprint, a set of fixes) to spread across agents, or the moment several agents are waiting at once and it's unclear which.
- **Success state:** opens one screen, sees the whole team, asks Duo what is blocked, and unblocks it, without opening a single pane unless they want to.

**Job to be done**

When **I have more work than I can do and a team of AI agents to do it**, I want to **organise them like a real team and direct them from one place**, so I can **keep every agent busy on the right thing without babysitting terminals**.

When **a story ticket comes in**, I want to **break it into small subtasks (backend, QA, frontend) with clear acceptance criteria and hand each to the right agent**, so I can **ship the whole story without doing every part myself**.

**Non-users (v1)**

- **Someone running one agent at a time:** the CLI alone is enough.
- **Someone who wants a GUI, a web board or cloud agents:** DuoHive is local and terminal-first.
- **Someone who wants fully autonomous multi-agent pipelines:** v1 keeps a human in charge.
- **Windows-native users:** tmux is required.
- **Codex-only users:** v1 supports Claude Code and OpenCode; Codex is deferred to after v1.

**Secondary user: the task runner.**
A developer who just wants several tasks run in parallel and doesn't care which agent does which.
They start from the **Agent Squad** template and give tasks to its Generalist role, never to a named agent, so the org model costs them nothing.

## Proposed Solution

DuoHive is an open-source terminal app that runs your agents as an **org chart**: teams, roles and **standing agents**, each with its own name, instructions, directory and CLI (Claude Code or OpenCode in v1), which you steer from **one screen**.
At the root of the tree sits **Duo**, a manager agent you chat with; Duo can see the whole org, message any agent and start or stop them, so you direct the team in plain language instead of hopping between panes.
DuoHive stays light enough to forget it is running, from 10 to 100 agents.

We chose standing agents in an org chart over the market's session-per-task model because the problem is not "run tasks in parallel", which existing tools do well.
The problem is "manage a team of agents over days": knowing who does what, giving each one standing instructions once, and seeing the whole team at a glance.

## Key Hypothesis

We believe that **an org chart of standing agents, a manager agent you chat with, and one screen showing the whole team** will **cut the effort of running many coding agents** for **engineering leads and developers who run 5+ agents a day**.

We'll know we're right when **the author replaces their current tool with DuoHive for daily work for 30 consecutive days**, and **a new user goes from install to 3 working agents in under 10 minutes**.

## Success Metrics

| Metric | Target | How measured |
|---|---|---|
| **Daily use (primary)** | Author uses DuoHive as the only agent tool for 30 consecutive days | Self-report log |
| Time to first team | Install → 3 working agents in < 10 min, README only | 3 first-time users, timed |
| Idle CPU | < 1% at 10 agents · < 3% at 100 | Built-in benchmark, each release; gated on Apple M-series (Linux numbers are reported but don't block a release) |
| DuoHive memory | < 20 MB at 10 agents · < 60 MB at 100 | Same benchmark (DuoHive only; agents and the `duohive mcp` helpers excluded, the helpers' total reported; the tmux control client counts) |
| Status freshness | Reported (hook) states on screen < 1 s at 10 · < 2 s at 100; screen-read (`~`) states < 2 s | Same benchmark |
| Start-up | First frame < 100 ms at 10 · < 300 ms at 100 | Same benchmark |
| Binary size | < 10 MB | Release artifact |

## Scope

What the first release must do, and what it deliberately does not.


### MVP scope

The minimum to test the hypothesis is **every Must row**: an org chart of standing agents on both v1 CLIs (Claude Code and OpenCode), the one screen, Duo with chat, start and stop and approval cards, agent messaging, Needs you and alerts, honest status, setup templates, task to a role, agents that outlive the app, and the performance targets.
Phases 1–4 deliver them. Should and Could items ship if they fit; they don't block the 30-day daily-use test.

### What We're NOT Building (v1)

| Not building | Why |
|---|---|
| Agents that delegate to agents (a chain of command) | The tree organises; you direct. Autonomous delegation is a different, riskier product (cost, loops, trust) |
| Jira or any ticket system | Work is given in plain language, directly or through Duo; integrations come after the core is proven |
| Forking an agent's old conversation | An agent continues the original session (see *Resume an old session*); working in a copy of it is not planned |
| Diff review inside DuoHive | Agents and git already cover review; not core to "managing a team" |
| Shared task lists and file locks | Duo and messaging cover coordination for v1 |
| Shell terminals nested under agents | Not needed to manage agents |
| Codex | Deferred to after v1: focus on two CLIs, Claude Code and OpenCode, done well; Codex is a later candidate |
| Custom CLIs beyond Claude Code and OpenCode | Two well-supported CLIs first; pluggable CLIs later |
| Windows, accounts, cloud sync, any upload of usage data | Local-first and private; Windows lacks tmux (WSL2 best effort). Usage is recorded on your machine only (see *Learn from your own use*) |

---

## Solution Detail

### Core capabilities (MoSCoW)

| Priority | Capability | Rationale |
|---|---|---|
| **Must** | Org chart: teams → roles → standing agents, edited in-app, saved to a shareable file; one org per install | The core of the hypothesis |
| **Must** | Agent definition: name, CLI (Claude Code or OpenCode), flags, directory, prompt, model, effort; inherited from team and role, prompts stack | Instructions written once, not per session |
| **Must** | One screen: the org as a tree you fold, one line per agent with its state, time and last reply (the reply when the last-reply setting is on and there is room), the selected agent's live terminal, chat with Duo | See and steer the whole team at a glance |
| **Must** | Duo, a manager agent: chat, see the org, message agents, start and stop them, and propose org changes you approve through approval cards; every action visible | Direct the team in plain language |
| **Must** | Agent-to-agent messages, delivered only when the receiver is at rest. Each sender is identified by a per-launch secret token DuoHive issues, never by a name anyone can set | Duo, and agents, can coordinate safely; no agent can pose as Duo to start a delegation chain |
| **Must** | "Needs you" list (waiting, quiet and errored agents, and pending approval cards) and desktop notifications | Nobody stuck unnoticed |
| **Must** | Honest status: exact where the CLI reports its state, marked `~` where DuoHive is reading the screen, and "quiet" for an agent unchanged too long | You always know how much to trust a status, and a silent agent can't hide |
| **Must** | Light at scale: the targets in Success Metrics | A requirement, not a feature: the reason to rebuild |
| **Must** | Agents keep running when DuoHive closes; reopening reconnects | Standing agents must outlive the app |
| **Must** | Setup templates: pick Agent Squad, Product Team, Engineering Org or Blank to get a ready-made org, then customise anything | Managers and task runners both start in seconds; advanced users build their own |
| **Must** | Give a task to a role: a free agent in it takes the task; if none is free, an approval card from Duo proposes a new agent, even while Duo is stopped or busy | Task runners never have to pick a teammate |
| **Should** | Give work to an agent with one key (`space`); type straight into an agent's pane | Fast steering without the chat |
| **Should** | Worktree option when giving work: run the task in the agent's own directory, or in a fresh git worktree on a new branch, removed automatically once that branch is merged | Two agents on one repo don't collide; the manager picks per task |
| **Should** | Model and effort picked from what each CLI offers | Choices stay current with the CLIs |
| **Should** | Directory fields suggest folders as you type a path (git repos marked), in every form that asks for a directory | A path is typed once and right |
| **Should** | Prompts and tasks are written in one text editor inside DuoHive: long text wraps to the window, the whole text can be read and edited in one place with its lines and words counted, and one new-line key, which you can change ([UI/UX spec](../ux/ui-spec.md) §4.10), works there, in the chat and when typing to an agent | Prompts and tasks are prose, often many lines; a small box hides most of it |
| **Should** | Every action by key and by mouse; `?` key map | Usable by everyone |
| **Should** | Key bindings you can change: a Keys screen in Settings that refuses clashes | Fits your hands and your terminal's own keys |
| **Should** | Pick up where you left off: after a reboot, DuoHive resumes the agents that were working, waiting or starting, in their own sessions, and the org pane comes back as you left it (folds and selection) | A reboot or crash costs no working context, and the org looks as you left it |
| **Should** | Resume an old session: pick a past Claude Code or OpenCode session for an agent's directory, including ones started outside DuoHive, and the agent continues it with its full context | Finish work started outside DuoHive, or earlier, without re-briefing the agent |
| **Should** | Learn from your own use: DuoHive records tasks and feature use on your machine; a review card makes Duo study the figures and propose prompt and org changes you approve | Prompts and the org get tuned from evidence about this user, not by feel |
| **Should** | Session goal: an agent's own prompt can be its goal, which it works toward turn after turn until it is met; saving a new one replaces it in the running session | The role says how to work and the agent what to achieve, without retyping it or restarting |
| **Should** | The Duo chat pane is hidden by default (`c` shows it) | More room for the agent; Duo is still one `enter` away |
| **Could** | Zoom the agent pane; compact tree view | Comfort at high agent counts |
| **Won't (v1)** | Delegation chains, Jira, forking a conversation, diff review, shared tasks and locks, nested terminals, Codex (deferred to after v1), custom CLIs | See *What We're NOT Building* |

### The org model

```
You (the manager)                ← root; your manager agent, Duo, lives here
├── Team: Payments               ← optional grouping, usually one project
│   ├── Role: Backend            ← a position, with the full prompt for its work
│   │   ├── auth-service         ← agent (standing teammate)
│   │   └── billing-api
│   └── Role: QA
│       └── pay-qa
└── Team: Growth
    └── Role: Backend
        └── web-app
```

- **Colour:** each team (and each role directly under you) has one colour from a small fixed palette of eight, given in turn, among the teams and the roles directly under you, when it is created and changeable in its edit form; its roles and agents are drawn in it.
  It is saved in `org.toml`, so a shared org looks the same to everyone.
- **Levels:** three fixed levels under you: team → role → agent.
  - Teams are optional: a role can sit directly under you.
  - Agents never sit under other agents.
- **Standing agent:** a named teammate with **at most one live session at a time**. To do more in parallel, add another agent to the role: a role works on as many tasks at once as it has agents.

| Agent field | Meaning |
|---|---|
| Name | Unique; how you address it (`@auth-service`) |
| CLI | Claude Code or OpenCode |
| Flags | Extra options passed to the CLI |
| Directory | Where it works |
| Prompt | Its standing instructions, or its session goal (*Session goal*) |
| Model, effort | Chosen from what the CLI offers |
| Worktree default | Whether new work runs in a fresh git worktree (on/off); you can change it each time you give work |
| Status (live) | stopped · starting · working · waiting on you · finished · idle · errored, plus **quiet** as an overlay. Rows say "waiting"; definitions say "waiting on you". A `~` before the state (`~● working`) means DuoHive is reading the screen rather than hearing it from the CLI |

- **States:**
  - **idle:** at rest with a live session and nothing new.
  - **finished:** the turn just ended and you haven't looked; it becomes idle when you select the agent. Duo goes straight to idle after a turn and never raises "finished" alerts.
  - **quiet:** a working or starting agent with no output and no hook for the quiet threshold (default 5 minutes, a setting). It replaces the working glyph. A waiting agent stays waiting.
  - **errored:** a failed launch or a crash (an unexpected exit). It shows the reason and stays in Needs you until you give it work or stop it. A normal exit is stopped.
- **Inheritance:** a team or role can set any agent field as a default for everything under it.
  - **Prompts stack:** org, then team, then role, then agent. For example, "API URLs use hyphens" is written once, on the Backend role.
  - **Everything else:** the nearest value wins.
- **Lifecycle:**
  - **Starting:** an agent starts when it is given work, or when you press `enter` on it: a new session with no task (it waits, idle), or an old one you pick (*Resume an old session*).
    It never starts just because DuoHive opened, so 100 defined agents cost nothing until used.
    The one exception is after a restart (*Pick up where you left off*): agents that were working, waiting or starting come back.
  - **Giving work, by state:**

    | State | What giving work does |
    |---|---|
    | stopped (or errored) | Starts a fresh session with the task |
    | finished or idle | Types the task in as the next turn of the existing session, which keeps its context |
    | working or waiting | Refused, with the offer "send as message instead"; the message waits until the agent is at rest |

  - **Free:** for a task given to a role, a free agent is one that is stopped, finished or idle, and not still taking a task or getting a worktree ready.
  - **Stopping:** it stops when you or Duo stop it, or when its CLI exits normally. `s` on a running agent stops it, asking first. Its next task starts a fresh session.
  - **Deleting:** only a stopped agent can be deleted.
  - **Renaming:** only while the agent is stopped and has no worktrees.
  - **Worktrees:** a task run in a worktree keeps it while the work is in progress. DuoHive removes the worktree once its branch is merged and it has no uncommitted changes:
    - **merges detected:** normal, squash and rebase;
    - **merged into:** `origin`'s default branch when there is a remote, else the local default branch;
    - **checked:** when the agent finishes, after start-up, when the worktree list opens, and every 10 minutes;
    - **by hand:** an unmerged or dirty worktree stays until you remove it, and removing one that isn't merged and clean asks first.
- **Messages to a stopped agent:** your own `@agent` message starts it, with the message as its task.
  A message from another agent waits, shown as `queued · stopped`.
  Your messages to a working agent also wait until it is at rest.
  Your answer to an approval card, when Duo is stopped, waits for Duo as `queued · stopped` and doesn't start it.
- **Where the org lives:** in a readable file (`org.toml`) you can share or keep in git.
  DuoHive writes it, and hand edits are picked up on the next start.
  Live state (sessions, chat history) stays on your machine.
  - **One org per install in v1.** "New org from template" replaces the current org's teams, roles and agents after a confirmation, keeping Duo, the org defaults and a backup.
  - **A missing directory** makes only that agent invalid, with the error on its row; the rest of the org keeps working.
  - **Org defaults vs Settings:** `org.toml` holds the org-level defaults (org prompt, default CLI, model, effort, worktree setting) and Duo's name and CLI, edited through **Edit org** on the Duo row.
    Settings are personal only: your name, theme, key bindings, alerts, the quiet threshold, the last-reply display and reduce motion.

### Duo, the manager agent

Duo is a Claude Code or OpenCode session at the root of your org. "Duo" is the default name, since you and Duo make the duo in DuoHive; you can rename it.
Changing Duo's CLI restarts Duo after a confirmation.

| Duo can | Example |
|---|---|
| Chat about anything | A normal AI chat |
| See the org and each agent's screen | "What's blocking the Payments team?" |
| Message an agent and wait for its answer | "Tell auth-service to rebase and run the tests, then tell me what failed" |
| Start and stop agents, choosing directory or worktree | "Start pay-qa on the login regression, in a worktree" |
| Give a task to a role | "Give the flaky date test to the Generalists" |
| Propose an org change (add, edit, move or remove a team, role or agent); it happens only after you approve | "No frontend agent in Payments. Add `pay-web` (Frontend, Claude, ~/code/web)? [Approve] [Edit] [Reject]" |
| Read how your agents have been doing | "Backend's tasks end with you stopping them 40% of the time" (see *Learn from your own use*) |
| **Cannot:** change the org without your approval | The org's structure stays yours |
| **Cannot:** stop a starting, working or waiting agent without your approval | Stopping a finished, idle or errored agent is direct; a stopped agent is refused |
| **Cannot:** propose removing an agent that isn't stopped | The core rejects it |
| **Cannot:** approve anything for you | Commit, push, merge, publish and delete wait for you |

- **Tools:**

  | Who | Tools |
  |---|---|
  | Every agent | `list_agents`, `send_message`, `message_status` |
  | Duo only | `read_agent`, `wait_for_agent`, `start_agent`, `stop_agent`, `assign_to_role`, `propose_org_change`, `read_stats` |

- **On screen:** Duo is the first row of the org pane, so the one agent that runs the org is also the first thing in it. You can rename Duo (Edit org): the row follows the new name.
- **Identity:** each session gets a per-launch secret token, generated by DuoHive, passed in the session's environment and checked by DuoHive on every tool call.
  It is never a name anyone can set, so no agent can use Duo's tools, and agents can't build delegation chains.

- **Visible actions:** every action Duo takes appears in the chat as an `→` line.
- **Approval cards:** a proposed org change, or Duo stopping a starting, working or waiting agent, shows as a card in a dialog like the forms, opened from its Needs you row (a card never opens by itself and never covers an agent's terminal), one at a time, oldest first, with **Approve** (`y`), **Edit** (opens the form pre-filled; not on a stop card) and **Reject** (`n`).
  Nothing changes until you approve.
  Each pending card is also listed in Needs you, and Duo keeps working while it waits: your answer reaches Duo later as a message from you.
- **Approvals stay with you:** commit, push, merge, publish and delete wait for you, for **every agent**, Duo included.
  Each CLI's own permission prompts enforce this: DuoHive never auto-approves, and Duo cannot approve for you.
  The one exception: each launch pre-approves DuoHive's own tools (messages, status, Duo's actions), none of which commits, pushes, merges, publishes or deletes.

### One screen

The exact visuals for every screen, with the diagram of the main screen, are in the [UI/UX spec](../ux/ui-spec.md) (§4.1).
It has three panes: the org pane, with Needs you pinned at its bottom; the live agent pane; and the Duo chat pane, which is hidden by default (`c` shows it).

- **Status you can trust:**
  - **Exact where reported:** Claude Code reports its state through hooks, OpenCode through its events. Those states show plainly.
  - **Marked where read:** where a CLI reports nothing, DuoHive reads its screen and marks the state with `~`.
  - **Quiet agents surface:** a working agent with no output and no hook for the quiet threshold shows "quiet" and joins **Needs you**, so a stuck agent shows up even on a CLI that reports little.
- **Org pane:** the org as a tree you fold, team → role → agent, one line each.
  - Each team has its own colour, so you find it at a glance; a colour marks the group, never a state.
  - An agent's line starts with its state, then its name, any waiting messages, how long it has been in that state and its last reply while there is room.
    Selecting a line never changes its height, so nothing below it moves.
  - Duo is the first line; teams and folded roles carry a roll-up of what needs you.
  - **Needs you** is pinned at the bottom: every waiting, quiet or errored agent and every pending approval card, oldest first, so nothing waits unseen.
  - The exact layout is in the [UI/UX spec](../ux/ui-spec.md) (§4.1.5).
- **Agent pane:** the selected agent's live terminal.
  One click inside the pane on a running agent, or `enter` on its row, starts typing into it (a click on its row only selects it); `ctrl+q` stops typing, and `z` zooms it.
  A click on the terminal also reaches a CLI that takes the mouse, so the CLI's own buttons work.
- **Desktop alerts:** for every Needs you entry, and when an agent other than Duo finishes.
- **Duo pane** (hidden by default, existing installs included; `c` shows or hides it, and the choice is saved):
  - **hidden:** you talk to Duo by selecting its row and pressing `enter`, which types into Duo's own session; `@agent` and `/` need the pane, and Give work (`space`) reaches any agent.
    Cards live in Needs you, so hiding the pane hides none of them; Duo's `→` action lines show once in the footer while it is hidden;
  - **plain text** goes to Duo;
  - **`@agent text`** goes straight to an agent (it waits if the agent is busy, and starts it if it is stopped);
  - **commands:** `/help` and `/agents`;
  - **suggestions** on `/` and `@`;
  - the chat history survives restarts.
- **Moving and sizing:** `tab` or a click moves between panes (a click on a row selects it and keeps that pane's focus, so the arrow keys keep working; a click inside the agent pane on a running agent starts typing; `tab`, the arrow keys and a click on a row never do).
  On a small terminal, the agent pane shrinks first.

### Setup templates

Templates give a ready-made org in seconds; everything they create stays editable.
They are offered at first run and later through "New org from template", which replaces the current org's teams, roles and agents after a confirmation, keeping Duo, the org defaults and a backup.

| Template | What you get | For |
|---|---|---|
| **Agent Squad** | One role, Generalist, directly under Duo (no team), with N agents (default 3, from 1 to 100) sharing one directory and CLI. Give a task to the role, and a free agent takes it | Task runners who want parallel work |
| **Product Team** | One team with Backend, Frontend and QA roles, one agent each, with a starter prompt per role | A small team shipping stories |
| **Engineering Org** | Several teams you name, each with Backend and QA roles and its own repo | Managers running many projects |
| **Blank** | Only you and Duo | Advanced users who build their own |

- **Agent Squad tasks:** with a squad, tasks go to the Generalist role, not to an agent (task to a role). Worktrees default to **on**, so squad agents never collide in the shared directory.
- **More templates later:** the set can grow, and saving your own org as a template is a later candidate.

### Resume an old session

**Why:** an author often starts work in Claude Code or OpenCode directly, outside DuoHive.
Later they want the repo's standing agent to finish it, and re-briefing it from the beginning throws the context away.
Resuming hands the agent that whole conversation.

**How it works:**
- **Asked for, never automatic.**
  `enter` on a stopped or errored agent opens the picker with `＋ New session` first (an agent with no sessions starts a new one at once); `r` does the same, and on a running agent it says to stop it first.
  `s` only stops.
  On an errored agent whose CLI session is still up, starting or resuming closes that session first, as `s` does.
- **The picker** looks like Claude Code's own: a search box and one entry per session, newest first, each a title over a line with its age and, where the CLI provides them, its git branch and size.
  Search matches the title and, where there is one, the branch.
- **Which sessions:** every session the agent's CLI saved for the agent's directory and for each worktree the agent still keeps, including sessions started outside DuoHive.
  DuoHive's own sessions are listed the same way.
  An entry in a worktree names it; resuming runs in the session's own directory and marks that worktree in use again (the worktree rules then apply as for any run there).
  - Claude Code: read from its session files under `~/.claude/projects/`.
    They are the CLI's internal format, not an API: a version DuoHive can't read shows a note, never a crash, and is added to the tested-versions list like any CLI change.
  - OpenCode: read from `opencode session list --format json`, kept to sessions in those directories (OpenCode lists a whole project).
    A spike showed the JSON carries each session's directory, title and last-written time but no branch or size, so an OpenCode entry shows its title, age and worktree only, and search matches the title; `--session` resumes it from there.
- **A session live in another DuoHive agent** is marked `in use by <agent>` and can't be resumed: DuoHive records each running agent's CLI session id from its hooks to know this.
  Two agents can share a directory, so the 5-minute warning alone would miss a session at rest in another agent's pane.
- **Resuming continues the original session itself** (`claude --resume <id>`, `opencode --session <id>`; both flags, and that DuoHive's per-launch flags and the hooks' session id still work with them, are confirmed by spikes before planning), with DuoHive's per-launch hooks, token and role instructions as for any start.
  The agent reopens at rest, showing its old conversation, for the author to type; DuoHive types no task.
  Messages queued while the agent was stopped are delivered at its first rest, as after any start.
- **A session that may be open elsewhere:** DuoHive can't see other terminals, but it sees when a session was last written.
  One written in the last 5 minutes gets a warning that it may still be open in another terminal, and a confirmation, before it resumes.

**Not in scope:** a picker on every start, continuing in a copy (`--fork-session`), giving a task while resuming, hiding DuoHive's own test sessions, and sessions from other directories.

### Pick up where you left off

**Why:** the author runs the org for days. A reboot, a power cut or a crash must not cost them the working context of every agent, or make them start each one again by hand.

**How it works:**
- **DuoHive closed or crashed, machine still up:** nothing changes. Agents run in their own tmux server, so they keep running, and DuoHive reattaches to them at start-up.
- **The machine restarted (the tmux server and every agent window are gone):**
  - **Which agents come back:** those that were working, waiting or starting when the windows disappeared, and that have a recorded CLI session id.
    Agents that were idle, finished or stopped stay stopped, as before.
    DuoHive can't tell a reboot from a window killed by hand; both count.
  - **How:** each comes back through the Resume path above, in its own session, directory and worktree, with DuoHive's hooks, token and role instructions.
    Duo goes first, then the rest in tree order, three at a time, so a large org doesn't start everything at once.
  - **At rest, no nudge:** a resumed agent reopens at rest with its full conversation, and DuoHive types nothing into it.
    The turn it was in the middle of is gone, and so is any approval it was waiting on.
    Its row says `resumed after restart · was working` (or `waiting`, `starting`) until its next turn starts, so the author knows to tell it to continue.
    A task that was running is never re-sent, so no side effect can run twice unseen.
  - **When the session can't be resumed:** the CLI no longer has it, or the CLI can't be run.
    A session that no longer exists leaves the agent `stopped` with `couldn't resume · session not found`.
    A resume that fails to launch makes it `errored` with the reason.
    Either way nothing is retried, and `r` still works by hand.
  - **If DuoHive closes or the machine restarts again mid-restore:** agents not yet resumed are still marked and come back at the next start.
    Starting an agent, giving it work, or deleting it clears its mark.
  - **A setting:** `resume_after_restart` in Settings (on by default). Off, nothing is kept and those agents stay stopped, as before; `r` still finds their sessions in the picker.
- **The org pane comes back as it was:** which teams and roles are folded and which row is selected are saved as they change, in local state (not in `org.toml`, which stays the shareable structure), and restored on the first frame.
  A name no longer in the org is ignored.

**Not in scope:** continuing the interrupted turn, re-sending the last task, resuming idle or finished agents, restoring typing mode, zoom or the scroll position, and any change to what `org.toml` holds.
When the tmux server dies while DuoHive is open, nothing changes: the agents are `errored` with `tmux server exited`, and `r` resumes them by hand.

### Learn from your own use

**Why:** the author tunes prompts and the org by feel.
DuoHive sees every task, so it can show which roles and prompts work for this user, and help improve them, on their machine and with their approval.

**How it works:**
- **Recording:** DuoHive keeps, in local state, one row per task and a count of how often each feature is used.
  - A task is one working period of an agent other than Duo, however it started (Give work, a role, Duo, or you typing).
    Its row holds the agent, its role, which version of its prompts it ran under, how it ended (finished, errored or stopped by you), how long it took, how often it waited on you, and whether you sent a follow-up within 10 minutes.
  - It holds no message text, no replies and no screens. Prompt versions are kept, because they are what gets tuned.
  - Feature counts are per day (screens, panes and actions used), with no content.
- **DuoHive uploads nothing.** It adds no network call and shares nothing, and recording never leaves the machine.
  One thing is yours to start: when you approve a review, Duo reads the figures like anything else it reads, so they go to the model provider of Duo's CLI.
- **It rotates, so it can't fill the disk.** Raw task rows are kept 14 days and then folded into daily summaries, which are kept about 6 months, with a fixed cap on the raw rows (both periods can be changed in `settings.toml`; the size and the limits are in the technical design).
  Older figures are therefore summaries, with an approximate median duration.
- **`duohive stats`** prints what Duo is shown: per role and agent, the tasks, how they ended, the time they took and how each prompt version did, plus the feature counts. `duohive stats --erase` deletes everything recorded.
- **The review card:** after 20 finished tasks since the last review, Needs you gets a review card with the headline figures.
  - **Approve** gives Duo the task of reviewing the org from the stats, and starts Duo if it is stopped (the one card that does).
  - **Reject** asks again after 20 more tasks. Settings can turn the offer off.
  - Like every card it never opens by itself, and nothing runs until you approve it.
- **Duo's review:** Duo reads the stats and proposes at most 3 changes to the org, prompts included.
  Each is an ordinary approval card, with a `Why` line that cites the figures.
  Nothing changes unless you approve it.
- **It learns from your answers:** every card's outcome is recorded with the prompt version before and after.
  The next review sees which suggestions you took and how the new version did, and does not repeat one you rejected.
- **Settings:** recording on or off (on by default), review offers on or off, a Review now button, and an erase button.

**Not in scope:** any upload, account or comparison between users; a change made without a card; reading what agents wrote; a review that starts by itself.

### Session goal

**Why:** a role's prompt says how to work, but what one agent should achieve is retyped as a task, and the agent stops after each turn whether or not the work is done.
Claude Code and OpenCode can both hold a goal for a session: after each turn a check decides whether it is met, and the agent goes on until it is.

**How it works:**
- **One choice.** An agent's own prompt is either part of its instructions, the default, or its session goal. Only agents have this choice, not the org, a team or a role.
- **What the agent gets:**

  | | Instructions (how to work) | Goal (what to achieve) |
  |---|---|---|
  | **Off** | org + team + role + the agent's own prompt | none |
  | **On** | org + team + role | the agent's own prompt, and nothing else |

  For example, with the goal on:

  ```
  Instructions   Org             Ask before you delete anything.
                 Team: Payments  One repo; make test must pass before every commit.
                 Role: Backend   You are the backend engineer. Write the test first.

  Goal           Failed payments retry up to 3 times. Done when the retry tests
                 and make test pass, or stop after 20 turns.
  ```

  The two are never combined: a standing rule such as "ask before you delete" is never finished, so a goal holding it could not be met.
  Agents of one role share its instructions while each has its own goal.
- **When the goal is set:**

  | The agent is | Saving a new or changed goal |
  |---|---|
  | stopped or errored | It is set at the next start, and the agent starts working on it |
  | finished or idle | It is set now, and the agent starts working |
  | starting | It is set as soon as the agent is ready |
  | working | The current turn is interrupted and the goal replaced; a half-finished step may be cut off |
  | waiting on you | It is replaced once you have answered, so nothing is typed onto the question |

  Edits to the org, team or role prompt still apply on the next start.
- **Clearing it:** making the prompt part of the instructions again, or emptying it, clears the goal in the running session.
- **With a task:** an agent started with a task does the task first; its goal is set when that turn ends.
- **While a goal is active** the agent counts as working between turns, so it raises no "finished" alert and messages to it wait until the goal ends.
- **When it ends:** a goal that is met, or that the CLI gives up on, is not set again until you change it, so a restart never repeats finished work.
  A goal cut short by stopping the agent is set again at its next start.
- **Approvals are unchanged:** the agent still waits for you wherever its CLI asks.
- **Cost:** a goal keeps an agent working, and spending tokens, until it is met. The form says to give it an end and a limit.

**Not in scope:** a goal on a role, a team or Duo; several goals at once; a goal history; and DuoHive judging whether a goal is met.

### UX principles

Every screen is checked against these before it ships.

1. **One glance answers "who needs me?"** The Needs you list and the status column are readable without moving the cursor.
2. **Colour is never the only signal.** Every state has a glyph and a word, so it works in any theme and for colour-blind users.
3. **Works at 80×24.** Panes shrink and drop detail in a set order; nothing overlaps or breaks.
4. **The same key means the same thing everywhere.** `enter`, `esc`, `tab` and `?` behave consistently in every pane and form.
5. **Nothing important is more than one key or one click away.** Common actions sit in the footer; the rest are in `?`.
6. **Calm by default.** No flashing or animation except a working spinner; alerts only when an agent needs you or finishes.

**UX checks.** Screens are checked against these principles twice:

- **UI/UX improvement pass (end of phase 2):** while phase 2 is in daily use, the author keeps a **friction log** (anything slow, confusing or missed).
  At the end of the phase, a pass fixes the top items in the log and re-checks every screen.
- **Pre-launch check:** before launch, a second check covers the phase 3–4 screens.

### User flow: install to a working team

1. **Install:** `duohive` (one binary; needs tmux and at least one agent CLI).
2. **First run:** set-up asks your name, creates Duo, then offers the templates (Agent Squad, Product Team, Engineering Org, Blank).
   You pick one, fill in its directories and CLI (Claude Code or OpenCode), and the org is ready; edit anything afterwards.
3. **Give work:** select the agent, press `space`, type the task, and choose where it runs: the agent's own directory, or a fresh git worktree on a new branch (the agent's default is pre-selected).
   The agent starts and its status turns to working.
   An agent that is finished or idle takes the task as its next turn instead.
4. **Watch:** the org tree shows each agent's status, time and last reply on its own line. When an agent needs you, it appears under **Needs you** and a desktop alert fires.
5. **Steer through Duo:** ask "what's blocked?" or "tell billing-api to add tests", and Duo answers and acts, showing each action.
6. **Close and come back:** quitting DuoHive leaves every agent running, and reopening shows the team exactly as it is.

### User flow: a story through the factory

1. **Bring the story:** paste or describe a story in the Duo pane: "Story: let users retry a failed payment. AC: …".
2. **Break it down:** ask Duo to split it into subtasks by role. Duo proposes a backend, a QA and a frontend subtask, each small, with its own acceptance criteria.
3. **Review:** you edit or approve the breakdown in the chat.
4. **Assign:** Duo gives each subtask to the right agent on the team (`auth-service` for the backend, `pay-qa` for QA), starting each one, in a worktree where needed, or gives it to a role.
   Each assignment shows as a `→` line.
5. **Track:** the org tree shows each agent working on its subtask. Ask Duo "where is the retry story?" for a roll-up.
6. **Finish:** as each agent finishes, you see its last reply. Duo reports when every subtask of the story is done. Commits, pushes and merges still wait for your approval in each agent's CLI.

---

## Delivery Phases

Product milestones, each usable on its own; the technical plan maps onto these later.
Which phases are done, and what remains: [plans/status.md](../plans/status.md).

| # | Phase | Delivers | Depends |
|---|---|---|---|
| 1 | Org and agents | Define the org (file, a minimal org tree and the team, role and agent forms), start and stop standing agents on Claude Code and OpenCode, the org tree with live status, a basic `bench` | – |
| 2 | One screen | Three-pane layout; agent pane (watch, type and zoom), Needs you, notifications and their Settings, Give work with the worktree option; touchpad scrolling and click to select; theme `auto` follows the terminal; quiet colour; the OpenCode 2.0 port; the UI/UX improvement pass at the end | 1 |
| 3 | Duo and messaging | Duo chat pane, agent-to-agent messages, Duo's start and stop, visible actions, approval cards, task to a role | 2 |
| 4 | Scale and polish | Performance targets met at 100 agents on the release benchmark, first-run setup with templates (Agent Squad needs task to a role, phase 3), model and effort picker, key and mouse completeness, the key-binding editor, the accessibility re-check | 3 |
| 5 | Open-source launch | The pre-launch UX check of the phase 3–4 screens, the CI release gate, README, install channels, CONTRIBUTING, 30-day daily-use test passed | 4 |

- **Phase 1:** the author can run a real team of agents from the tree. Done when the author's daily agents run in DuoHive with correct status, and `bench` reports the basic numbers at 10 agents.
- **Phase 2:** the author never needs to leave DuoHive to watch or answer an agent; a friction log is kept during use, and the UI/UX improvement pass runs at the end of the phase.
  Done when a day's work needs no `tmux attach`.
- **Phase 3:** the author directs the team through Duo. Done when a "what's blocked, then fix it" round trip happens entirely in chat, and a task given to a role reaches a free agent.
- **Phase 4:** DuoHive meets every benchmark target in Success Metrics (idle CPU, memory, status freshness, start-up, binary size) on the release benchmark.
- **Phase 5:** DuoHive is public, and the key hypothesis is tested (30 days of daily use, under 10 minutes to the first team).
- **Alongside phase 5, also part of v1:** *Resume an old session*, *Pick up where you left off*, *Learn from your own use* and *Session goal* ([plans](../plans/v1-roadmap.md#features-added-to-v1)).
- **After v1:** nothing is agreed. Codex stays a candidate.

## Open Questions

None. All were resolved on 2026-10-03; each answer is in the Decisions Log. Interviews with 3–5 other leads before launch remain worth doing, but no longer block the design.

## Decisions Log

| Decision | Choice | Alternatives | Rationale |
|---|---|---|---|
| Product model | Org chart of standing agents | Session per task (market default); chain of command | Matches "manage a team over days"; confirmed by the primary user, who assigns story subtasks to teammates by role; delegation deferred |
| Supported CLIs | Claude Code and OpenCode in v1; Codex deferred to after v1 (decided 2026-10-03) | Claude Code, OpenCode and Codex in v1 | Two CLIs done well beat three done thinly; Codex stays a later candidate |
| One first release | Everything once planned for a v1.1 is part of v1 (decided 2026-12-27) | A separate v1.1 after v1 | No stable version is out and these features already ship in the pre-releases, so a second release number only split the plan |
| Agent identity | One standing agent, one live session | Agent as a template with many sessions | The tree shows what's really running; simple to reason about |
| Resuming old sessions | `r` opens a picker of the sessions in the agent's directory and its kept worktrees, including those started outside DuoHive; the original session continues; one live in another DuoHive agent is refused; one written in the last 5 minutes warns and asks (decided 2026-10-17) | A picker on every start; continuing in a copy; refusing recently active sessions | Gets an earlier session's full context back without re-briefing; the author wants the original continued, with a warning rather than a refusal when it may be open elsewhere |
| Two kinds of user | Setup templates (Agent Squad, Product Team, Engineering Org, Blank) and tasks given to a role | Managers only; task-per-session mode | One product serves managers and task runners; the org model stays intact |
| Hierarchy | 3 fixed levels: team → role → agent | Free-form nesting | Clear, readable, enough for real orgs |
| Inheritance | Prompts stack; other fields nearest-wins | Override everything | Shared rules written once |
| Manager agent | Duo: talk, start and stop agents, and propose org changes you approve | Talk only; start/stop only; full control | A story never stalls on a missing agent, and the org never changes without your say-so |
| Status honesty | Exact states from each CLI; `~` when read from the screen; "quiet" after a threshold, surfaced in Needs you | Always look confident; exact status for fully-hooked CLIs only | The manager knows how far to trust each status, on every CLI |
| Layout | One screen: tree, agent, chat | Separate views | A manager sees and steers without switching |
| Scope | Jira, review, revive, terminals out of v1 | Keep the full feature set | Focus on the hypothesis; a light core |
| Worktrees | An option per task: the agent's directory or a fresh worktree, with a per-agent default | Always a worktree (market default); never | Standing agents usually own a repo; worktrees when agents share one |
| Worktree clean-up | Removed automatically once its branch is merged; never while it holds uncommitted changes | Keep until removed by hand; remove when the agent stops | No pile-up of finished worktrees, and no lost work |
| Stack | Rust + Ratatui, tmux-backed | Go + Bubble Tea; own terminal service | Smallest footprint; tmux keeps agents alive and attachable |
| Name | DuoHive (`duohive`, `dh`); Duo for the agent | Hivly, Cohorai, Myrmi | Personal brand and hive metaphor; clean on registries |
| Branding | Keep DuoHive; lead with "Duo + your Engineer Factory", not "Hive" | Rename (Duocrew, DuoHQ); decide at launch | "Hive" is crowded among agent tools; "Duo" and the factory story set DuoHive apart. No software named DuoHive was found |
| Distribution | Open source, Apache-2.0, own repo | Proprietary; fork an existing tool | The author owns and drives the product |
| States | stopped, starting, working, waiting on you, finished, idle, errored; quiet as an overlay. Finished becomes idle when you look; Duo goes straight to idle | One "done" state; quiet as its own state | You see what's new without losing what's merely at rest; Duo's turns don't raise alerts |
| Giving work by state | Stopped: fresh session. Finished or idle: next turn of the same session. Working or waiting: refused, with "send as message instead". Free means stopped, finished or idle, and not still taking a task or getting a worktree ready | Always a fresh session; queue silently | Keeps context where it helps and never types over a busy agent |
| Errors | A failed launch or a crash is errored, in Needs you, until you give work or stop it; a normal exit is stopped | Fall back to stopped | A crash can't pass for a clean stop |
| After a restart | Agents that were working, waiting or starting resume in their own sessions, Duo first, three at a time, at rest with no nudge; folds and selection are restored from local state (decided 2026-12-01) | Resume everything; resume and send "continue"; leave all stopped | Resuming idle agents wastes resources; a nudge could repeat a half-done tool call; leaving all stopped loses the context the author expects back |
| Needs you and alerts | Waiting, quiet, errored agents and pending approval cards, oldest first; alerts for those and for finished (never Duo) | Agents only | Cards wait on you too |
| Tool rights and identity | Every agent: `list_agents`, `send_message`, `message_status`; Duo only: read, wait, start, stop, assign, propose. Identity is a per-launch secret token | Same tools for all; identity by name | No agent can act as Duo, so there are no delegation chains |
| Approvals | Commit, push, merge, publish and delete wait for you for every agent, through each CLI's own prompts; DuoHive never auto-approves, except its own tools, none of which commits, pushes, merges, publishes or deletes | DuoHive-level approval; trust Duo | One rule for all agents, enforced where the action happens |
| Duo stopping agents | Starting, working or waiting: approval card. Finished, idle or errored: direct. Stopped: refused. Removing a running agent can't be proposed | Always direct; always a card | Stopping live work is your call; tidying idle agents is not worth a card |
| Messages to a stopped agent | Yours start it with the message as its task; an agent's message waits (`queued · stopped`); your answer to a card waits for a stopped Duo and doesn't start it | Always queue; always start | You can wake an agent by talking to it; agents can't start each other |
| The org file | One org per install; new org from template replaces its teams, roles and agents after a confirmation, keeping Duo, the org defaults and a backup; a missing directory invalidates only that agent | Several orgs; reject the whole file | Simple for v1, and one bad path doesn't take the team down |
| Org defaults vs Settings | `org.toml`: org defaults and Duo's name and CLI (Edit org). `settings.toml`: personal only | All in Settings | The shared file carries what the team shares; personal taste stays personal |
| Phases | Phase 1 adds a minimal tree, the forms and a basic `bench`; phase 3 adds approval cards and task to a role; templates in phase 4 | Templates earlier | Each phase is usable; Agent Squad needs task to a role |
| Names | "Give work" is the one term; the Agent Squad role is Generalist, directly under Duo; rename only while stopped with no worktrees | "Quick prompt"; "Squad" | One word per idea; renaming can't orphan sessions or worktrees |
| Merged worktrees | Normal, squash and rebase merges, against `origin`'s default branch (else local); re-checked on finish, after start-up, when the list opens and every 10 minutes | Normal merges only, on start | Squash and rebase merges are common; nothing piles up |
| Benchmark platform | Targets gated on Apple M-series; Linux reported, not blocking. Hook states < 1 s / < 2 s; screen-read states < 2 s | One gate for all platforms | The author's machine is the target; screen reads are honestly slower |
| UX checks | The phase 2 pass plus a pre-launch check of the phase 3–4 screens | One pass only | Later screens get the same scrutiny |
| Org pane shape | One inline tree, team → role → agent, one line per row, folded with `▾` `▸`: a colour per team from a fixed palette of four, a rule in it after each team's name, the agent's state glyph first, then name, time and last reply on one line; a `▌` bar and wash for the selected row, a solid row for the agent typed into; Duo as the first row; no setting (decided 2026-11-29, superseding the boxes of 2026-11-16 to 2026-11-18) | The grouped boxes with a Manager card (shipped in #79, replaced because its frames cost width and height, its selected agent's second line made the rows jump, and the state icon sat far from the name); keeping the classic connector tree beside the new one as a choice; a divider row above each team; the reply on the selected agent only | Fewer lines and no frames keep more agents and more of each line on screen; a state that opens a second line makes the list jump; the colour per team and the fixed palette stand from the earlier decision; one layout is less to build, test and explain than a setting; a rule that carries the team's name costs no extra row |
| Learning from use | Tasks and feature use are recorded locally; a review card (after 20 tasks) starts Duo on a review of the figures; Duo proposes at most 3 changes as ordinary cards with a `Why` (decided 2026-12-15) | A report you act on yourself; changes applied without a card, as Hermes Agent edits its own skills; a separate analyst agent on a schedule | Reuses cards and Duo, so every change is still yours to approve; an agent editing its own instructions can drift; no scheduler and no new network code |
| Usage data | Recorded on this machine only, erasable (decided 2026-12-15) | An opt-in upload to a server | Keeps the private promise; tuning for one user needs only that user's data |
| Session goal | A choice in the agent form makes its own prompt its goal, through each CLI's own `/goal`; saving a changed goal interrupts the turn and replaces it (decided 2026-12-26) | A separate goal field; DuoHive running its own goal loop; sending the goal as an ordinary message; waiting for a pause | One text to keep; the CLIs already check the goal after each turn; you get what you just saved |
| Chat pane | Hidden by default, `c` toggles; Duo is reached by `enter` on its row (decided 2026-12-15) | Keep it shown; remove it | Cards already live in Needs you; the feature counts will show whether the pane earns its space |
| Skipping permission prompts | Never allowed: `--dangerously-skip-permissions` and `--allow-dangerously-skip-permissions` are refused everywhere (decided 2026-10-18) | Allow per agent | Every risky action stays behind the CLI's own prompts and DuoHive's approvals |
| Open prompts | DuoHive types nothing into an agent that has a prompt open, and an agent whose subagent asks for something is waiting on you; both are required for v1 (decided 2027-01-02) | Fix them after v1; for subagents, read the prompt from the screen, or call the agent working until every subagent ends | Otherwise DuoHive could answer a prompt you never saw, or leave one unnoticed; the CLI's own report is quicker and exact, and "finished" keeps its meaning |
| Launch name checks | The trademark, domain and organisation name checks are not part of the launch (decided 2026-10-25) | Run them before launch | The name is the author's personal brand; they would block nothing the author is willing to change |

## Research Summary

**Market context**

- **Session managers** run parallel agents in tmux or a desktop app, mostly with git worktrees: Claude Squad (AGPL, tmux, about 8.4k stars), Conductor (macOS, closed source, paid tiers), Crystal now Nimbalyst (MIT, desktop GUI), Vibe Kanban (Apache-2.0, a web board, community-run since Apr 2026).
  They do parallel tasks well, but their agents are disposable, and coordination goes through the user ([comparison](https://munderdiffl.in/blog/claude-code-orchestration-tools-compared/), [roundup](https://parallelcode.app/blog/multi-agent-coding-tools-2026/)).
- **Built-in teams:** Claude Code Agent Teams (experimental) has a lead coordinating teammates in tmux panes, but it covers Claude only and lasts one run.
  Codex added a desktop app for managing multiple agents and subagents in Feb 2026 ([overview](https://dev.to/bokuwalily/swarming-claude-code-and-codex-in-parallel-running-multiple-agents-at-once-with-tmux-and-git-1fej)).
- **"Hive" agent tools:** [hive](https://github.com/morapelker/hive), an open-source worktree manager for OpenCode, Claude Code and Codex agents;
  [Hive](https://www.hivecode.app/), a Rust desktop app whose "Queen" coordinator hands tasks to fixed agent teams (Architect, Coder, Reviewer, Tester), each in a worktree, the closest concept to DuoHive found;
  [Hive](https://hive-ai.dev/), a command centre with a kanban board.
  None has a user-defined org of standing agents with a manager agent you approve changes from.
- **The gap DuoHive targets:** a **standing, cross-CLI org of agents with a manager agent**, light enough for 100 agents. None of the tools above combines these.
- **A caution:** most comparison articles are written by competing vendors, so their rankings are biased.

**Performance context**

- **The TUI frameworks:** in a benchmark of the same app built three ways, Ratatui and Bubble Tea each used about 0.7 ms of CPU per frame.
  Ratatui had the smallest footprint (about 8 MB RAM, 0.6 MB binary) against Ink's roughly 160 MB.
- **What really costs at scale:** watching every agent's output, not drawing the screen. This is why "Status freshness" and "Idle CPU" are Success Metrics.
