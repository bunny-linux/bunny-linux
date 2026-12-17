#!/bin/sh
# Roadmap only (this week's push and the release calendar): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
