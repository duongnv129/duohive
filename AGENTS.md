# Guidance for coding agents

DuoHive is a Rust/Ratatui terminal app that manages standing AI coding agents as an org chart.

## Read order

1. `docs/README.md`, then the doc it points to for your task.
2. The task in the current phase's plan in `docs/plans/` (see the roadmap) and its Global Constraints section. Phase 0's [Global Constraints](docs/plans/phase-0-plan.md#global-constraints) apply to every phase.

## Where features are specified

- Every feature and behaviour change lives in the three living documents, edited in place: the PRD (what), the UI/UX spec (how it looks and behaves) and the technical design (how it is built). Update them in the same change as the code.
- Do not write a separate spec or design document for a feature or a change (no `docs/superpowers/specs/`, no per-feature design files). Brainstorming and design conversations end in edits to those three documents.
- A file in `docs/plans/` is only an implementation plan: tasks, tests and order. It argues from the three documents and records decisions that supersede older ones (with an id), and it never holds the feature's specification.

## Keep the README and the user guide true

They are what users read, so a change users can see is not finished until both are right.

| When a change | Update |
|---|---|
| Adds, changes or removes something a user sees or does: a feature, a key, a default, a form, a state or a message | [docs/guide.md](docs/guide.md), in the section for that task, and its key table |
| Changes what DuoHive is or promises, or how to install it: a headline feature, a platform, a requirement, a command, a file location, what is recorded or sent | [README.md](README.md) |
| Changes the main screen | The drawing in the README |

- **Same commit as the code.** Never leave it for the release or for a later docs change.
- **Search before you finish.** Look in both files for the old key, name, default and wording (`git grep`), and fix or delete every stale sentence. A new feature often makes an old sentence wrong elsewhere.
- **Check the app, not memory.** Take keys, labels and defaults from the code, a snapshot or `duohive --help`.
- **The README sells, the guide explains.** The README names a feature in one or two lines and links to the guide. The full key table is only in the guide.
- **Write for users.** No task ids, decision ids, section numbers or crate names in the guide. Say what to do and what happens.
- **Nothing to change is an answer.** For a refactor, a test or a CI change, leave both files alone. In a pull request, say which of the two you updated, or why neither needed it.

## Keep `docs/` clean and light

Every change to `docs/` must leave the folder as clean and light as the best version of it. These docs are meant to last, so do not let a change make them heavier. The full rules are in [docs/README.md](docs/README.md); the short form:

- **Edit in place, do not append.** Change or delete the sentence a change makes stale, in the same edit. Do not add an "Update:" note or a second copy of a fact.
- **One owner per fact.** State it once, in the document that owns it, and link to it from elsewhere. The PRD, the UI/UX spec and the technical design hold no build status, branch names, PR numbers or decision ids; those live in the plans and `docs/plans/status.md`.
- **Keep it readable.** One sentence per line, no new walls of text, no long table cells. Section numbers are cited from code and plans: add sections at the end of their level and never renumber.
- **Keep the tracking current.** A plan starts with a `State` line, and `docs/plans/status.md` has a row for every plan. Update both with the work; CI compares them.
- **No new files by default.** Look in `docs/README.md` first. A new document is linked from it, and a feature never gets a spec file of its own.
- **Check before committing.** Every relative link and anchor must resolve (the CI `docs` job checks them), and `make check` passes.

## Versions and features

- **One version at a time.** The version being built is v1.0, and `docs/plans/v1-roadmap.md` is the only roadmap. Do not open a roadmap, a plan group or a label for a later version (`v1.1`, `v2`) until the current stable version is published.
- **Every agreed feature belongs to one version.** A feature the author agrees to goes into the current roadmap: in its phase, or in *Features added to v1* with a link to its plan. It is not agreed until the author says so.
- **Everything else is a candidate.** Ideas and deferred work go in the roadmap's *After v1* table, with their source and no version number.
- **Only the author moves a feature** into a version, or out of it. Record the move and its date in the PRD's Decisions Log, and update the roadmap, `status.md` and `v1-traceability.md` in the same change.
- **Pre-releases are steps, not versions.** `0.1.0-alpha.N` has no roadmap. What shipped in it is recorded in `CHANGELOG.md`, in the plan's `State` line and in `status.md`.
- **No version labels in the specifications or the code.** Headings, prose and comments describe the product as it is; only work that is not planned for the current version is marked *after v1*.
- **When a stable version is published,** the author picks the next version's features from the candidates. Only then does it get a roadmap, and the published one is closed with its date.

## The gate

`make check` (format check, clippy, tests, `cargo deny`, `typos`) must pass before every commit. CI runs the same commands.

## Constraints

- Toolchain 1.99.0, edition 2024, licence Apache-2.0.
- No `unwrap`/`expect` outside tests; no `unsafe`, except `crates/duohive/src/bench/measure.rs` (`getrusage`, `getloadavg`), each block under `#[expect(unsafe_code, reason = "…")]`.
- Single instance is per data directory (`run.lock`); two instances with different `XDG_DATA_HOME` still share the `tmux -L duohive` server.
- `duohive-core` does no I/O.
- Ratatui and crossterm are pinned with `=`.
- No `std::env::set_var` in tests; tmux tests use a throwaway socket, never `duohive`.
- Never modify the user's global CLI configuration.
- Supported CLIs: Claude Code and OpenCode only.
- Test first, except for infrastructure tasks.
- Errors use `thiserror` in each crate and reach the user as events shown on rows (TD §8).
- Logs go through `tracing` to `~/.local/share/duohive/logs`, never to the terminal.
- Data is read and written only through the `Store` port. Migrations are append-only.
- TUI frames and launch commands are tested with `insta` snapshots.
- Types use the specs' terms (`Agent`, `Role`, `Team`, `GiveWork`, `ApprovalCard`).

## Dependency rule (TD section 3.4)

`duohive-core` depends on no `duohive-*` crate. `duohive-tmux`, `duohive-cli`, `duohive-store`, `duohive-tui` and `duohive-mcp` depend only on `duohive-core`. Only `duohive` depends on all of them.

## Commits

Conventional commits (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `ci:`, `refactor:`, `perf:`). Never add a `Co-Authored-By` line. Never push.
