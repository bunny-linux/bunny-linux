#!/bin/sh
# The start check's notes from an older bunny (no start ID, as before #479):
# `bunny status` says an older bunny checked this start, not that the
# service "didn't run"; notes from before this start still say "not checked".
# failure case: old notes from an earlier start never read as "checked"
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

STATE=/var/lib/bunny/boot-check.toml

section "Setting up the start check"
config
ANSWERS='y' b switch bunny.toml
refuse "no panic" "panicked at"
if doas test -e /etc/init.d/bunny-boot-check; then pass "the service is there"; else fail "the service is there" "no /etc/init.d/bunny-boot-check"; fi
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
status_is "checking by hand works" 0

# What the bunny before #479 wrote: what it saw and when, nothing else.
old_notes() {
    printf 'seen = []\nwhen = "%s"\n' "$1" | doas tee "$STATE" >/dev/null
}

section "Notes an older bunny wrote at this start"
old_notes "$(date -u +%Y%m%d-%H%M%S)"
b status bunny.toml
refuse "no panic" "panicked at"
expect "status says an older bunny checked it" "by an older bunny: nothing wrong"
refuse "and not that the service didn't run" "didn't run"
expect "it says how to refresh the notes" "To refresh them:"
expect "with the command on its own line" "                  doas bunny boot-check"
look "the line: $(printf '%s\n' "$out" | grep -A2 'Start check')"

section "Notes an older bunny wrote before this start"
# failure case: from a start before this one, they're not this start's check.
old_notes "20200101-000000"
b status bunny.toml
expect "status says this start wasn't checked" "this start wasn't checked"
refuse "and never that it was" "by an older bunny"

section "The new bunny's own check replaces them"
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
status_is "checking by hand works" 0
if doas grep -q '^boot_id = ' "$STATE"; then pass "the notes now say which start"; else fail "the notes now say which start" "$(doas cat "$STATE" 2>&1)"; fi
b status bunny.toml
expect "status says checked just now" "Start check   checked just now"
refuse "no older bunny any more" "older bunny"

finish
