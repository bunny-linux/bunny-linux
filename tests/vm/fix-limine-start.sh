#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# needs: file tests/vm/helpers/start-network.sh
# Why a system installed with Limine doesn't answer in the runner's boot VM
# (main-test, December 21 and 22: limine-undo and boot-tools-first; limine
# itself passed on the 22nd). Not a fix yet: this shows more. A real install
# with --loader limine, as boot-tools-first does it; before and after it, how
# full the firmware's settings store is; the EFI partition and Limine's menu
# as the start will find them; then Limine and the kernel are made to write
# to the serial port, and the runner starts the installed system. If it
# doesn't answer, the runner's "last lines on its serial port" now say how
# far the start got (Limine's menu, the kernel, the startup image, OpenRC).
# failure case: the installed system doesn't start; the serial lines and
# the settings store's room are what this test is for.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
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

section "The test VM's firmware, before the install"
firmware_room "before the install"

section "A real install onto the spare disk, with Limine"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt --loader limine \
    --user tester --hostname start --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
# The firmware's boot entry: what the install said about it.
entry=$(printf '%s\n' "$out" | grep -i -E 'efibootmgr|boot entry|No space left|EFI variable' | head -n 8)
[ -n "$entry" ] && printf '  What the install said about the boot entry:\n%s\n' "$(printf '%s\n' "$entry" | sed 's/^/      /')"
refuse "the firmware had room for the boot entry" "No space left on device"

section "What the start will find"
firmware_room "after the install"
doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
if [ -z "$efi" ] || [ -z "$root" ]; then
    fail "the new system's partitions are there" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
limine_start_info "$efi"
doas mkdir -p /mnt/esp
if doas mount -o ro "$efi" /mnt/esp; then
    menu=$(doas cat /mnt/esp/limine/limine.conf 2>/dev/null)
    first=$(printf '%s\n' "$menu" | grep -m1 '^/')
    [ "$first" = "/Bunny Linux" ] && pass "the menu's first entry is \"Bunny Linux\"" || fail "the menu's first entry is \"Bunny Linux\"" "$first"
    # Every file the menu names is on the partition (Limine reads only it).
    missing=""
    for f in $(printf '%s\n' "$menu" | sed -n 's|^ *\(module_\)\{0,1\}path: boot():||p'); do
        doas test -s "/mnt/esp$f" || missing="$missing $f"
    done
    [ -z "$missing" ] && pass "every file the menu starts is on the EFI partition" || fail "every file the menu starts is on the EFI partition" "missing:$missing"
    doas test -s /mnt/esp/EFI/limine/BOOTX64.EFI && pass "Limine is where the boot entry points" || fail "Limine is where the boot entry points" "no /EFI/limine/BOOTX64.EFI"
    doas umount /mnt/esp
else
    fail "the EFI partition mounts" "$(doas blkid "$efi" 2>&1)"
fi

section "Start the installed system, with its words on the serial port"
limine_to_serial "$efi"
network_to_serial "$root"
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
    cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
info=$(cat /sys/firmware/efi/efivars/LoaderInfo-* 2>/dev/null | tr -d '\000' | tr -cd '[:print:]')
case "$info" in *imine*) ok "Limine started it ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
grep -q 'Bunny Linux' /etc/os-release && ok "it says Bunny Linux (/etc/os-release)" || no "it says Bunny Linux" "$(head -2 /etc/os-release)"
echo "  It started with: $(cat /proc/cmdline)"
echo "  The firmware's settings store now: $(df -k /sys/firmware/efi/efivars 2>/dev/null | awk 'NR == 2 { print $3 " KiB used of " $2 " KiB, " $4 " KiB free" }')"
CHECK
    network_boot_check >> "$HOME/boot-check.sh"
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test (its PASS/FAIL lines follow; if it doesn't answer, read the serial port's last lines and 'The firmware's settings store' above)"
finish
