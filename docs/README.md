# DuoHive docs

Using DuoHive rather than building it? Start with the [user guide](guide.md).

**Where we are:** [plans/status.md](plans/status.md) is the one place for build status: every phase, what is done, what CI verifies and what remains. The [roadmap](plans/v1-roadmap.md) gives the order of work.

## The three living documents

Each is edited in place, in the same change as the code. Read them in this order.

| Doc | Answers | Path |
|---|---|---|
| Product requirements | What DuoHive is, who it is for, what it must do, and why | [product/prd.md](product/prd.md) |
| UI/UX spec | What every screen looks like and how it behaves | [ux/ui-spec.md](ux/ui-spec.md) |
| Technical design | How it is built | [design/technical-design.md](design/technical-design.md) |

When they disagree, the PRD decides *what*, the UI/UX spec decides *how it looks and behaves*, and the technical design decides *how it is built*.

## Where each kind of fact lives

State a fact once, in the document that owns it. Elsewhere, link to it; do not restate it.

| Kind of fact | Owner | Never put it in |
|---|---|---|
| Who it is for, scope, release phases, product decisions and their reasons | PRD | the other two |
| Screens, copy, keys, colours, states as the user sees them, errors as shown | UI/UX spec | the PRD, the design |
| Architecture, data model, protocols, CLI adapters, error handling, tests, benchmarks, release | Technical design | the PRD, the UI/UX spec |
| Build status, branch names, task ids, what is done or open | [Plans](#plans) and [status.md](plans/status.md) | any of the three |
| Decision ids (`P2-D6`), spike results, research evidence | Plans, [spike report](plans/spike-report.md) | the prose of the three documents (link to the evidence instead) |

Writing rules:

- **One sentence per line** in paragraphs and bullets. It renders the same and keeps diffs and reviews small.
- **Describe the product as it is,** in the present tense. A feature not built yet carries no version label; one left for a later release is marked *after v1* ([version rules](../AGENTS.md#versions-and-features)).
- **Section numbers are cited** from code and plans (`TD §5.3`, `UI §4.13`). Add sections at the end of their level, and never renumber without fixing every citation (`grep -rn "§5.3" .`).
- **A new feature is edited into all three documents** and gets a plan in `docs/plans/`. It does not get a spec file of its own (see [AGENTS.md](../AGENTS.md)).

## Plans

A plan is tasks, tests and order.
It argues from the three documents and records decisions with an id.
It never holds a feature's specification.

Every plan starts with two lines:

- **`State:`** where the plan is now, in one of five words: *Planned*, *In progress*, *Built*, *Shipped* (name the release and the PR) or *Superseded* (name the plan that replaces it).
- **`History:`** how the plan got there, in free text. It is a record and is not kept current.

[status.md](plans/status.md) lists every plan with its state and the open items for the author.
Update the plan's `State` line and that table in the same change that moves the plan on.
Task checkboxes are kept only while a plan is being built; after it ships, its `State` line is the truth.

| Plan | What it covers |
|---|---|
| [v1 roadmap](plans/v1-roadmap.md) | The order of work for v1, the features added to it, and the candidates for after it |
| [Traceability](plans/v1-traceability.md) | Each requirement, and the task and test that cover it |
| Phases [0](plans/phase-0-plan.md) · [1](plans/phase-1-plan.md) · [2](plans/phase-2-plan.md) · [3](plans/phase-3-plan.md) | Foundations, org and agents, one screen, Duo and messaging |
| Phases [4](plans/phase-4-plan.md) · [5](plans/phase-5-plan.md) | Scale and polish; open-source launch |
| [Click to type](plans/click-to-type-plan.md) · [Directory suggestions](plans/dir-suggest-plan.md) · [Org tree](plans/org-tree-plan.md) · [Card dialog](plans/card-dialog-plan.md) · [Click to select](plans/org-click-select-plan.md) | Features built after phase 3 |
| [Org boxes](plans/org-boxes-plan.md) · [Docked cards](plans/card-dock-plan.md) | Superseded |
| [Resume plan](plans/resume-plan.md) | Resume an old session |
| [Restart resume plan](plans/restart-resume-plan.md) | Pick up where you left off |
| [Enter start plan](plans/enter-start-plan.md) | `enter` starts or resumes a stopped agent |
| [Prompt editor plan](plans/prompt-editor-plan.md) | A shared text editor for prompts and tasks, and the `shift+enter` new-line key |
| [Session goal plan](plans/session-goal-plan.md) | An agent's own prompt as its session goal |
| [Learn from use plan](plans/learn-from-use-plan.md) | Record tasks and feature use locally, a review card, the chat hidden by default |

## Research

Notes that inform the documents but specify nothing; an item changes a document only after the author accepts it.

- [DuoHive vs herdr](research/herdr-comparison.md): a comparison and roadmap input.
