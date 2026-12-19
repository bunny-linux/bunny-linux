#!/bin/sh
# The daytime runs (workflow, may-run.sh, daytime.sh) live on the test machine, not in the VM: bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
finish
