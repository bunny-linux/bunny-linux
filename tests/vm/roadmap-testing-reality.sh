#!/bin/sh
# Roadmap only (queue item 19, testing what the VM can't): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
