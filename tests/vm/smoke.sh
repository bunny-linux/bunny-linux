#!/bin/sh
# The basics every build must do in a fresh VM. Runs for every PR as well as
# the PR's own test.
. "$HOME/lib.sh"

section "bunny starts"
b --version
status_is "bunny --version runs" 0
expect "it says its name" "bunny"

section "A config from this system"
config
[ -f bunny.toml ] && pass "bunny import wrote bunny.toml"

section "Reading it back"
b plan bunny.toml
status_is "bunny plan reads the config" 0
refuse "no panic" "panicked at"

b status bunny.toml
status_is "bunny status works" 0

finish
