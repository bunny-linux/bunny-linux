# Helpers for the VM tests that install with GRUB onto the spare disk and
# then have the runner start the installed system (install-licences-prebuilt.sh
# and installed-start-silent.sh). A test gets this file with
#   # needs: file tests/vm/helpers/grub-start.sh
# near its top, and reads it with `. "$HOME/grub-start.sh"` after lib.sh.
# (It lives in helpers/ so the runner doesn't take it for a test.)
#
# Why it exists: on December 23 and 24 the system install-licences-prebuilt
# installed never answered SSH, and its serial port showed only the
# firmware: it failed to load an old "Bunny Linux" entry (Boot0007, on a
# disk that isn't there), started the disk's fallback copy of GRUB, and then
# nothing. GRUB draws its menu on the screen only (gfxterm), and the kernel
# writes to the serial port only when told to (console=ttyS0), so a start
# that stopped in GRUB, in the startup image, or that went all the way with
# no network all look the same. These helpers say which boot entry the
# firmware will start, and make GRUB, the kernel and the end of the start
# write to the serial port, so the runner's "last lines on its serial port"
# show where a start stops.
#
# shellcheck shell=sh

# Reads `efibootmgr -v` output ($1) and the PARTUUID of the new disk's EFI
# partition ($2), and prints LOOK lines: is there a boot entry for this
# disk, does the firmware try it first, and which "Bunny Linux" entries
# point at disks that aren't this one (left by earlier installs in the
# firmware's settings). It only reads text, so the test can feed it made-up
# output too.
boot_entries_verdict() {
    first=$(printf '%s\n' "$1" | sed -n 's/^BootOrder: //p' | cut -d, -f1)
    entries=$(printf '%s\n' "$1" | grep '^Boot[0-9A-Fa-f]\{4\}')
    own=$(printf '%s\n' "$entries" | grep -i -F "$2" | cut -c5-8 | head -n 1)
    stale=$(printf '%s\n' "$entries" | grep 'Bunny Linux' | grep -v -i -F "$2" | cut -c1-8 | tr '\n' ' ')
    if [ -z "$2" ]; then
        look "The new disk's EFI partition has no PARTUUID, so its boot entry couldn't be looked for"
    elif [ -z "$own" ]; then
        look "No boot entry points at the new disk's EFI partition ($2): the firmware will try the others and then the disk's fallback copy (EFI/BOOT/BOOTX64.EFI)"
    elif [ "$own" = "$first" ]; then
        look "The install's own boot entry (Boot$own) comes first: the firmware starts this disk's GRUB directly"
    else
        look "The install's own boot entry (Boot$own) is there, but Boot${first:-?} comes first in the firmware's order"
    fi
    if [ -n "$stale" ]; then
        look "Boot entries named \"Bunny Linux\" that point at another disk, left by earlier installs in the firmware's settings: ${stale% }"
    fi
}

# The same, for the real disk: the firmware's entries as the install left
# them, and the EFI partition $1 they should point at.
boot_entries_info() {
    partuuid=$(doas blkid -s PARTUUID -o value "$1" 2>/dev/null)
    entries=$(doas efibootmgr -v 2>&1)
    echo "  The firmware's boot entries after the install (the new EFI partition, $1, is ${partuuid:-without a PARTUUID}):"
    printf '%s\n' "$entries" | sed 's/^/      /' | head -n 20
    boot_entries_verdict "$entries" "$partuuid"
}

