#!/bin/bash
# Bunny Linux live USB: notices the USB drive being pulled out.
#
# The live system runs from the USB drive, so once it's gone, programs start to
# fail in odd ways and nothing says why. This watches the disk the live
# image came from and, when it disappears (or a CD-style device loses its
# medium), says so on the console and leaves /run/bunny-usb-gone for the
# graphical installer, which then shows a full-screen message.
#
# It only uses bash's own commands in its loop (no programs from the USB drive,
# which may not be readable any more): `read` from sysfs, `printf`, and a
# timed `read` on a pipe as its sleep. Started by the bunny-usb-watch
# service. With rd.live.ram=1 (the "run from memory" entry) the USB drive isn't
# needed after start-up, so there's nothing to watch.

flag=/run/bunny-usb-gone

# The disk under /run/initramfs/live (where dracut mounts the live image).
device=""
while read -r dev mnt _; do
    if [ "$mnt" = /run/initramfs/live ]; then
        device="$dev"
    fi
done < /proc/mounts
[ -n "$device" ] || exit 0
# /dev/sdb1 or /dev/disk/by-label/BUNNY → the whole disk in sysfs (sdb).
device="$(readlink -f "$device")"
name="${device##*/}"
disk="$name"
if [ ! -e "/sys/block/$disk" ]; then
    for d in /sys/block/*; do
        if [ -e "$d/$name" ]; then
            disk="${d##*/}"
        fi
    done
fi
[ -e "/sys/block/$disk" ] || exit 0

# The sleep: a timed read on a pipe nobody writes to.
fifo=/run/bunny-usb-watch.fifo
rm -f "$fifo"
mkfifo "$fifo" || exit 0
exec 3<>"$fifo"

gone() {
    local size
    # A USB drive: its sysfs folder goes away.
    read -r size < "/sys/block/$disk/size" 2>/dev/null || return 0
    [ "$size" = 0 ] && return 0
    # A CD-style drive (sr0, also the VM's): the kernel only notices the
    # medium is gone when the drive is opened (the size stayed as it was
    # in the VM test), so open it: that fails once there's no medium.
    case "$disk" in
        sr*) { : < "/dev/$disk"; } 2>/dev/null || return 0 ;;
    esac
    return 1
}

while :; do
    read -r -t 2 -u 3 _
    if gone; then
        : > "$flag"
        message="
  ✗ The USB drive was removed.

    Bunny Linux runs from the USB drive, so it can't carry on without it.
    If an install was running, it stopped, and nothing was finished.

    Put the USB drive back, then restart the computer.
"
        # Only the screen being looked at: /dev/console and tty1 are often
        # the same screen, and writing to both showed it twice.
        active=""
        read -r active < /sys/class/tty/tty0/active 2>/dev/null
        printf '%s\n' "$message" > "/dev/${active:-console}" 2>/dev/null \
            || printf '%s\n' "$message" > /dev/console 2>/dev/null
        exit 0
    fi
done
