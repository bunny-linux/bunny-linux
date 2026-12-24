#!/bin/sh
# Roadmap only (after-alpha item 20, the drive tool's formats): bunny is
# unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
