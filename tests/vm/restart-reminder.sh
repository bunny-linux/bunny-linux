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
# And the kernel itself (Gentoo's dist-kernels keep a copy here): when the
# running kernel's folder has one, drivers alone don't count (restart.rs).
doas touch "$fake/vmlinuz"
b status
# The reminder wraps to fit 80 columns (status-fits-80): compare the words,
# wherever the lines break, and the command on a line of its own.
if printf '%s' "$out" | tr -s ' \n' '  ' | grep -qF "⚠ Restart to use the new kernel (99.0.0-gentoo-dist; this one is $running):"; then
    pass "status says to restart"
else
    fail "status says to restart" "$(printf '%s' "$out" | grep -A2 'Restart to use')"
fi
if printf '%s\n' "$out" | sed 's/^ *//' | grep -qx "doas reboot"; then
    pass "with the command to run, on a line of its own"
else
    fail "with the command to run, on a line of its own" "$(printf '%s' "$out" | grep -A3 'Restart to use')"
fi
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
