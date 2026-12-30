#!/bin/sh
# needs: file crates/bunny/src/earlier/earlier.initd
# `bunny import` on a system that keeps earlier versions of your files says so
# in the config it writes. Without that, the next switch turned them off.
# failure case: a config without the line, as import wrote it before, still plans to take the service away; and a system without the service gets no line
#
# The service's files are put in place by hand: turning it on for real needs a
# /home of its own (earlier-versions.sh does that). It's never started here.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

service=bunny-earlier-versions
off="Earlier versions of your files: turned off"
if [ -e /etc/init.d/$service ]; then
    fail "a fresh VM doesn't have the service yet" "/etc/init.d/$service is there"
    finish
fi

section "Without the service, import doesn't mention it"
b import -o "$HOME/without.toml"
status_is "bunny import works" 0
grep -q '^\[backup\]' "$HOME/without.toml" && fail "no [backup] in the config" "it's there" \
    || pass "no [backup] in the config"

section "With the service, import writes it down"
doas install -m 755 "$HOME/earlier.initd" /etc/init.d/$service
doas ln -s /etc/init.d/$service /etc/runlevels/default/$service
b import -o "$HOME/with.toml"
status_is "bunny import works" 0
out=$(cat "$HOME/with.toml")
expect "the config has the section" "[backup]"
expect "and the setting" "earlier_versions = true"
refuse "the service isn't in \`services\` too" "$service"
b check "$HOME/with.toml"
status_is "bunny check likes the config" 0

section "What the next switch would do"
b plan "$HOME/with.toml"
refuse "no panic" "panicked at"
refuse "the plan leaves the service alone" "$service"
b plan "$HOME/without.toml"
expect "without the line it would be turned off" "$off"

doas rm -f /etc/runlevels/default/$service /etc/init.d/$service
finish
