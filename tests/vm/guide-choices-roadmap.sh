#!/bin/sh
# Roadmap only (items 30 to 32, after-alpha 16 and 17): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
