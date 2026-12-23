# Helpers for the VM tests that install with Limine and then have the runner
# start the installed system (limine.sh, limine-undo.sh, boot-tools-first.sh,
# fix-limine-start.sh). A test gets this file with
#   # needs: file tests/vm/helpers/limine-start.sh
# near its top, and reads it with `. "$HOME/limine-start.sh"` after lib.sh.
# (It lives in helpers/ so the runner doesn't take it for a test.)
#
# Why it exists: since December 21 a system installed with Limine often
# doesn't answer in the runner's boot VM, and the run showed nothing after
# the firmware's "starting \EFI\limine\BOOTX64.EFI": Limine and the kernel
# write only to the screen, not to the serial port the runner saves. These
# helpers print what the next start depends on (the firmware's settings
# store, the menu, the EFI partition) while it can still be read, and make
# Limine and the kernel write to the serial port too, so the runner's "last
# lines on its serial port" show where a start stops.
#
# shellcheck shell=sh

# Prints how full the firmware's settings store is ($1 says when). Boot
# entries, Secure Boot keys and Limine's own notes (LoaderInfo and the like)
# all live there; a nearly full store is one suspect for starts that stop
# (Secure Boot's enroll failed with "no space left on device" the same night).
# The kernel reports the store's size and free space through efivarfs.
firmware_room() {
    vars=/sys/firmware/efi/efivars
    echo "  The firmware's settings store ($1):"
    room=$(df -k "$vars" 2>/dev/null | awk 'NR == 2 { print $2, $3, $4 }')
    # shellcheck disable=SC2086 # three numbers, split on purpose
    set -- $room
    if [ -n "${1:-}" ] && [ "${1:-0}" -gt 0 ]; then
        echo "      ${2} KiB used of ${1} KiB, ${3} KiB free"
        # Under a quarter free: say so where the report's reader looks. (The
        # runner's store, December 23: 9 of 56 KiB free before the start;
        # the firmware tidied it to 38 KiB free as the system started.)
        if [ "$3" -lt $(($1 / 4)) ]; then
            look "The test VM's firmware settings store is nearly full (${3} of ${1} KiB free): it may be why the installed system doesn't start; see 'The firmware's settings store' above"
        fi
    else
        echo "      (this kernel doesn't report its size)"
    fi
    echo "      $(find "$vars" -name 'Boot[0-9A-F][0-9A-F][0-9A-F][0-9A-F]-*' 2>/dev/null | wc -l) boot entries, $(find "$vars" -type f 2>/dev/null | wc -l) settings in all"
    doas efibootmgr 2>&1 | sed 's/^/      /' | head -n 16
}

# Prints the EFI partition $1 as the next start will find it: its files, the
# menu Limine reads, and whether the filesystem is clean (read-only checks,
# before anything else touches it).
limine_start_info() {
    echo "  The EFI partition ($1):"
    if command -v fsck.fat >/dev/null 2>&1; then
        doas fsck.fat -n "$1" 2>&1 | sed 's/^/      fsck: /' | head -n 6
    fi
    doas mkdir -p /mnt/esp-info
    if ! doas mount -o ro "$1" /mnt/esp-info; then
        echo "      (it doesn't mount)"
        return 0
    fi
    doas find /mnt/esp-info -maxdepth 3 -type f -exec ls -la {} + 2>/dev/null \
        | sed 's|/mnt/esp-info||; s/^/      /' | head -n 30
    echo "  Limine's menu (/limine/limine.conf on it):"
    doas cat /mnt/esp-info/limine/limine.conf 2>&1 | sed 's/^/      | /' | head -n 60
    doas umount /mnt/esp-info
}

# Makes the next start write to the serial port: Limine (`serial: yes`, and
# `verbose: yes` for what it loads) and the kernel and OpenRC (console=ttyS0
# last on every entry, so it's /dev/console; console=tty0 keeps the kernel's
# lines on the screen too; loglevel=6 shows more than `quiet` would). Only
# adds to the menu: the entries and what they start stay as bunny wrote them.
limine_to_serial() {
    doas mkdir -p /mnt/esp-serial
    if ! doas mount "$1" /mnt/esp-serial; then
        look "Couldn't mount the EFI partition to make the start write to the serial port"
        return 0
    fi
    conf=/mnt/esp-serial/limine/limine.conf
    doas sed -i \
        -e 's/^timeout: .*/&\nserial: yes\nverbose: yes/' \
        -e 's/^\( *cmdline: .*\)$/\1 loglevel=6 console=tty0 console=ttyS0,115200/' "$conf"
    n=$(doas grep -c 'console=ttyS0' "$conf")
    doas grep -q '^serial: yes' "$conf" && s="Limine and " || s=""
    doas umount /mnt/esp-serial
    look "${s}the kernel now also write to the serial port ($n entries), so if the start stops, the serial port's last lines show where"
}

# Writes the network's state to the serial port at the end of the start
# (OpenRC's local service runs /etc/local.d/*.start), into the installed
# system's @ on the btrfs partition $1. Test only. Why: the run of
# December 23, 11:28 started completely (sshd and the start check [ ok ])
# but dhcpcd said "no valid interfaces found", so SSH never answered; a GRUB
# install (rollback-no-gap, December 22) did the same. This says whether the
# network card was there, its driver loaded, and the kernel matched its
# modules.
network_to_serial() {
    doas mkdir -p /mnt/net-report
    if ! doas mount -o subvol=@ "$1" /mnt/net-report; then
        look "Couldn't mount the new system to add the network report"
        return 0
    fi
    doas sh -c "mkdir -p /mnt/net-report/etc/local.d && cat > /mnt/net-report/etc/local.d/bunny-test-net.start" <<'NET'
#!/bin/sh
{
    echo "bunny test: network cards: $(ls /sys/class/net 2>&1 | tr '\n' ' ')"
    ip -br addr 2>&1 | sed 's/^/bunny test: /'
    echo "bunny test: kernel $(uname -r); modules for: $(ls /lib/modules 2>&1 | tr '\n' ' ')"
    echo "bunny test: virtio devices: $(ls /sys/bus/virtio/devices 2>&1 | tr '\n' ' ')"
    echo "bunny test: virtio modules: $(lsmod 2>/dev/null | grep -o '^virtio[a-z_]*' | tr '\n' ' ')"
    echo "bunny test: rc_parallel: $(grep -h '^rc_parallel' /etc/rc.conf 2>/dev/null)"
    dmesg 2>/dev/null | grep -i -E 'virtio|eth0|enp|net|module|firmware' | tail -n 12 | sed 's/^/bunny test: /'
    rc-service dhcpcd status 2>&1 | sed 's/^/bunny test: /'
} > /dev/ttyS0 2>&1
NET
    doas chmod 755 /mnt/net-report/etc/local.d/bunny-test-net.start
    doas umount /mnt/net-report
    look "At the end of the start, the network's state goes to the serial port (lines starting \"bunny test:\")"
}
