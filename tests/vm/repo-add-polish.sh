#!/bin/sh
# bunny repo add says the name and the trust note once (PR #329).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

section "Adding GURU, answering no"
ANSWERS=n b repo add guru --config bunny.toml
expect "the first line is GURU's own description" "GURU: Ebuild repository entirely maintained by Gentoo users"
refuse "the name isn't said twice" "guru: GURU:"
# The plan's note says "Only add ones you trust"; the old note said "only
# add repositories you trust". Count both, so a repeat is caught either way.
n=$(printf '%s' "$out" | grep -ci "only add .* you trust")
[ "$n" = 1 ] && pass "the trust note appears once" || fail "the trust note appears once" "it appeared $n times"
grep -qi guru bunny.toml && fail "answering n changed nothing" "guru is in bunny.toml" || pass "answering n changed nothing"
finish
