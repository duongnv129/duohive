# DuoHive v1 roadmap

What v1.0 contains and the order it is built in.
Progress is on the [status board](status.md); requirements are in the [PRD](../product/prd.md).

## Goal

DuoHive v1.0 is a public, open-source release that one person uses as their only agent tool for 30 days in a row, and that takes a new user from install to three working agents in under 10 minutes.

v1.0 is the only version being planned.
Work once labelled v1.1 is part of it (decided 2026-12-27); the [version rules](../../AGENTS.md#versions-and-features) say how a feature gets a version.

## Phases

| # | Phase | Delivers | Done when |
|---|---|---|---|
| 0 | [Foundations and spikes](phase-0-plan.md) | The workspace, CI, and proof that tmux and both CLIs can do what the design needs | The spike report is written and the technical design matches it |
| 1 | [Org and agents](phase-1-plan.md) | Define an org, start and stop agents, see their live status | The author's daily agents run in DuoHive with correct status |
| 2 | [One screen](phase-2-plan.md) | Watch, type to and give work to agents, with alerts and worktrees | A day's work needs no `tmux attach` |
| 3 | [Duo and messaging](phase-3-plan.md) | Duo, the manager agent: chat, messages, approval cards, tasks to a role | A "what's blocked, then fix it" round trip happens entirely in chat |
| 4 | [Scale and polish](phase-4-plan.md) | 100 agents, first-run setup and templates, every action by key and by mouse | Every benchmark target in the PRD passes on Apple M-series |
| 5 | [Open-source launch](phase-5-plan.md) | Release through GitHub, Homebrew and crates.io, with a finished README | The goal above is met |

Each phase builds on the one before it.

## Features added to v1

Agreed after the phases were set. Each is a *Should* in the PRD.

| Feature | What you get | Design | Plan |
|---|---|---|---|
| Resume an old session | A stopped agent continues a past session, including one started outside DuoHive | [TD §5.6](../design/technical-design.md#56-resume-an-old-session) | [resume](resume-plan.md) |
| Pick up where you left off | Agents that were busy come back in their own sessions after a restart | [TD §5.7](../design/technical-design.md#57-pick-up-after-a-restart) | [restart-resume](restart-resume-plan.md) |
| Learn from your own use | Duo reads how your agents' tasks ended and proposes changes you approve | [TD §5.8](../design/technical-design.md#58-learn-from-use) | [learn-from-use](learn-from-use-plan.md) |
| Session goal | An agent works toward its prompt, turn after turn, until it is met | [TD §5.9](../design/technical-design.md#59-session-goal) | [session-goal](session-goal-plan.md) |

Two fixes the author added on 2027-01-02 must also ship in v1.0: DuoHive never types into an open prompt, and a subagent's prompt shows its agent as waiting ([open-prompts](open-prompts-plan.md)).

Smaller screen improvements have plans too; the [status board](status.md#plans) lists them all.

## After v1

Candidates, not agreed and in no order. The author picks from them once v1.0 is published.

| Candidate | Source |
|---|---|
| Codex as a third CLI | PRD *What We're NOT Building* |
| Clicking a macOS alert selects the agent | [Phase 2](phase-2-plan.md), P2-D18 |
| Duo chat pane, and starting Duo when DuoHive opens | [#92](https://github.com/duongnv129/duohive/issues/92) |
| CPU and memory use per agent | [#93](https://github.com/duongnv129/duohive/issues/93) |
| Six ideas from a comparison with other tools, such as scheduled work and usage limits | [#94](https://github.com/duongnv129/duohive/issues/94) |
| Signed and notarised macOS binaries | [Phase 5](phase-5-plan.md), P5-D9 |
