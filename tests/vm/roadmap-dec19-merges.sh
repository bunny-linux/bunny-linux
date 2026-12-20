#!/bin/sh
# Roadmap only (December 19: fix 3 done, fix 21 added): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
