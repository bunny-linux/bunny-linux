# Helpers for the VM tests that install onto the spare disk and then have
# the runner start the installed system (rollback-no-gap.sh,
# start-without-network.sh and the Limine tests). A test gets this file with
#   # needs: file tests/vm/helpers/start-network.sh
# near its top, and reads it with `. "$HOME/start-network.sh"` after lib.sh.
# (It lives in helpers/ so the runner doesn't take it for a test.)
#
# Why it exists: some starts of an installed system go all the way (OpenRC
# reaches runlevel 3, sshd starts) but dhcpcd says "no valid interfaces
# found", so the runner's SSH never answers. Seen on a mended rollback
# (rollback-no-gap: December 22 twice, December 23 and 24) and once on a
# plain Limine install (December 23), while the same code also passed. Only
# `lo` existed, and no virtio module was loaded. These helpers check, before
# the start, what the network card's driver needs on the disk, and make the
# start itself write what it found to the serial port, so the runner's
# "last lines on its serial port" say why.
#
# shellcheck shell=sh

# Checks what the next start needs to load the network card's driver, on
# the installed disk: btrfs partition $1 (its @) and EFI partition $2.
# These are real checks: a real computer whose kernel has no modules on
# the disk comes up with no network either.
#   - every kernel on the EFI partition has /lib/modules/<version> in @,
#     with the lists modprobe and udev read (modules.dep, modules.alias.bin)
#     and the driver of the test VM's card (virtio_net), as a file or built
#     into the kernel;
#   - udev and udev-trigger start in sysinit (udev-trigger is what makes
#     udev load the drivers of the devices that are already there).
start_needs() {
    doas mkdir -p /mnt/needs-root /mnt/needs-esp
    if ! doas mount -o ro,subvol=@ "$1" /mnt/needs-root; then
        fail "the new system mounts, to check what its start needs" "subvol=@ of $1 didn't mount"
        return 0
    fi
    if ! doas mount -o ro "$2" /mnt/needs-esp; then
        fail "the EFI partition mounts, to check what the start needs" "$2 didn't mount"
        doas umount /mnt/needs-root
        return 0
    fi
    have=$(doas ls /mnt/needs-root/lib/modules 2>&1 | tr '\n' ' ')
    kernels=$(doas find /mnt/needs-esp -name 'vmlinuz-*' ! -name '*.old' 2>/dev/null \
        | sed 's|.*/vmlinuz-||' | sort -u)
    [ -n "$kernels" ] || look "No vmlinuz-* on the EFI partition, so the kernels' modules weren't checked (on it: $(doas ls /mnt/needs-esp 2>&1 | tr '\n' ' '))"
    for v in $kernels; do
        m=/mnt/needs-root/lib/modules/$v
        if ! doas test -s "$m/modules.dep" || ! doas test -s "$m/modules.alias.bin"; then
            fail "kernel $v has its modules in the new system" "no non-empty modules.dep and modules.alias.bin in /lib/modules/$v (it has modules for: $have)"
        elif doas find "$m" -name 'virtio_net.ko*' 2>/dev/null | grep -q . \
            || doas grep -q '/virtio_net\.ko' "$m/modules.builtin" 2>/dev/null; then
            pass "kernel $v has its modules in the new system, the network card's driver (virtio_net) among them"
        else
            fail "kernel $v has the network card's driver (virtio_net)" "not in /lib/modules/$v, and not built in"
        fi
    done
    sysinit=" $(doas ls /mnt/needs-root/etc/runlevels/sysinit 2>/dev/null | tr '\n' ' ') "
    missing=""
    for s in udev udev-trigger; do
        doas test -e "/mnt/needs-root/etc/init.d/$s" || continue
        case "$sysinit" in *" $s "*) ;; *) missing="$missing $s" ;; esac
    done
    if [ -z "$missing" ]; then
        pass "udev and udev-trigger start in sysinit (they load the network card's driver)"
    else
        fail "udev and udev-trigger start in sysinit" "missing:$missing (sysinit has:$sysinit)"
    fi
    # What the boot menu's first entry starts, to compare with the
    # "kernel running" line the start writes.
    first=$(doas sh -c 'grep -h -m 1 -E "^[[:space:]]*(linux|kernel_path:|path:)" /mnt/needs-esp/grub/grub.cfg /mnt/needs-esp/limine/limine.conf 2>/dev/null' | head -n 1 | sed 's/^[[:space:]]*//')
    echo "  The boot menu's first entry starts: ${first:-(no grub/grub.cfg or limine/limine.conf found)}"
    doas umount /mnt/needs-esp
    doas umount /mnt/needs-root
}

