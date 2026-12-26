#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/start-network.sh
# An installed system comes up with its network card, every time. Some
# starts of an installed system (rollback-no-gap's mended disk, December 22
# to 24, and once a plain Limine install) went all the way to runlevel 3,
# but dhcpcd said "no valid interfaces found" and only lo existed, so SSH
# never answered. This is the same install as rollback-no-gap's, with no
# undo cut and nothing mended, so the two together say whether the mend has
# anything to do with it. The runner starts it three times, because the
# failure comes and goes.
# failure case: a start with no network card; the report's own modprobe
# then brings it up so the runner can still log in, and the boot check
# FAILs "the network card came up by itself"
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
# What the start needs for its network, and what it found (helpers/).
. "$HOME/start-network.sh"

broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

section "A real install onto the spare disk"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
    exit 0
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname netstart --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."

doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
if [ -z "$efi" ] || [ -z "$root" ]; then
    fail "the install made an EFI and a btrfs partition" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi

section "What the start needs for its network"
start_needs "$root" "$efi"

section "Make the start show what it found"
# The kernel and OpenRC write to the serial port too, so the runner's FAIL
# line shows the start's own words (test only).
doas mkdir -p /mnt/esp
if doas mount "$efi" /mnt/esp && doas test -f /mnt/esp/grub/grub.cfg; then
    doas sed -i '/^[[:space:]]*linux[[:space:]]/ s/$/ console=tty0 console=ttyS0,115200/' /mnt/esp/grub/grub.cfg
    look "The installed system's kernel lines now also write to the serial port ($(doas grep -c 'console=ttyS0' /mnt/esp/grub/grub.cfg) lines)"
else
    look "No grub/grub.cfg on the EFI partition, so the start only shows the firmware's lines"
fi
doas umount /mnt/esp 2>/dev/null || true
network_to_serial "$root"

section "Ready for the runner to start it"
doas mkdir -p /mnt/installed
doas mount -o subvol=@ "$root" /mnt/installed
uid=$(doas grep '^tester:' /mnt/installed/etc/passwd | cut -d: -f3,4)
doas umount /mnt/installed
if doas mount -o subvol=@home "$root" /mnt/installed; then
    doas mkdir -p /mnt/installed/tester/.ssh
    doas cp "$HOME/.ssh/authorized_keys" /mnt/installed/tester/.ssh/authorized_keys
    doas chown -R "${uid:-1000:1000}" /mnt/installed/tester/.ssh
    doas chmod 700 /mnt/installed/tester/.ssh
    doas chmod 600 /mnt/installed/tester/.ssh/authorized_keys
    doas umount /mnt/installed
    pass "the runner's key is in tester's home"
else
    fail "the runner's key is in tester's home" "couldn't mount @home"
fi
doas sync

cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
# starts: 3
grep -q ' / btrfs .*subvol=/@' /proc/mounts && echo "PASS  / is the @ subvolume" \
    || { echo "FAIL  / is the @ subvolume"; echo "      $(grep ' / ' /proc/mounts)"; }
CHECK
network_boot_check >> "$HOME/boot-check.sh"
look "The runner starts the installed system three times after this test (each start's PASS/FAIL lines follow; until tools/test-prs.sh with \"# starts:\" is on main, only once)"
finish
