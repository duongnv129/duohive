#!/usr/bin/env bash
# Runs the whole test suite once per tmux version given (built by install-tmux.sh), and fails if
# any of them failed. Every version runs, so one report shows them all.
set -euo pipefail

[ "$#" -gt 0 ] || { echo "usage: test-with-tmux.sh <version>..." >&2; exit 2; }
failed=""
for version in "$@"; do
  echo "::group::tests on tmux ${version}"
  bin="${HOME}/.local/tmux-${version}/bin"
  [ "$("${bin}/tmux" -V)" = "tmux ${version}" ]
  PATH="${bin}:${PATH}" cargo test --workspace --all-features --locked || failed="${failed} ${version}"
  echo "::endgroup::"
done
[ -z "$failed" ] || { echo "tests failed on tmux:${failed}" >&2; exit 1; }
