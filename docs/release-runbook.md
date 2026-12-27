# Release runbook

How DuoHive is released, and how a bad release is undone. The release is run by the
author: an agent never tags, publishes, registers a name or posts an announcement
([phase 5 plan](plans/phase-5-plan.md), "Who does what").

Two paths exist:

- **Pre-releases** (`0.1.0-alpha.N`) work today. Pushing the tag builds the binaries and attaches them to a GitHub release, then checks them on each platform.
- **Release candidates and stable versions** also go to crates.io and Homebrew. That workflow is written but has never published: it skips itself until the one-time setup is done.

## One-time setup (the author)

1. Phase 4 reads `Status: Done`. (The name-check task 5.5b was removed by the author, P5-D12.)
2. Create the tap repository `duongnv129/homebrew-tap` (P5-Q5) and a fine-grained token that can push to it.
3. In the repository settings create the environment `release` with a required reviewer, and add the secrets `CARGO_REGISTRY_TOKEN` (crates.io) and `TAP_TOKEN` (the tap token).
4. Protect the release path. Done 2026-10-23: the tag ruleset `release tags` (only repository admins create, move or delete `v*` tags) and the `main` ruleset (pull requests, one owner approval with an admin bypass, squash only, five required checks). Still to do: restrict the `release` environment's deployment branches and tags to `v*`, and turn on "prevent self-review" if a second account exists.

## A release

1. On the release machine (Apple M-series, plugged in, 1-minute load at most 2): `scripts/set-version.sh <version>`, then in `Cargo.toml` set `publish = true` under `[workspace.package]`, then `make release`.
2. `./target/release/duohive bench --gate --json > docs/release-gates/<version>.json`. The run exits 0 only when every target is met and the binary is under 10,000,000 B. Exit 3 means the machine was too busy: quiet it and run again. A miss goes back to phase 4 Task 4.2; a target is never lowered without a PRD change.
3. Commit the version change, the lock file and the gate file in one release commit, open a pull request and merge it.
4. Tag the merged commit and push the tag: `git tag v<version> && git push origin v<version>`. A pre-release version (`1.0.0-rc.1`) is published as a GitHub pre-release.
5. Three workflows run in turn: `Release binaries` builds and attaches the binaries, `Verify release` checks them, and `Publish` sends the crates to crates.io and, for a stable version, updates the Homebrew tap. `Publish` waits for the `release` environment's reviewer. Approve it only when `Verify release` is green.
6. Check: `brew install duongnv129/tap/duohive`, `cargo install duohive --version <version>`, and the release binary each print `duohive <version>` from `--version`.

No workflow runs `scripts/check-release-version.sh` yet, so run it by hand before tagging. It refuses a tag that differs from the Cargo version, a missing or failed gate file, a gate run that was not on macOS arm64, an oversize binary, and a gate run on code that has since changed outside `docs/`.

## Binaries for every release tag

`.github/workflows/release-binaries.yml` runs when a `v*` tag is pushed, or by hand (Actions → Release binaries → Run workflow, with an existing tag). It builds `duohive` on macOS Apple silicon, macOS Intel, Linux x86_64 and Linux ARM64 (Ubuntu 22.04 runners, so the Linux binaries also run on older distributions), checks that `duohive --version` equals the tag and that the binary is under 10,000,000 B, and attaches `duohive-<version>-<target>.tar.gz`, its `.sha256` and a build attestation to the tag's GitHub release. A tag with a suffix such as `-alpha.1` becomes a pre-release. It publishes nothing to crates.io or Homebrew. To add Linux binaries to a release that already exists, run it by hand for that tag.

A macOS build that never gets a machine is re-run by `.github/workflows/retry-lost-runners.yml`, up to six attempts; after that, use "Re-run failed jobs" at a quieter hour.

**Verifying a release.** `.github/workflows/verify-release.yml` runs by itself after `Release binaries` succeeds, and by hand for any tag (Actions → Verify release → Run workflow). On a runner of each of the four platforms it downloads that platform's archive from the release, checks the checksum and the build attestation, checks that `duohive --version` equals the tag and that `--help` runs, and does a short real run with tmux. It changes nothing. If any job is red, do not announce the release. This is the only place the Linux and Intel Mac binaries are run on their own platforms.

## If a publish job fails half way

`publish-crates` publishes the seven crates in dependency order (`duohive-core`, `-cli`, `-store`, `-tmux`, `-tui`, `-mcp`, then `duohive`) and skips a crate whose version is already on crates.io, so re-running the failed job finishes the set. A crate version cannot be republished once it is on crates.io: fix forward with the next patch version.

## Rolling back a bad release

1. `cargo yank --version <version> <crate>` for each published crate (yanking stops new resolutions; existing lock files keep working).
2. Delete the GitHub Release (keep the tag) or mark it as a pre-release.
3. Revert the tap commit that bumped `Formula/duohive.rb`.
4. Fix, and release the next patch version through the steps above. Add the cause to `CHANGELOG.md`.

## What CI checks

| Workflow | When | What it proves |
|---|---|---|
| `ci`: `lint`, `deny`, `typos` | Every pull request; required | Formatting, clippy, dependency licences and advisories, spelling |
| `ci`: `test` | Every pull request; required | The whole test suite on Linux and macOS, each on tmux 3.2a and the latest |
| `ci`: `docs` | Every pull request | Links resolve, the changelog has the version, the README lists every platform, the status board matches the plans |
| `ci`: `workflows`, `package`, `install from source` | Every pull request | Workflow files are valid, every crate packs, the README's source install works |
| `security` | Every pull request, and weekly | New advisories, secrets in the history, CodeQL, risky dependency changes |
| `nightly` | Every night on `main` | The source install on macOS, and the benchmark at 10 and 100 agents. The benchmark is a report: a missed target does not fail the run |
| `release-binaries` | A `v*` tag | Four platforms build, the version matches the tag, each binary is under 10,000,000 B |
| `verify-release` | After `release-binaries` | Each published binary has a valid checksum and attestation, and runs on its own platform |
| `publish` | After `release-binaries`, for a candidate or stable tag | Nothing yet: it has never published |
| `retry-lost-runners` | After the others | Jobs that GitHub never gave a machine are run again, up to six attempts |

A pull request that changes only documentation skips the test steps, except when it changes the UI/UX spec, which the tests read.

`main` takes pull requests only, with one owner approval, squash merge and the required checks above.
Only repository admins can create `v*` tags.

## Known gaps in past releases

| Release | Gap |
|---|---|
| 0.1.0-alpha.5 | Never tagged or published. Its changes are in 0.1.0-alpha.6 |
| 0.1.0-alpha.7 | No binaries: the Apple silicon build never got a machine |
| 0.1.0-alpha.8 | The Intel Mac binary was not checked: the job was cancelled |
| 0.1.0-alpha.9 | Neither Mac binary was checked: one job timed out and the other never got a machine |

## Notes

- v1 binaries are not notarised (P5-D9). A tarball download may be quarantined by Gatekeeper: `xattr -d com.apple.quarantine duohive`. `brew` and `cargo install` are not affected.
- Linux ARM64 binaries are built and checked like the others, although P5-D4 first left them out.
- The `dh` alias is created only by `install.sh`.
