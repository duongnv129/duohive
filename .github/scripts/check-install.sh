#!/usr/bin/env bash
# The README's "From source" path on a clean runner: build, install to a private prefix, run the
# commands, uninstall. tmux must already be there; the installer only checks it.
set -euo pipefail

prefix="${RUNNER_TEMP:?run this in CI, or set RUNNER_TEMP to a scratch directory}/dh"

sh ./install.sh --no-deps --prefix "$prefix"
"$prefix/bin/duohive" --version
"$prefix/bin/dh" --version
[ "$("$prefix/bin/dh" --version)" = "$("$prefix/bin/duohive" --version)" ]
"$prefix/bin/duohive" --help > /dev/null

sh ./install.sh --no-deps --uninstall --prefix "$prefix"
[ ! -e "$prefix/bin/duohive" ]
[ ! -e "$prefix/bin/dh" ]
