#!/bin/sh
# Roadmap only (renumbers a duplicate item 30 to 34, marks 8 and 27 done): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
