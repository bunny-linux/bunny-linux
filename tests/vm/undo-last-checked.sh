#!/bin/sh
# Guide only (the Undo page's "Last checked with bunny" line names the version): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
