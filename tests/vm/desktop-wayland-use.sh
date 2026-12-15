#!/bin/sh
# [desktop] wayland = true turns on the wayland USE flag (PR #335).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
config_add desktop 'wayland = true'

section "The plan turns wayland on, and says why"
b plan bunny.toml
status_is "plan works" 0
expect "the USE line gains wayland" "wayland"
expect "it says it's from [desktop]" "wayland from [desktop]: Wayland apps need it"
refuse "no panic" "panicked at"

section "diff shows it too"
b diff bunny.toml
expect "diff names the USE flags" "global USE flags (USE)"
expect "and suggests how to keep it off" '"-wayland"'

section "Your own -wayland wins"
if grep -q '^use *=' bunny.toml; then
    look "bunny.toml already has a use = line, so the -wayland check was skipped (do it by hand)"
else
    cp bunny.toml with-desktop.toml
    config_add build 'use = ["-wayland"]'
    b plan bunny.toml
    refuse "no 'from [desktop]' note once you say -wayland" "wayland from [desktop]"
    mv with-desktop.toml bunny.toml
fi

look "The real switch (rebuilds everything with a wayland flag) isn't run here because it takes long; use the PR's manual steps if you want it"
finish
