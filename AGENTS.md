# Guidance for coding agents

DuoHive is a Rust/Ratatui terminal app that manages standing AI coding agents as an org chart.

## Read order

1. `docs/README.md`, then the doc it points to for your task.
2. The task in the current phase's plan in `docs/plans/` (see the roadmap) and its Global Constraints section. Phase 0's [Global Constraints](docs/plans/phase-0-plan.md#global-constraints) apply to every phase.

## Where features are specified

- Every feature and behaviour change lives in the three living documents, edited in place: the PRD (what), the UI/UX spec (how it looks and behaves) and the technical design (how it is built). Update them in the same change as the code.
- Do not write a separate spec or design document for a feature or a change (no `docs/superpowers/specs/`, no per-feature design files). Brainstorming and design conversations end in edits to those three documents.
- A file in `docs/plans/` is only an implementation plan: tasks, tests and order. It argues from the three documents and records decisions that supersede older ones (with an id), and it never holds the feature's specification.

## Keep `docs/` clean and light

Every change to `docs/` must leave the folder as clean and light as the best version of it. These docs are meant to last, so do not let a change make them heavier. The full rules are in [docs/README.md](docs/README.md); the short form:

- **Edit in place, do not append.** Change or delete the sentence a change makes stale, in the same edit. Do not add an "Update:" note or a second copy of a fact.
- **One owner per fact.** State it once, in the document that owns it, and link to it from elsewhere. The PRD, the UI/UX spec and the technical design hold no build status, branch names, PR numbers or decision ids; those live in the plans and `docs/plans/status.md`.
- **Keep it readable.** One sentence per line, no new walls of text, no long table cells. Section numbers are cited from code and plans: add sections at the end of their level and never renumber.
- **Keep the tracking current.** A plan starts with a `State` line, and `docs/plans/status.md` lists every plan, grouped by version. Update both with the work.
- **No new files by default.** Look in `docs/README.md` first. A new document is linked from it, and a feature never gets a spec file of its own.
- **Check before committing.** Every relative link and anchor must resolve (the CI `docs` job checks them), and `make check` passes.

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

## Dependency rule (TD section 3.4)

`duohive-core` depends on no `duohive-*` crate. `duohive-tmux`, `duohive-cli`, `duohive-store`, `duohive-tui` and `duohive-mcp` depend only on `duohive-core`. Only `duohive` depends on all of them.

## Commits

Conventional commits (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `ci:`, `refactor:`, `perf:`). Never add a `Co-Authored-By` line. Never push.
