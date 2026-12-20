#!/bin/sh
# A unit test that 477 and 478 met in main (a missing field), fixed: bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
