#!/bin/sh
# Guide and website only (what undo covers, the Undo page's limits, three new Guide rules): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
