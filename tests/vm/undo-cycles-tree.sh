#!/bin/sh
# The undo-cycles round asks for app-text/tree (its real name), not app-misc/tree: bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
