#!/bin/sh
# shellcheck disable=SC2154
# Seeing a start that never answers (tools/test-prs.sh, tools/bunny-vm.sh):
# the runner's scripts only, bunny itself is unchanged. The real check is
# the next run of a PR whose installed system doesn't start (#386); this checks
# that bunny still plans as before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"


look "On the next run of #386, its FAIL line lists the serial port's last lines and names a screenshot"

finish
