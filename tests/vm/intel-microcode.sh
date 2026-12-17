#!/bin/sh
# The processor's microcode: bunny adds Intel's on an Intel computer (not in
# a VM, which this is), and rebuilds a startup image older than it. Here the
# package is added by hand, as on the G16, where it came after the image.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "In a virtual machine, bunny doesn't add it"
config
b plan bunny.toml
status_is "plan works" 0
refuse "no microcode in a VM (the host loads it)" "processor's own updates"
refuse "no startup image to rebuild yet" "newest microcode loads at start"

section "Adding Intel's microcode by hand"
ANSWERS=$(printf 'y\ny') b add --config bunny.toml sys-firmware/intel-microcode
status_is "bunny add works" 0
refuse "no panic" "panicked at"
entry=$(ls -d /var/db/pkg/sys-firmware/intel-microcode-* 2>/dev/null | head -n 1)
if [ -n "$entry" ]; then
    pass "intel-microcode is installed"
else
    fail "intel-microcode is installed" "$(printf '%s\n' "$out" | tail -n 8)"
fi
look "Who rebuilt the image: bunny says 'Rebuilding the startup image with the processor's newest microcode' unless Gentoo already did (USE dist-kernel on intel-microcode)."
after=$(doas sh -c 'ls -t /boot/initramfs-*.img | head -n 1')
if [ -n "$entry" ] && doas sh -c "[ -n \"\$(find '$after' -newer '$entry' -print -quit)\" ]"; then
    pass "the startup image is newer than the microcode"
else
    fail "the startup image is newer than the microcode" "image $(doas ls -l --time-style=+%T "$after"), package $(ls -ld --time-style=+%T "$entry")"
fi

section "Older than the microcode again (an update came after the image)"
# failure case: an image built before the package must be rebuilt.
doas touch -d '1 hour ago' "$after"
doas touch "$entry"
b plan bunny.toml
expect "the plan rebuilds it" "Startup image, rebuilt so the processor's newest microcode loads at start"
expect "it names the kernel" "~ kernel "
ANSWERS='y' b switch bunny.toml
status_is "the switch works" 0
expect "bunny rebuilds it" "Rebuilding the startup image with the processor's newest microcode"
expect "it says how to check" "dmesg | grep microcode"
if doas sh -c "[ -n \"\$(find '$after' -newer '$entry' -print -quit)\" ]"; then
    pass "the new image is in place"
else
    fail "the new image is in place" "$(doas ls -l "$after")"
fi
if doas sh -c "ls /var/lib/bunny/backups/*/$(basename "$after") >/dev/null 2>&1"; then
    pass "the old image is in the backup folder"
else
    look "Couldn't find the old image in the backup folder by name; check the switch's backup folder."
fi

section "Done once"
b plan bunny.toml
refuse "nothing left to rebuild" "newest microcode loads at start"
doas lsinitrd "$after" 2>/dev/null | grep -i microcode | head -n 3 > ucode.txt
look "Microcode in the image (empty if the VM's processor isn't Intel's): $(tr '\n' ' ' < ucode.txt)"
finish
