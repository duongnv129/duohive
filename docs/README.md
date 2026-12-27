# DuoHive docs

Using DuoHive rather than building it? Start with the [user guide](guide.md).

| To find out | Read |
|---|---|
| What is done and what is left | [Status board](plans/status.md) |
| What v1.0 contains, and what may come later | [Roadmap](plans/v1-roadmap.md) |
| Which task and test cover a requirement | [Traceability](plans/v1-traceability.md) |
| How to make a release | [Release runbook](release-runbook.md) |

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
| How to use DuoHive, and every key | [User guide](guide.md) | the README, beyond the first few keys |
| What DuoHive is, how to install it, where its files are | [README](../README.md) | the user guide, beyond a line |
| Build status, branch names, task ids, what is done or open | [Plans](#plans) and the [status board](plans/status.md) | any of the three |
| Decision ids (`P2-D6`), spike results, research evidence | Plans, [spike report](plans/spike-report.md) | the prose of the three documents (link to the evidence instead) |

Writing rules:

- **One sentence per line** in paragraphs and bullets. It renders the same and keeps diffs and reviews small.
- **Describe the product as it is,** in the present tense. A feature not built yet carries no version label; one left for a later release is marked *after v1* ([version rules](../AGENTS.md#versions-and-features)).
- **Section numbers are cited** from code and plans (`TD §5.3`, `UI §4.13`). Add sections at the end of their level, and never renumber without fixing every citation (`grep -rn "§5.3" .`).
- **A new feature is edited into all three documents** and gets a plan in `docs/plans/`. It does not get a spec file of its own (see [AGENTS.md](../AGENTS.md)).
- **The README and the user guide change with the code,** by the rules in [AGENTS.md](../AGENTS.md#keep-the-readme-and-the-user-guide-true).

## Plans

A plan holds tasks, tests and their order.
It argues from the three documents and records its decisions with ids; it never holds a feature's specification.
The [status board](plans/status.md#plans) lists every plan.

### State

Every plan starts with two lines:

- **`State:`** where the plan is now. It starts with one of the words below.
- **`History:`** how it got there, in free text. It is a record and is not kept current.

| State | Means |
|---|---|
| Planned | Designed, not started |
| In progress | Being built |
| Built | Finished, not yet in a release |
| Shipped | In a release: `Shipped in <version> (#<pull request>)` |
| Superseded | Replaced by another plan, which it names |

When a plan moves on, change its `State` line and its row on the status board together; CI compares the two.
Tick task checkboxes only while a plan is being built.
After that its `State` line is the truth, and a note at the top says so.

### Writing a plan

- **Detail:** write the next piece of work in full, with tests first. Keep later work to an outline, since it would rest on code that does not exist yet.
- **Format:** follow [phase 2](plans/phase-2-plan.md): header, global constraints, review focus, file structure, decisions, then tasks with checkbox steps.
- **Decisions:** number them per plan (`P2-D1`), and open questions too (`P3-Q1`), each question with a default. A decision holds until a later plan names it and replaces it.
- **Traceability:** every requirement has one owning task in the [matrix](plans/v1-traceability.md). A plan that moves a requirement updates the matrix in the same commit.
- **Conflicts:** a change to a PRD requirement goes to the author first. Wording and status fixes are made in place.
- **Review:** before a phase plan is used, two independent reviewers check it for scope, fidelity to the documents, feasibility and consistency, for up to three rounds. Anything still open goes to the author.

## Research

Notes that inform the documents but specify nothing; an item changes a document only after the author accepts it.

- [DuoHive vs herdr](research/herdr-comparison.md): a comparison and roadmap input.
