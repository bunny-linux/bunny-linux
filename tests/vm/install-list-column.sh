#!/bin/sh
# The install list's "compile" column (emerge.rs, render_merge_list): when
# everything on the list compiles, the first line says so and the rows
# don't repeat "compile"; bunny plans and installs as before.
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
expect "the list says it compiles" "to compile:"
# Only emerge's list (the plan above it lists packages the same way).
row=$(printf '%s\n' "$out" | sed -n '/^emerge will install/,$p' | grep -E '^ +[+~↑↓] .*app-text/tree')
if [ -z "$row" ]; then
    fail "a list where everything compiles doesn't repeat it on the row" "tree isn't in the list"
elif printf '%s\n' "$row" | grep -q 'compile$'; then
    fail "a list where everything compiles doesn't repeat it on the row" "$(printf '%s\n' "$out" | grep 'app-text/tree')"
else
    pass "a list where everything compiles doesn't repeat it on the row"
fi
refuse "no panic" "panicked at"
look "The install list reads well: one column for versions, 'compile' only where it tells you something"
finish
