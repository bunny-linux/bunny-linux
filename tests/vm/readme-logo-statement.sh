#!/bin/sh
# shellcheck disable=SC2154
# The README's "About AI" now says the logo was hand-drawn by an artist.
# bunny itself is unchanged. This checks it still plans as
# before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "README, \"About AI\": it says the logo was hand-drawn by Nataliia Fedorova"

finish
