#!/bin/sh
# shellcheck disable=SC2154
# The Guide's Credits page (docs/guide/src/credits.md): a page and a rule,
# bunny itself is unchanged. Its links are checked by the "Links" check on
# GitHub; this checks that bunny still plans as before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "Read the Guide's Credits page (last in the menu): is anyone missing?"

finish
