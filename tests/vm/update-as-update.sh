#!/bin/sh
# After `bunny update`, status says the last change was "an update" (not "a
# switch"), and `bunny rollback list` says "before an update".
# failure case: an update answered "no" records nothing; the last change still reads "a switch"
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
# A cheap change for the switches: one small file in /etc.
mkdir -p files
echo "first" > files/update-test.conf
printf '\n[files]\n"/etc/bunny-update-test.conf" = "files/update-test.conf"\n' >> bunny.toml

state() { doas cat /.snapshots/bunny-state.toml 2>/dev/null; }

section "A switch reads as a switch"
ANSWERS='y' b switch bunny.toml
status_is "the switch works" 0
b status bunny.toml
expect "status says a switch" "Last change   a switch,"
state | grep -q '^update' && fail "the state file has no update line" "$(state)" || pass "the state file has no update line"

section "An update answered no changes nothing (failure case)"
ANSWERS='n' b update bunny.toml
expect "it says nothing was changed" "Nothing was changed."
b status bunny.toml
expect "status still says a switch" "Last change   a switch,"
refuse "status doesn't say an update" "an update"

section "An update reads as an update"
ANSWERS=$(printf 'y\ny\ny') b update bunny.toml
status_is "the update works" 0
state | grep -q '^update = true' && pass "the state file says update = true" || fail "the state file says update = true" "$(state)"
state | grep -q '^last = "switch"' && pass "and still last = \"switch\" (older bunny reads it)" || fail "and still last = \"switch\"" "$(state)"
b status bunny.toml
expect "status says an update" "Last change   an update,"
refuse "status doesn't say a switch" "a switch,"
b rollback list
expect "the list says before an update" "before an update"
expect "running now says after the update" "Running now: your system after the update at"

section "The next switch reads as a switch again"
echo "second" > files/update-test.conf
ANSWERS='y' b switch bunny.toml
status_is "the switch works" 0
b status bunny.toml
expect "status says a switch" "Last change   a switch,"
b rollback list
expect "running now says after the switch" "Running now: your system after the switch at"
expect "the update's generation still says before an update" "before an update"
finish
