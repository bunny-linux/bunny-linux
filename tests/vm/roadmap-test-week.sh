#!/bin/sh
# Roadmap only (December 19: fixes 1 and 10 done, five more tests for the week): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
