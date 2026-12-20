#!/bin/sh
# Roadmap only (after-alpha items 14 and 15, a note on 7): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
