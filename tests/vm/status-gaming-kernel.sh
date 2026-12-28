#!/bin/sh
# failure case: a kernel that isn't Bunny's, with a higher number, must not hide or replace the real reminder
# The Fortnite start's kernel (…-cachyos-eac, the Guide's "Play Fortnite"
# page) isn't a newer kernel of Bunny's: status must not ask for a restart
# into it. A real new kernel still gets its reminder. The VM gets pretend
# kernels (folders in /lib/modules), removed again at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

pretend() {
    doas mkdir -p "/lib/modules/$1"
    doas touch "/lib/modules/$1/modules.dep" "/lib/modules/$1/vmlinuz"
}

section "Only the Fortnite start's kernel is there"
pretend 99.4.0-5-cachyos-eac
b status
refuse "no panic" "panicked at"
refuse "status doesn't ask for a restart into it" "cachyos-eac"
refuse "and asks for no restart at all" "Restart to use the new kernel"

section "A new kernel of Bunny's next to it"
pretend 99.0.0-gentoo-dist
b status
expect "status asks for a restart into Bunny's own" "(99.0.0-gentoo-dist;"
refuse "and still not into the other one" "cachyos-eac"

doas rm -rf /lib/modules/99.4.0-5-cachyos-eac /lib/modules/99.0.0-gentoo-dist
b status
refuse "both gone: nothing to restart for" "Restart to use the new kernel"
finish
