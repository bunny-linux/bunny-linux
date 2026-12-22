#!/bin/sh
# The start check's notes as an older bunny really wrote them (only `seen`,
# no time): `bunny status` uses the file's own time, so it says an older
# bunny checked this start; a broken notes file never reads as "fine".
# failure case: old notes from before this start, or notes that don't parse, never read as "checked"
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

section "Notes an older bunny wrote at this start (only what it saw)"
printf 'seen = []\n' | doas tee "$STATE" >/dev/null
b status bunny.toml
refuse "no panic" "panicked at"
expect "status says an older bunny checked it" "by an older bunny: nothing wrong"
refuse "and not that the service didn't run" "didn't run"
refuse "and not that it can't tell which start" "don't say which start"
expect "it says how to refresh the notes" "To refresh them:"
look "the line: $(printf '%s\n' "$out" | grep -A2 'Start check')"

section "The same notes from before this start"
# failure case: written before this start began, they're not its check.
doas touch -d 2020-01-01 "$STATE"
b status bunny.toml
expect "status says this start wasn't checked" "this start wasn't checked"
refuse "and never that it was" "by an older bunny"

section "Notes that can't be read as notes"
# failure case: a cut-short file is never "nothing wrong".
printf 'seen = ["service:iwd"' | doas tee "$STATE" >/dev/null
b status bunny.toml
refuse "no panic" "panicked at"
expect "status says its notes are broken" "can't tell if this start was checked: its notes are broken"
refuse "and never that it was checked" "Start check   checked"
refuse "and not that the service didn't run (it may have)" "didn't run"

section "The new bunny's own check replaces them"
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
status_is "checking by hand works" 0
if doas grep -q '^boot_id = ' "$STATE"; then pass "the notes now say which start"; else fail "the notes now say which start" "$(doas cat "$STATE" 2>&1)"; fi
b status bunny.toml
expect "status says checked just now" "Start check   checked just now"
refuse "no older bunny any more" "older bunny"

finish
