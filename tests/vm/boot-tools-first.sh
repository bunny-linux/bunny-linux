#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# needs: file tests/vm/helpers/start-network.sh
# The tools the kernel's startup image needs (btrfs-progs, and cryptsetup for
# an encrypted disk) are installed before anything else. On the G16, with
# everything compiled, emerge put the kernel first and dracut stopped:
# "Module 'btrfs' cannot be installed". A real install with Limine, then a
# check of the order, the startup image, and a start of the installed
# system.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
# Shows how far a start that stops got (tests/vm/helpers/limine-start.sh).
. "$HOME/limine-start.sh"
# The network at the end of the start (tests/vm/helpers/start-network.sh).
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
firmware_room "before the install"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt --loader limine \
    --user tester --hostname tools --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
refuse "dracut found its btrfs tools" "Module 'btrfs' cannot be installed"

section "The order inside the new system"
tools_line=$(printf '%s\n' "$out" | grep -n "The tools the kernel's startup image needs" | head -1 | cut -d: -f1)
system_line=$(printf '%s\n' "$out" | grep -n "==> Installing the system" | head -1 | cut -d: -f1)
if [ -n "$tools_line" ] && [ -n "$system_line" ] && [ "$tools_line" -lt "$system_line" ]; then
    pass "the startup image's tools come before the rest of the system"
else
    fail "the startup image's tools come before the rest of the system" "tools at line ${tools_line:-none}, system at ${system_line:-none}"
fi

doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
doas mkdir -p /mnt/esp /mnt/installed
if [ -n "$efi" ] && doas mount -o ro "$efi" /mnt/esp; then
    if doas sh -c 'ls /mnt/esp/initramfs-* >/dev/null 2>&1'; then
        pass "the kernel's startup image is on the EFI partition"
    else
        fail "the kernel's startup image is on the EFI partition" "$(doas ls /mnt/esp 2>&1 | tr '\n' ' ')"
    fi
    doas umount /mnt/esp
else
    fail "the EFI partition mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi

section "Start the installed system"
firmware_room "after the install"
limine_start_info "$efi"
limine_to_serial "$efi"
network_to_serial "$root"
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
    cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
info=$(cat /sys/firmware/efi/efivars/LoaderInfo-* 2>/dev/null | tr -d '\000' | tr -cd '[:print:]')
case "$info" in *imine*) ok "Limine started it ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
command -v btrfs >/dev/null && ok "btrfs-progs is installed" || no "btrfs-progs is installed"
CHECK
    network_boot_check >> "$HOME/boot-check.sh"
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test (its PASS/FAIL lines follow)"
finish
