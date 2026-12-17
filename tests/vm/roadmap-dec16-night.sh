#!/bin/sh
# Roadmap only (December 16, the G16's evening): nothing in bunny changes.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
