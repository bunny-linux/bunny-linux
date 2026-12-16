#!/bin/sh
# A preview USB writes a starter config with bunny compiled from git, and a
# host file that accepts that live version; bunny reads both.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "On a preview USB: bunny from its newest code"
doas touch /etc/bunny-preview.toml
rm -f preview.toml
ANSWERS='1' b install --new-config preview.toml --user you --hostname laptop --licenses firmware
doas rm -f /etc/bunny-preview.toml
if grep -q '"app-admin/bunny",' preview.toml; then pass "the starter installs app-admin/bunny"; else fail "the starter installs app-admin/bunny" "$(grep bunny preview.toml)"; fi
grep -q 'app-admin/bunny-bin' preview.toml && fail "no ready-made release" "it has app-admin/bunny-bin" || pass "no ready-made release"

section "On a release USB: the ready-made release, as before"
rm -f release.toml
ANSWERS='1' b install --new-config release.toml --user you --hostname laptop --licenses firmware
if grep -q '"app-admin/bunny-bin",' release.toml; then pass "the starter installs app-admin/bunny-bin"; else fail "the starter installs app-admin/bunny-bin" "$(grep bunny release.toml)"; fi

section "A host file that accepts the live version reads back"
mkdir -p pv/hosts
cp preview.toml pv/bunny.toml
printf '[pkg."app-admin/bunny"]\nkeywords = ["**"]\n' > "pv/hosts/$(hostname).toml"
b check pv/bunny.toml
status_is "bunny check reads it" 0

finish
