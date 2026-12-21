#!/bin/sh
# Roadmap only (items 28 and 29, from a review of rollback.rs): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
