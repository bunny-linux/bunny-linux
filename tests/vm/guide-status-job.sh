#!/bin/sh
# Guide: "Check that everything is in order" leads with the job, and every
# line moved to "bunny status, line by line" (fix 26). bunny is unchanged;
# this checks that every line bunny status shows on this VM, as the user and
# as root, is one the page's table links to, and that the page's commands run.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

# The line names in the page's table (docs/guide/src/tasks/status.md), and
# "Your services", which the reference page covers under Last start.
KNOWN='Config|Versions|Last change|Unfinished|Undo|Kernel|Updates|Security|Last start|Your services|Microcode|Crash|Hardware|Firmware|Start check|bunny|Repositories|Flatpak|Secure Boot'

# Every line that starts with a mark has a known name (the names are
# ASCII, 14 columns wide; the marks are several bytes, so sed takes them
# off), and the screen ends with one of the two last lines the page
# describes. The disk warning after the last line has no name of its own.
lines_are_known() {
    names=$(printf '%s\n' "$out" | grep -E '^(✓|·|⚠|✗) ' | grep -v '^⚠ The disk is' | sed -E 's/^(✓|·|⚠|✗) //' | cut -c1-14 | sed 's/ *$//')
    unknown=$(printf '%s\n' "$names" | grep -vxE "$KNOWN" | grep -v '^$')
    if [ -z "$unknown" ]; then
        pass "$1: every line is in the page's table"
    else
        fail "$1: every line is in the page's table" "not in the table: $unknown"
        show
    fi
    if printf '%s\n' "$out" | grep -qxE 'Everything is in order\.|Things marked ⚠ or ✗ need a look; the line under each says what to do\.'; then
        pass "$1: ends with one of the page's two last lines"
    else
        fail "$1: ends with one of the page's two last lines" "neither last line found"
        show
    fi
}

section "bunny status, as your user"
b status bunny.toml
refuse "no panic" "panicked at"
lines_are_known "as your user"
look "The screen (compare with the page's healthy example): $(printf '%s' "$out" | tr '\n' '|')"

section "doas bunny status (the page's 'Check the parts that need root')"
out=$(doas "$HOME/bunny" status bunny.toml 2>&1)
code=$?
refuse "no panic" "panicked at"
lines_are_known "as root"

section "The page's other commands"
b status --check bunny.toml
refuse "--check: no panic" "panicked at"
if [ "$code" = 0 ] || [ "$code" = 1 ]; then
    pass "--check exits 0 or 1, as the reference page says"
else
    fail "--check exits 0 or 1, as the reference page says" "exit status $code"
fi
b diff bunny.toml
refuse "bunny diff: no panic" "panicked at"
if printf '%s\n' "$out" | grep -qE '^Comparing |No differences'; then
    pass "bunny diff lists differences as the page shows, or says there are none"
else
    fail "bunny diff lists differences as the page shows, or says there are none" "neither 'Comparing' nor 'No differences'"
    show
fi
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1)
refuse "doas bunny boot-check: no panic" "panicked at"
if doas test -f /var/log/bunny/boot-check.log; then
    pass "boot-check wrote the log the page tells you to read"
    out=$(tail -n 20 /var/log/bunny/boot-check.log 2>&1)
    expect "the log has a block starting '=='" "== "
else
    fail "boot-check wrote the log the page tells you to read" "no /var/log/bunny/boot-check.log"
fi

finish
