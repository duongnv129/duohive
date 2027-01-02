# Open prompts — Implementation Plan

**State:** In progress

**History:** Plan, 2027-01-02.
While checking [drag-select](drag-select-plan.md) on OpenCode 2.7.0, an agent whose subagent was asking for permission was shown as finished.
The author decided the same day that both tasks below block v1.0.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** DuoHive never types into an open prompt, and an agent whose subagent asks for something shows as waiting.

**Architecture:** Task 1 makes the delivery path read the screen before its first key, whatever state the agent is shown in.
Task 2 makes the state right: the OpenCode plugin reports its subagents' requests, and the status engine can move from finished or idle to waiting.

**Tech Stack:** Rust 1.99.0, tmux control mode, the OpenCode plugin in plain JS.

**Spec:** [PRD *Approvals stay with you*](../product/prd.md) · [TD §4.2, §5.2, §5.5, §5.9, §6.3](../design/technical-design.md).
Each task updates the technical design in the same change as its code.

## Why it fails today

- **The state is wrong.** The plugin drops every event of a session that has a `parentID`, and `transition` has no move from finished or idle to waiting.
- **A finished agent is free,** so Give work, messages and Duo can all type into it.
- **The delivery trusts the state.** At rest, `type_next_turn` and `type_goal` send the keys before a paste (`Escape` for OpenCode), paste, then send `Enter`.
  They pass `dialog_check`, which knows the update dialog but not a permission prompt or a question form.
- **The check that knows prompts is used in one case only:** `question_check` guards a goal typed into a working agent, and there the interrupt's `Escape` goes out before the screen is read.

So DuoHive declines the prompt with its `Escape`, as reproduced on OpenCode (*Evidence*), and its `Enter` could approve one.

## Approaches for Task 2

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | The plugin reports subagents' requests and counts the open ones | Exact and quick; needs a new move in the status engine |
| B | Read the prompt from the screen | Slower, and the state is a guess (`~`) |
| C | Keep the agent working until every subagent ends | Changes what "finished" means |

## Global Constraints

