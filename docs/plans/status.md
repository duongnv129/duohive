# Status board

Where v1.0 stands, as of 2027-01-02.
The [roadmap](v1-roadmap.md) says what v1.0 contains; this page says what is done and what is left.

| | |
|---|---|
| Building | **v1.0** |
| Phases | 0 to 3 shipped · 4 built, waiting for approval · 5 in progress |
| Features added to v1 | All shipped in pre-releases |
| Left before v1.0 | [13 items](#blocks-v10) |

## Blocks v1.0

In the order they can be done. *Author* needs a person: a decision, an account or real users.

| ID | What is needed | Who | Details |
|---|---|---|---|
| B1 | Approve the defaults, the starter prompts and the benchmark profile | Author | [Phase 4](phase-4-plan.md), P4-Q1, P4-Q2 |
| B2 | Decide three open points: OpenCode's effort list, status freshness at 10 agents, first frame at 10 agents | Author | [Phase 4](phase-4-plan.md), P4-Q7 to P4-Q9 |
| B3 | Confirm the launch defaults | Author | [Phase 5](phase-5-plan.md#author-decisions-defaults-for-the-author-to-confirm), P5-D1 to P5-D11, P5-Q2 to P5-Q6 |
| B4 | Run the three hand checks H1 to H3 | Author | [Below](#hand-checks) |
| B5 | Write the phase 4 sign-off | Agent | After B1 and B2; Task 4.10 step 4 |
| B6 | Set up publishing: the Homebrew tap, two secrets and the `release` environment | Author | [Runbook](../release-runbook.md#one-time-setup-the-author) |
| B7 | Make CI refuse a release candidate or stable tag without a passing benchmark file | Agent | `scripts/check-release-version.sh` exists, but no workflow runs it; P5-D1 |
| B12 | Never type into an open prompt | Agent | [Open prompts](open-prompts-plan.md), Task 1 |
| B13 | Show a subagent's prompt as waiting | Agent | After B12; [open prompts](open-prompts-plan.md), Task 2 |
| B8 | Publish a release candidate to crates.io and Homebrew | Author | After B1 to B7, B12 and B13; Task 5.3b |
| B9 | Time three first-time users installing from the README: under 10 minutes each | Author | After B8; Task 5.6 |
| B10 | Add a screenshot or recording to the README | Author | Task 5.4 |
| B11 | Tag v1.0.0 and announce it | Author | After every item above; Task 5.8 |

After the tag come 30 days of daily use (Task 5.7) and the close-out of phase 5 (Task 5.9).

## Hand checks

Checks on real Claude Code and OpenCode agents, which automated tests cannot do.
All are open and need the author.

**These block v1.0**, because a fault could lose work in a real session.

| ID | Check | Steps |
|---|---|---|
| H1 | Resume an old session | [spike report R4](spike-report.md#r4-hand-check-author) |
| H2 | Pick up after a restart | [restart-resume](restart-resume-plan.md), RR.10 step 2 |
| H3 | Session goals | [session-goal](session-goal-plan.md), SG.10 step 5 |

**These are worth confirming** and do not block v1.0.

| ID | Check | Steps |
|---|---|---|
| C1 | Click to type | [click-to-type](click-to-type-plan.md), CT.6 step 2 |
| C2 | Approval card dialog | [card-dialog](card-dialog-plan.md), CDL.4 |
| C3 | Folder suggestions | [dir-suggest](dir-suggest-plan.md), DSP.7 |
| C4 | Click to select | [org-click-select](org-click-select-plan.md), OCS.4 |
| C5 | Org tree, and its 100-agent benchmark | [org-tree](org-tree-plan.md), OIT.8 |
| C6 | `enter` starts or resumes | [enter-start](enter-start-plan.md), ESR.5 step 4 |
| C7 | Team colours in every theme | [team-colours](team-colours-plan.md), TC.4 |
| C8 | Start picker height | [picker-height](picker-height-plan.md), Task 2 step 3 |
| C9 | Learn from use, and the benchmark with recording on | [learn-from-use](learn-from-use-plan.md), LU.11 steps 1 and 2 |
| C10 | Prompt editor | [prompt-editor](prompt-editor-plan.md), PE.13 step 2 |
| C11 | Wide forms | [wide-forms](wide-forms-plan.md), Task 3 step 3 |

## Smaller decisions and follow-ups

None of these blocks v1.0.

| ID | What | Who |
|---|---|---|
| D1 | Confirm how the resume picker behaves in five cases ([open items](resume-plan.md#open-items) b, c, e, g, h) | Author |
| D2 | Keep or remove `dist-workspace.toml`, which no workflow uses | Author |
| D3 | Require more CI jobs before a merge: `docs`, `workflows`, `package` and `install from source` | Author |
| D4 | Re-run the two Mac checks of [0.1.0-alpha.9](../release-runbook.md#known-gaps-in-past-releases), which got no result | Author |
| D5 | Watch `plugin_replays_recorded_events`, a test that failed once under load | Agent |

## Plans

Every plan, in the order it was built.
The state words are defined in the [docs guide](../README.md#plans), and CI fails if a row disagrees with its plan.
*Open* lists the items above that belong to the plan.

| Plan | Delivers | State | Release | Open |
|---|---|---|---|---|
| [phase-0](phase-0-plan.md) | Foundations and spikes | Shipped | 0.1.0-alpha.1 | – |
| [phase-1](phase-1-plan.md) | Org and agents | Shipped | 0.1.0-alpha.1 | – |
| [phase-2](phase-2-plan.md) | One screen | Shipped | 0.1.0-alpha.1 | – |
| [phase-3](phase-3-plan.md) | Duo and messaging | Shipped | 0.1.0-alpha.1 | – |
| [phase-4](phase-4-plan.md) | Scale and polish | Built | – | B1, B2, B5 |
| [phase-5](phase-5-plan.md) | Open-source launch | In progress | – | B3, B6 to B11 |
| [resume](resume-plan.md) | Resume an old session | Shipped | 0.1.0-alpha.3 (#59) | H1, D1 |
| [click-to-type](click-to-type-plan.md) | Click in the agent pane to type | Shipped | 0.1.0-alpha.3 (#63) | C1 |
| [card-dialog](card-dialog-plan.md) | Approval cards in a centred dialog | Shipped | 0.1.0-alpha.4 (#67) | C2 |
| [dir-suggest](dir-suggest-plan.md) | Folder suggestions in directory fields | Shipped | 0.1.0-alpha.6 (#69) | C3 |
| [org-click-select](org-click-select-plan.md) | A click on a row only selects it | Shipped | 0.1.0-alpha.6 (#72) | C4 |
| [org-tree](org-tree-plan.md) | The org pane as one inline tree | Shipped | 0.1.0-alpha.6 (#81) | C5 |
| [restart-resume](restart-resume-plan.md) | Pick up where you left off | Shipped | 0.1.0-alpha.7 (#85) | H2 |
| [enter-start](enter-start-plan.md) | `enter` starts or resumes a stopped agent | Shipped | 0.1.0-alpha.7 (#87) | C6 |
| [team-colours](team-colours-plan.md) | Eight team colours | Shipped | 0.1.0-alpha.8 (#89) | C7 |
| [picker-height](picker-height-plan.md) | A shorter Start picker, with New session pinned | Shipped | 0.1.0-alpha.8 (#90) | C8 |
| [learn-from-use](learn-from-use-plan.md) | Learn from your own use; chat hidden by default | Shipped | 0.1.0-alpha.8 (#98) | C9 |
| [prompt-editor](prompt-editor-plan.md) | One text editor for prompts and tasks | Shipped | 0.1.0-alpha.9 (#102) | C10 |
| [session-goal](session-goal-plan.md) | An agent's prompt as its session goal | Shipped | 0.1.0-alpha.10 (#104) | H3 |
| [wide-forms](wide-forms-plan.md) | Forms as wide as the window allows, up to 120 columns | Built | – | C11 |
| [drag-select](drag-select-plan.md) | Select and copy text past the edge of the agent pane | In progress | – | – |
| [open-prompts](open-prompts-plan.md) | Never type into an open prompt; show a subagent's prompt as waiting | In progress | – | B12, B13 |

## Records

Kept for their history; nothing here is waiting on work.

| Record | What it holds | State |
|---|---|---|
| [card-dock](card-dock-plan.md) | Docked approval cards, replaced by [card-dialog](card-dialog-plan.md) | Superseded |
| [org-boxes](org-boxes-plan.md) | The org pane as boxes, replaced by [org-tree](org-tree-plan.md) | Superseded |
| [Spike report](spike-report.md) | What was measured about tmux, Claude Code and OpenCode before building | – |
| [Benchmark results](bench-results.md) | Every recorded benchmark run | – |
| [Friction log](friction-log.md) | Problems found in daily use during phase 2 | – |
| [Pre-launch UX check](ux-check-prelaunch.md) | Every screen checked against the UX principles | – |
| [Name checks](name-checks.md) | Whether the name DuoHive was free | – |
