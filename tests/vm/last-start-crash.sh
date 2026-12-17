#!/bin/sh
# bunny status, as root, says what the kernel said at the last start: a
# hardware error (machine check) and a firmware file a driver asked for
# that isn't installed. As your user, it says `doas bunny status` checks
# these. The test writes the kernel's messages itself (root can add lines
# to the kernel log through /dev/kmsg), as a real driver would print them.
# A crash kept by the firmware (pstore) can't be faked in a VM without
# crashing it: the unit tests cover that, with the G16's own panic.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# bunny status as root: output in $out, exit status in $code. Long lines
# wrap at word breaks, so the output is put on one line, spaces squeezed.
root_status() {
    out=$(doas "$HOME/bunny" status bunny.toml 2>&1)
    code=$?
    out=$(printf '%s\n' "$out" | tr -s ' \n' '  ')
}

section "As your user"
config
b status bunny.toml
out=$(printf '%s\n' "$out" | tr -s ' \n' '  ')
refuse "no panic" "panicked at"
expect "the Last start line is there" "Last start"
# As your user, bunny can't read the crashes the firmware kept (/sys/fs/pstore
# is root's) or, on most systems, the kernel's messages. Whether it should
# say so depends on what this VM lets a user read.
if ! ls /sys/fs/pstore >/dev/null 2>&1 \
    || { ! timeout 2 head -c1 /dev/kmsg >/dev/null 2>&1 && ! [ -r /var/log/dmesg ]; }; then
    expect "it says root checks more" "also checks for crashes and firmware"
else
    refuse "everything was readable: no hint" "also checks for crashes and firmware"
fi

section "As root, on the VM's own start"
root_status
refuse "no panic" "panicked at"
refuse "no hint to use doas when already root" "also checks for crashes"
refuse "no crash in a fresh VM" "⚠ Crash"
refuse "no hardware error in a fresh VM" "⚠ Hardware"
# The VM's kernel asks for regulatory.db (Wi-Fi's country rules) at every
# start; without Wi-Fi that isn't a problem, so it mustn't show.
refuse "no Firmware line in a fresh VM (no Wi-Fi: regulatory.db doesn't count)" "Firmware"

section "A firmware file that isn't installed"
# failure case: a driver's firmware is missing; status must name the file,
# the driver and what to do.
echo "bunnytest 0000:00:14.3: Direct firmware load for bunny-test/missing-firmware.bin failed with error -2" \
    | doas tee /dev/kmsg >/dev/null
root_status
expect "it names the file" "bunny-test/missing-firmware.bin (for bunnytest)"
expect "it says it isn't installed" "not installed"
if [ -d /var/db/pkg/sys-kernel ] && ls -d /var/db/pkg/sys-kernel/linux-firmware-[0-9]* >/dev/null 2>&1; then
    expect "linux-firmware is installed: it says to update" "doas bunny update"
else
    expect "no linux-firmware: it says how to add it" "doas bunny add sys-kernel/linux-firmware"
fi
expect "it asks for a look" "need a look"
status_is "status itself still works" 0

section "A newer version the driver tried first"
doas mkdir -p /lib/firmware/bunny-test
doas touch /lib/firmware/bunny-test/fw-86.ucode
echo "bunnytest 0000:00:14.3: Direct firmware load for bunny-test/fw-89.ucode failed with error -2" \
    | doas tee /dev/kmsg >/dev/null
root_status
refuse "a newer version it didn't need isn't counted" "fw-89.ucode"

section "A hardware error at start"
echo "mce: [Hardware Error]: Machine check events logged" | doas tee /dev/kmsg >/dev/null
root_status
expect "it says the processor reported an error" "the processor reported an error (a machine check)"
expect "and how to read it" "doas dmesg | grep -i 'hardware error'"

section "bunny status --check"
out=$(doas "$HOME/bunny" status --check bunny.toml 2>&1)
code=$?
failed_with_error "--check fails while something needs a look"

doas rm -rf /lib/firmware/bunny-test
finish
