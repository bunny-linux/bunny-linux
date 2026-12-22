#!/bin/sh
# Roadmap only (after-alpha item 18, tab completion): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
