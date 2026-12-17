#!/bin/sh
# Roadmap only (December 17 evening: mirrors, the microcode fix confirmed): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
