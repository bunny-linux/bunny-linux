#!/bin/sh
# ROOT-PATHS.md now lists the microcode rebuild (#429). The behaviour itself
# is tested by intel-microcode.sh; this checks the VM's plan stays quiet
# about it (no Intel package in a VM, nothing to rebuild).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "No microcode in a VM"
config
b plan bunny.toml
status_is "plan works" 0
refuse "no Intel microcode package" "processor's own updates"
refuse "no startup image to rebuild" "newest microcode loads at start"
finish
