#!/bin/sh
# The install list's "compile" column (emerge.rs, render_merge_list): on a
# fresh VM the list is mixed (prebuilt and compiled), so the compiled row
# says "compile", next to the versions and not past a long rebuild reason.
# (A list where everything compiles drops the labels: unit-tested.)
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "A package compiled on purpose"
config
cat >>bunny.toml <<'TOML'

[pkg."app-text/tree"]
prebuilt = false
TOML
sed -i 's/^packages = \[/packages = [\n    "app-text\/tree",/' bunny.toml
# The first question applies bunny's own settings; the second is the
# install list's: no, so nothing is installed.
ANSWERS="$(printf 'y\nn')" b switch bunny.toml
expect "the list's first line counts what compiles" "1 to compile"
# Only emerge's list (the plan above it lists packages the same way).
list=$(printf '%s\n' "$out" | sed -n '/^emerge will install/,/Install these/p')
row=$(printf '%s\n' "$list" | grep -E '^ +[+~↑↓] .*app-text/tree')
# A mixed list (prebuilt and compiled): the compiled row says so. The
# all-compile case (no labels) is a unit test: a fresh VM's list is mixed.
if printf '%s\n' "$row" | grep -q 'compile$'; then
    pass "in a mixed list, the compiled package says compile"
else
    fail "in a mixed list, the compiled package says compile" "$row"
fi
# The label sits after the versions, not pushed past a long rebuild reason.
at=$(printf '%s\n' "$row" | awk '{ print index($0, "compile") }')
longest=$(printf '%s\n' "$list" | grep -E '^ +[+~↑↓] ' | awk '{ if (length($0) > m) m = length($0) } END { print m }')
if [ "${at:-0}" -gt 0 ] && [ "$at" -le 75 ]; then
    pass "the compile label isn't pushed to the far edge (column $at; longest row $longest)"
else
    fail "the compile label isn't pushed to the far edge" "column ${at:-none}; longest row $longest"
fi
refuse "no panic" "panicked at"
look "The install list reads well: one column for versions, 'compile' only where it tells you something"
finish
