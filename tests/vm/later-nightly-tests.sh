#!/bin/sh
# Schedule only (the nightly PR tests move from 10:37 PM to 12:30 AM Toronto): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
