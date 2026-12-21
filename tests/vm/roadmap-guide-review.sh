#!/bin/sh
# Roadmap only (the Guide review by two other AIs, items 22 to 27): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
