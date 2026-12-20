#!/bin/sh
# The restart reminder and a removed kernel's leftover folder (restart.rs,
# newest_kernel): a /lib/modules/<version> with modules.dep but no kernel
# (what removing a newer kernel leaves behind) mustn't keep "Restart to use
# the new kernel" on; once a kernel is there again, the reminder is back.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

running=$(uname -r)
fake="99.0.0-leftover"
section "A leftover folder from a removed, newer kernel"
doas mkdir -p "/lib/modules/$fake"
doas touch "/lib/modules/$fake/modules.dep"
b status
refuse "status doesn't ask for a restart" "Restart to use the new kernel"

section "The same version installed again"
doas touch "/boot/vmlinuz-$fake"
b status
# Wrapped to fit 80 columns (status-fits-80): compare the words.
if printf '%s' "$out" | tr -s ' \n' '  ' | grep -qF "Restart to use the new kernel ($fake; this one is $running)"; then
    pass "status asks for a restart"
else
    fail "status asks for a restart" "$(printf '%s' "$out" | grep -A2 'Restart to use')"
fi

doas rm -f "/boot/vmlinuz-$fake"
doas rm -rf "/lib/modules/$fake"
section "Cleaned up"
b status
refuse "no reminder once it's gone" "Restart to use the new kernel"
finish
