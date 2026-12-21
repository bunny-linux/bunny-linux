#!/bin/sh
# Guide only (Undo a change: a config in your home folder keeps its old bunny.lock): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
