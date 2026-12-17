#!/bin/sh
# Roadmap only (this week's push cut to seven items): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
