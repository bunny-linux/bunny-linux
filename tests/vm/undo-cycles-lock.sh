#!/bin/sh
# undo-cycles puts bunny.lock back too after each undo, not only bunny.toml: bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
