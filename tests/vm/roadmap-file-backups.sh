#!/bin/sh
# Roadmap only (after-alpha item 19, backups of your files): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
