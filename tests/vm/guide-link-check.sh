#!/bin/sh
# shellcheck disable=SC2154
# The link check (.github/workflows/links.yml, .lychee.toml):
# a GitHub check only, bunny itself is unchanged. The links are checked on
# GitHub's machines (this VM has no reason to reach those sites); this checks
# that bunny still plans as before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"


look "On this PR, the 'Links' check lists each broken link and its page (or is green)"

finish
