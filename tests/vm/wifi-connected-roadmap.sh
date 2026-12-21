#!/bin/sh
# Roadmap only (item 33, bunny wifi says connected too early): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
