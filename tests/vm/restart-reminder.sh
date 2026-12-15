#!/bin/sh
# After a kernel update, bunny status says to restart until you do. The VM
# gets a pretend newer kernel (a /lib/modules folder with a modules.dep),
# which is removed again at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

running=$(uname -r)
fake=/lib/modules/99.0.0-gentoo-dist

section "Nothing to restart for on a fresh system"
b status
refuse "no restart reminder yet" "Restart to use the new kernel"

section "A newer kernel is installed"
doas mkdir -p "$fake"
doas touch "$fake/modules.dep"
b status
expect "status says to restart" "⚠ Restart to use the new kernel (99.0.0-gentoo-dist; this one is $running)"
expect "with the command to run" "reboot"
b status --check
status_is "status --check says something needs a look" 1

section "Started on the newest kernel again (the pretend one goes)"
doas rm -rf "$fake"
b status
refuse "the reminder is gone" "Restart to use the new kernel"

section "A folder without drivers doesn't count"
doas mkdir -p "$fake"
b status
refuse "an empty modules folder is ignored" "Restart to use the new kernel"
doas rm -rf "$fake"
finish