# Writes the network's state to the serial port at the end of the start
# (OpenRC's local service runs /etc/local.d/*.start), into the installed
# system's @ on the btrfs partition $1. Test only. If the start has no
# network card, it also loads virtio_net by hand and says what modprobe
# answered; if a card comes up then, dhcpcd restarts so the runner can still
# log in and read more. That start still FAILs: it leaves
# /run/bunny-test-no-card, which network_boot_check turns into a FAIL line
# (with the report, kept in /run/bunny-test-net.txt).
network_to_serial() {
    doas mkdir -p /mnt/net-report
    if ! doas mount -o subvol=@ "$1" /mnt/net-report; then
        look "Couldn't mount the new system to add the network report"
        return 0
    fi
    doas sh -c "mkdir -p /mnt/net-report/etc/local.d && cat > /mnt/net-report/etc/local.d/bunny-test-net.start" <<'NET'
#!/bin/sh
# Test only (tests/vm/helpers/start-network.sh): the network at the end of
# the start, on the serial port.
say() { echo "bunny test: $*"; }
cards() { ls /sys/class/net 2>/dev/null | grep -vx lo | tr '\n' ' '; }
{
    k=$(uname -r)
    say "kernel running: $k"
    say "kernel line: $(cat /proc/cmdline)"
    say "modules in the system for: $(ls /lib/modules 2>&1 | tr '\n' ' ')"
    for f in modules.dep modules.alias.bin; do
        if [ -s "/lib/modules/$k/$f" ]; then say "$f for $k: there"; else say "$f for $k: MISSING or empty"; fi
    done
    for m in virtio_net virtio_blk virtio_pci; do
        say "$m: $(modinfo -F filename "$m" 2>&1 | head -n 1)"
    done
    say "modules loaded: $(wc -l < /proc/modules); virtio ones: $(grep -o '^virtio[a-z_]*' /proc/modules | tr '\n' ' ')"
    for d in /sys/bus/pci/devices/*; do
        case "$(cat "$d/class" 2>/dev/null)" in
            0x02*) say "PCI network device ${d##*/}: $(cat "$d/vendor"):$(cat "$d/device"), driver: $(basename "$(readlink "$d/driver" 2>/dev/null)" 2>/dev/null)" ;;
        esac
    done
    for d in /sys/bus/virtio/devices/*; do
        [ -e "$d" ] && say "virtio device ${d##*/}: type $(cat "$d/device"), driver: $(basename "$(readlink "$d/driver" 2>/dev/null)" 2>/dev/null)"
    done
    say "udev: $(rc-service udev status 2>&1 | tr '\n' ' ')/ udev-trigger: $(rc-service udev-trigger status 2>&1 | tr '\n' ' ')/ udevd running: $(pidof udevd systemd-udevd || echo no)"
    say "sysinit: $(ls /etc/runlevels/sysinit 2>&1 | tr '\n' ' ')"
    say "rc_parallel: $(grep -h '^rc_parallel' /etc/rc.conf 2>/dev/null)"
    dmesg 2>/dev/null | grep -i -E 'virtio|udev|modprobe|Unknown symbol|disagrees|eth[0-9]|enp[0-9]' \
        | tail -n 15 | sed 's/^/bunny test: | /'
    say "dhcpcd: $(rc-service dhcpcd status 2>&1 | tr '\n' ' ')"
    say "network cards: lo $(cards)"
    # Does the card's alias lead to a driver? If it does, udev could have
    # loaded it, and the fault is in udev's coldplug; if not, modprobe's
    # lists are wrong.
    for d in /sys/bus/virtio/devices/*; do
        [ "$(cat "$d/device" 2>/dev/null)" = 0x0001 ] || continue
        a=$(cat "$d/modalias")
        say "card's alias $a leads to: $(modprobe -R "$a" 2>&1 | tr '\n' ' ')"
    done
    if [ -z "$(cards)" ]; then
        : > /run/bunny-test-no-card
        # First ask udev again about the card (what udev-trigger did at the
        # start). If that loads the driver, udev works and the start's own
        # event was lost; if not, udev's loading of drivers is what fails.
        for d in /sys/bus/virtio/devices/*; do
            [ "$(cat "$d/device" 2>/dev/null)" = 0x0001 ] || continue
            say "what udev knows of ${d##*/}: $(udevadm info -q property "$d" 2>&1 | grep -E '^(DRIVER|MODALIAS|SUBSYSTEM|USEC_INITIALIZED)=' | tr '\n' ' ')"
            udevadm trigger --action=add "$d" 2>&1 | sed 's/^/bunny test: trigger said: /'
        done
        udevadm settle --timeout=20 2>&1 | sed 's/^/bunny test: settle said: /'
        say "network cards after asking udev again: lo $(cards)"
    fi
    if [ -z "$(cards)" ]; then
        said=$(modprobe -v virtio_net 2>&1)
        say "NO NETWORK CARD. modprobe -v virtio_net (exit $?) said: ${said:-nothing}"
        sleep 3
        say "network cards after that: lo $(cards)"
    fi
    if [ -e /run/bunny-test-no-card ] && [ -n "$(cards)" ]; then
        rc-service dhcpcd restart >/dev/null 2>&1
        say "dhcpcd restarted, so the runner can log in and read more; this start still FAILs"
    fi
    say "end of the network report"
} 2>&1 | tee /run/bunny-test-net.txt > /dev/ttyS0
# Readable by the test's user too: when the runner logs in, the serial port
# isn't printed, so network_boot_check shows this copy.
chmod 644 /run/bunny-test-net.txt
NET
    doas chmod 755 /mnt/net-report/etc/local.d/bunny-test-net.start
    doas umount /mnt/net-report
    look "At the end of the start, the network's state goes to the serial port (lines starting \"bunny test:\")"
}

# Prints lines for ~/boot-check.sh (append them with
# `network_boot_check >> "$HOME/boot-check.sh"`): a FAIL when the start had
# no network card by itself, even if the report's modprobe brought one up
# so the runner could log in.
network_boot_check() {
    cat <<'CHECK'
cards=$(ls /sys/class/net | grep -vx lo | tr '\n' ' ')
if [ -e /run/bunny-test-no-card ]; then
    echo "FAIL  the network card came up by itself"
    echo "      it had none at the end of the start; the test loaded virtio_net by hand to log in ($cards). What the start found:"
    sed 's/^/      | /' /run/bunny-test-net.txt 2>/dev/null
else
    echo "PASS  the network card came up by itself ($cards)"
fi
echo "  It started kernel $(uname -r); modules in the system for: $(ls /lib/modules | tr '\n' ' ')"
CHECK
}
