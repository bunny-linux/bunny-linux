#!/bin/sh
# Test machine only (tools/test-prs.sh's local build): bunny is unchanged.
# The fix itself (tar -m) only matters on local runs, which the runner
# doesn't do: it uses GitHub's builds.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
