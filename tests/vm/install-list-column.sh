#!/bin/sh
# The install list's "compile" column (emerge.rs, render_merge_list): when
# everything on the list compiles, the first line says so and the rows
# don't repeat "compile"; bunny plans and installs as before.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "A package compiled on purpose"
config
cat >>bunny.toml <<'TOML'

[pkg."app-misc/tree"]
prebuilt = false
TOML
sed -i 's/^packages = \[/packages = [\n    "app-misc\/tree",/' bunny.toml
ANSWERS='n' b switch bunny.toml
expect "the list says it compiles" "to compile:"
if printf '%s\n' "$out" | grep -E '^ +[+~↑↓] .*app-misc/tree' | grep -q 'compile$'; then
    fail "a list where everything compiles doesn't repeat it on the row" "$(printf '%s\n' "$out" | grep 'app-misc/tree')"
else
    pass "a list where everything compiles doesn't repeat it on the row"
fi
refuse "no panic" "panicked at"
look "The install list reads well: one column for versions, 'compile' only where it tells you something"
finish
