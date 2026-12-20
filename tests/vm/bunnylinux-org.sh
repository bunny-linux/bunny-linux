#!/bin/sh
# The website's new address (bunnylinux.org): bunny's messages that name the Guide point there.
. "$HOME/lib.sh"

section "bunny is unchanged apart from the Guide's address"
b --version
expect "bunny --version runs" "bunny"
grep -q "bunnylinux.org/guide/" "$BUNNY" && pass "bunny names the Guide at bunnylinux.org" ||
    fail "bunny names the Guide at bunnylinux.org" "no bunnylinux.org/guide/ in the binary"
grep -q "bunny-linux.github.io" "$BUNNY" && fail "no old address left in bunny" "bunny-linux.github.io is still in the binary" ||
    pass "no old address left in bunny"
finish