# Makes GRUB and the kernel in grub.cfg ($1, a path doas can write) write
# to the serial port too:
#   - GRUB: its menu also goes to the serial port (added just before the
#     first menu entry, after the header has chosen the screen's output),
#     and each entry says which kernel it's about to start;
#   - the kernel and OpenRC: console=ttyS0 last on every linux line, so it's
#     /dev/console; console=tty0 keeps the screen too; loglevel=6 shows
#     more than `quiet` would.
# Only adds: the entries and what they start stay as bunny wrote them.
# Prints how many kernel lines it changed (0 if it found none).
grub_cfg_to_serial() {
    doas sed -i \
        -e '0,/^menuentry /s//insmod serial\nserial --unit=0 --speed=115200\nterminal_output --append serial\n&/' \
        -e '/^[[:space:]]*linux[[:space:]]/ {
                h
                s/^\([[:space:]]*\)linux[[:space:]]*\([^[:space:]]*\).*/\1echo "bunny test: GRUB is starting \2"/
                p
                g
                s/$/ loglevel=6 console=tty0 console=ttyS0,115200/
            }' "$1"
    doas grep -c 'console=ttyS0' "$1"
}

# The same, on the new disk's EFI partition $1 (where bunny keeps
# grub/grub.cfg), with a LOOK line saying what changed.
grub_to_serial() {
    doas mkdir -p /mnt/esp-serial
    if ! doas mount "$1" /mnt/esp-serial; then
        look "Couldn't mount the EFI partition to make the start write to the serial port"
        return 0
    fi
    if doas test -f /mnt/esp-serial/grub/grub.cfg; then
        n=$(grub_cfg_to_serial /mnt/esp-serial/grub/grub.cfg)
        look "GRUB and the installed system's kernel now also write to the serial port ($n kernel lines), so if the start stops, the serial port's last lines show where"
    else
        look "No grub/grub.cfg on the EFI partition, so the start only shows the firmware's lines"
    fi
    doas umount /mnt/esp-serial
}

# At the end of the start (OpenRC's local service runs
# /etc/local.d/*.start), writes to the serial port that the start got
# there, and what SSH needs: the network cards, their addresses, dhcpcd and
# sshd. Into the installed system's @ on the btrfs partition $1. Test only.
start_report() {
    doas mkdir -p /mnt/start-report
    if ! doas mount -o subvol=@ "$1" /mnt/start-report; then
        look "Couldn't mount the new system to add the end-of-start report"
        return 0
    fi
    doas sh -c "mkdir -p /mnt/start-report/etc/local.d && cat > /mnt/start-report/etc/local.d/bunny-test-start.start" <<'REPORT'
#!/bin/sh
# Test only (tests/vm/helpers/grub-start.sh): the end of the start, on the
# serial port.
{
    echo "bunny test: the start reached its end (kernel $(uname -r); modules in the system for: $(ls /lib/modules 2>&1 | tr '\n' ' '))"
    echo "bunny test: network cards: $(ls /sys/class/net 2>&1 | tr '\n' ' ')"
    ip -br addr 2>&1 | sed 's/^/bunny test: /'
    echo "bunny test: dhcpcd: $(rc-service dhcpcd status 2>&1 | tr '\n' ' ')"
    echo "bunny test: sshd: $(rc-service sshd status 2>&1 | tr '\n' ' ')"
} > /dev/ttyS0 2>&1
REPORT
    doas chmod 755 /mnt/start-report/etc/local.d/bunny-test-start.start
    doas umount /mnt/start-report
    look "At the end of the start, the start writes that it got there, with the network and sshd, to the serial port (lines starting \"bunny test:\")"
}

# Prints a line for ~/boot-check.sh (append it with
# `started_by_check >> "$HOME/boot-check.sh"`): which boot entry the
# firmware started (BootCurrent), so a start that worked says whether it
# came through the install's own entry or the disk's fallback copy.
started_by_check() {
    cat <<'CHECK'
cur=$(od -An -tx1 -j4 -N2 /sys/firmware/efi/efivars/BootCurrent-* 2>/dev/null | awk '{ printf "%s%s", toupper($2), toupper($1) }')
echo "  The firmware started Boot${cur:-?}: $(efibootmgr 2>/dev/null | grep "^Boot${cur:-none}" | cut -c10- || true)"
CHECK
}
