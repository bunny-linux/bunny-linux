#!/bin/sh
# Roadmap only (the push list after the December 17 merges): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