[AGENTS.md](../../AGENTS.md) and [Phase 0's](phase-0-plan.md#global-constraints): `make check` before every commit; test first; no `unwrap`/`expect` outside tests; conventional commits; never push.

- DuoHive never answers a prompt: no key, paste or click of its own reaches one.
- No new dependency, permission or stored data.
- Real-CLI checks use a throwaway tmux socket and data directory, never `duohive`, and a command that is harmless if it runs.

## Review Focus

Each has a test or a check in the task named.

- A prompt that opens between the first read and `Enter`: no `Enter`, and no `Escape` either (Task 1).
- A message held back by a prompt: it goes in once after the answer, and is not tried over and over while the prompt is open (Task 1).
- A goal replaced while a prompt DuoHive has not heard of is open: the interrupt is not sent (Task 1).
- Text in an ordinary reply that looks like a prompt: the delivery still goes in (Task 1).
- The main turn ends while a subagent's request is open: still waiting, with the main turn's reply kept (Task 2).
- A screen read at rest while a subagent's request is open: it must not end the wait or raise a second "finished" alert (Task 2).

## Decisions

- **OPR-D1 (author, 2027-01-02):** both tasks block v1.0, Task 1 first.
- **OPR-D2:** Task 1 does not rely on Task 2. The screen is read before the first key even when the state says the agent is free, since a state can be late or wrong.
- **OPR-D3:** an open prompt and the update dialog are told apart. The dialog is still closed with `Escape`; a prompt gets nothing.
- **OPR-D4 (author, 2027-01-02):** approach A for Task 2.

- **OPR-D5 (author, 2027-01-02; answers OPR-Q1):** when the agent's screen shows an open prompt, stopping it closes the window without sending any key. Otherwise stop works as before.
- **OPR-D6 (author, 2027-01-02; answers OPR-Q2):** agents' messages that meet an open prompt stay queued, the one that met it included, and go in after the prompt is answered.
  The user's own chat message that meets one goes back to the chat input when nothing else is waiting for the agent.
  When other messages are already waiting, it waits its turn and goes in after the answer (narrowed by the author the same day).
- **OPR-D7 (author, 2027-01-02; answers OPR-Q3):** a card's answer and a review request both stay queued while Duo has a prompt open, and go in after it is answered.
  DuoHive sends them to Duo in the user's name, but the user did not type them in the chat, and Duo would otherwise never hear them.

## Security and business risk

- **Task 1 closes a safety gap:** DuoHive answers a permission prompt for the user (so far only by declining), against the PRD's promise that approvals stay with the user.
  What remains is the time between the last read and `Enter`, one tmux round trip.
- **Task 1 could refuse good work** if an ordinary screen is taken for a prompt. The task is then offered again, and messages stay queued or return to the input, so nothing is lost.
- **Stopping at a prompt skips the CLI's own quit** (OPR-D5), as it already does for an agent shown as waiting.
- **Task 2 could leave an agent stuck in waiting, or repeat alerts.** Its acceptance 3 to 5 cover both.

## Order

Task 2 starts after Task 1 is merged: both edit the status and delivery code and the technical design.
Each has its own branch and its own QA.

## Tasks

### Task 1: Never type into an open prompt

**User problem:** DuoHive declines a prompt the user has not seen, could approve one, and loses the task's text.

**Scope:** the delivery path, stopping an agent, and their tests. **Out of scope:** how the state is worked out (Task 2).

**Files:**
- Modify: `crates/duohive-core/src/{adapter,ports,testkit}.rs`, `crates/duohive-core/src/engine/{lifecycle,goal,inbox}.rs`
- Modify: `crates/duohive-tmux/src/runtime.rs`
- Modify: `crates/duohive-cli/src/{claude,opencode}.rs`
- Modify: `docs/design/technical-design.md` (§4.2, §5.5, §5.9, §6.3), `CHANGELOG.md`, and `docs/guide.md` where a user sees the change
- Test: `crates/duohive-tmux/tests/runtime.rs`, `crates/duohive-cli/tests/question_check.rs`, `engine/lifecycle/{delivery_tests,stop_tests}.rs`, `engine/goal/tests.rs`, `engine/inbox/tests.rs`

**Every path that types into an agent:**

| Path | Sent today | Wanted with a prompt open |
|---|---|---|
| Give work, and a task to a role | `Escape` (OpenCode), paste, `Enter` | Nothing; not taken |
| A message from Duo or another agent | The same | Nothing; it stays queued, with those behind it, and goes in after the answer (OPR-D6) |
| Your own chat message, with nothing else waiting | The same | Nothing; its text goes back to the chat input (OPR-D6) |
| Your own chat message, behind others that wait | The same | Nothing; it waits its turn, and goes in after the answer (OPR-D6) |
| A card's answer or a review request, to Duo | The same | Nothing; it stays queued, and goes in after the answer (OPR-D7) |
| A goal set or cleared at rest | The same | Nothing; the goal stays pending |
| A goal replaced during a turn | Interrupt, then paste and `Enter` | Nothing, the interrupt included; the goal goes in after the answer |
| Stop | `Escape`, the quit keys | Nothing; the window is closed (OPR-D5) |
| Your own typing, clicks and wheel | What you do | Unchanged |

- [ ] **Step 1: Reproduce it** in the built app with OpenCode 2.7.0: a subagent asks for permission after the main turn has ended, and the agent shows as finished. Give it work, send it a chat message, and have Duo give it work, each on a fresh prompt.
  Do the same in Claude Code. Write under *Evidence* whether the prompt was declined, approved or left open. Done for OpenCode.
- [ ] **Step 2: Record screens** as fixtures for both CLIs: a permission prompt, the same from a subagent, a question form (for OpenCode also one with several questions, and its own-answer box), and a reply that quotes a prompt's words.
- [ ] **Step 3: Failing tests.**
  - Runtime: `an_open_prompt_gets_no_keys` (no `Escape`, paste or `Enter`, then `PasteFailed`); `a_prompt_opening_during_the_paste_gets_no_keys` (nothing after the paste); `an_open_prompt_stops_the_interrupt` (also when it opens between OpenCode's two presses). `stopping_at_an_open_prompt_sends_no_keys` (the window is closed); `stopping_without_a_prompt_sends_the_quit_keys`. The update-dialog tests pass untouched.
  - Adapters: each recorded prompt is seen as one, for both CLIs; a turn, a screen at rest, the update dialog and the quoting reply are not.
  - Engine: Give work, a message and a goal each pass the prompt check at rest; a task held back gives `GiveWorkNotTaken` with its text, and a goal stays pending.
  - Messages: `an_agents_message_at_a_prompt_stays_queued`, with those behind it and in order; `a_held_message_goes_in_once_after_the_answer`, also when the agent was shown as finished all along; `a_held_message_is_not_retried_while_the_prompt_is_open`; `your_message_alone_at_a_prompt_returns_to_the_input` (`MessageDropped` with its text); `your_message_behind_waiting_ones_waits_its_turn` (it is not dropped, and goes in once after them); `a_card_answer_at_a_prompt_stays_queued` and `a_review_request_at_a_prompt_stays_queued` (OPR-D7).
- [ ] **Step 4: Run them.** `cargo test -p duohive-core -p duohive-tmux -p duohive-cli` · Expected: FAIL.
- [ ] **Step 5: Implement.** Read the screen before the first key, before each press of an interrupt, before a stop's keys, and again before `Enter`. The reason shown is `<agent> has a question open`. Run step 4 again · Expected: PASS.
- [ ] **Step 6: Repeat step 1** on the new build · Expected: the prompt stays open and nothing ran, every time. Add the results to *Evidence*.
- [ ] **Step 7: Docs and gate.** Update the technical design and the changelog (*Fixed*). Run `make check` · Expected: PASS. Ask the author before committing `fix: never type into an open prompt`.

**Acceptance (QA), in OpenCode 2.7.0 and in Claude Code:**
1. With a prompt open and the agent wrongly shown as finished, work given by key, by chat message and by Duo leaves the prompt open and runs nothing.
2. A task is reported as not taken and can be given again without retyping. Your chat message, with nothing else waiting for the agent, is back in the chat input.
3. Messages from agents, several in a row, and a card's answer and a review request to Duo, stay queued while the prompt is open, and each goes in once, in order, after it is answered. Your chat message sent while they wait goes in after them.
4. Stopping the agent with a prompt open closes its window, and the command that was asked about did not run. With no prompt open, stop works as before.
5. The same with a question form open.
6. With no prompt open, tasks and messages deliver as before, and OpenCode's update dialog is still closed without updating.
7. Every row of the table above has been checked.

### Task 2: Show a subagent's prompt as waiting

**User problem:** an agent shows as finished while its subagent waits for an answer, so nobody is told and the work stalls.
Duo is also told a task was typed in when it was held back.

**Scope:** the OpenCode plugin, the status engine, the screen rules for a prompt, what Duo is told about a held-back task, and their tests.
**Out of scope:** showing or naming subagents, OpenCode's other session tabs, and drag-select.

An outline: write its steps in full once Task 1 is merged.

**Files:** `crates/duohive-cli/src/assets/opencode-plugin/index.js`, `crates/duohive-cli/src/{opencode,claude}.rs`, `crates/duohive-core/src/{adapter,status,tool,duo}.rs`, `crates/duohive-core/src/engine/{signals,alerts,usage_record,lifecycle,assign,tools}.rs`, `crates/duohive-mcp/src/tools.rs`, and their tests; `docs/design/technical-design.md` (§4.2, §5.2, §6.2), `CHANGELOG.md`, and `docs/guide.md` if needed.

- The plugin keeps the open requests of subagent sessions, permissions and forms, by id. A reply of any kind, or the end of that subagent's session, closes them.
- It reports the first one opened and the last one closed. A subagent's text and turn end are still ignored.
- The engine moves finished and idle to waiting, remembers where the agent was, and returns it there, or to working if the main turn is running. The return is not a new turn end: no alert, no second task in the usage record.
- While a subagent's request is open, neither the main turn's end nor a screen read at rest ends the wait.
- The events a cancelled form or a deleted subagent session sends are not known: record them on OpenCode 2.7.0 first.
- Claude Code's `PermissionRequest` also arrives when the agent is at rest, and the engine drops it there. Check the same case, and fix it here if it fails.
- **Duo is told when a task is held back.** `start_agent` and `assign_to_role` answer `typed_in` before the screen is read, so a task that then meets a prompt looks delivered. Whether they answer later or Duo gets a follow-up is settled when the steps are written.
- **The screen rules for an agent's state know every prompt.** They do not recognise Claude Code 2.1.358's prompts, which only its hook reports, and they miss OpenCode's form with several questions and its own-answer box. Use the screens recorded in Task 1.

**Acceptance (QA), on real OpenCode 2.7.0:**
1. The main turn has ended and a subagent asks: the agent is waiting, in Needs you with the request as its excerpt, with one alert, within 2 s.
2. The same while the main turn runs, and for a subagent's question form.
3. After Allow or Reject the agent leaves waiting within 2 s and returns to the right state, with no second "finished" alert.
4. With two requests open and one answered, it is still waiting until the second is answered.
5. A subagent that ends with a request open does not leave the agent stuck in waiting.
6. While it waits, Duo and Give work do not treat it as free.
7. A subagent's reply never replaces the agent's last reply, and its turn end never marks the agent finished.
8. The same case is checked in Claude Code, and fixed here if it fails.
9. When Duo gives work with `start_agent` or `assign_to_role` and a prompt holds it back, Duo is told it was not taken, and why.
10. On the recorded screens, Claude Code 2.1.358's prompts and OpenCode's form with several questions and its own-answer box all read as waiting.

## Evidence

Task 1, step 1, reported by Backend on 2027-01-02: on OpenCode 2.7.0 a delivery declined the open prompt in 8 of 8 runs and never approved it, and the task's text was lost.
Still to record: the same in Claude Code, and step 6.
