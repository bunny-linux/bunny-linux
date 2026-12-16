#!/bin/sh
# shellcheck disable=SC2154
# Docs only (DESIGN.md "Init systems" and "COSMIC's apps without COSMIC",
# ROADMAP.md items 12 and 13 of the 0.3 bulk): design notes, bunny itself is
# unchanged. This checks that bunny still plans as before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "Read DESIGN.md: 'Software that needs systemd is skipped on OpenRC' and 'COSMIC's apps without COSMIC'"

finish
