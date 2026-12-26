#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/start-network.sh
# Rollback with no moment where the disk has no @ (fix 28): the swap is one
# exchange (mv --exchange) where mv has it, and the startup image mends a
# disk an older mv left without @. A real install onto the spare disk, then
# the disk is put in the state a power cut between the two old renames
# leaves (@ moved aside as @replaced-<time>, the copy still under
# @restoring-<time>), and the runner starts it.
# failure case: a power cut between the two renames (no @ on the disk); the
# next start must put the system back as it was, not stop in a rescue shell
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

# Until #520 is merged, the runner's tools/test-prs.sh doesn't make this,
# and the installed system's later switches would run the last release.
# This test doesn't switch after the install, so it only keeps things tidy.
[ -f /etc/bunny-test-build ] || doas touch /etc/bunny-test-build

section "A real install onto the spare disk"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
    exit 0
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname nogap --timezone UTC --keymap us \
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
top=/mnt/top
doas mkdir -p "$top"
if [ -z "$root" ] || ! doas mount -o subvolid=5 "$root" "$top"; then
    fail "the installed disk mounts" "no btrfs partition on /dev/vdb"
    finish
fi

section "The startup image has the new undo step"
# /boot is the EFI partition on a Bunny install, so the boot menu and the
# kernels don't need @ to be there: only the startup image does.
doas mkdir -p /mnt/esp
image=""
if [ -n "$efi" ] && doas mount -o ro "$efi" /mnt/esp; then
    image=$(doas sh -c "ls -t /mnt/esp/initramfs-*.img 2>/dev/null | head -n 1")
fi
if [ -z "$image" ]; then
    fail "the startup image has the undo step" "no initramfs-*.img on the EFI partition ($efi)"
elif doas lsinitrd "$image" 2>/dev/null | grep -q 'bunny-rollback.sh'; then
    step=$(doas lsinitrd "$image" 2>/dev/null | awk '{print $NF}' | grep 'bunny-rollback.sh$' | head -n 1)
    if doas lsinitrd -f "$step" "$image" 2>/dev/null | grep -q '^bunny_mend$'; then
        pass "the undo step in the startup image mends a disk with no @"
    else
        fail "the undo step in the startup image mends a disk with no @" "the image has an older bunny-rollback.sh (no bunny_mend)"
    fi
else
    fail "the startup image has the undo step" "no bunny-rollback.sh in $(basename "$image")"
fi
# The firmware starts the boot menu from the EFI partition. If the runner's
# start later stops in the firmware ("grubx64.efi: Not Found"), this line
# tells an install that left no boot menu from one that didn't start.
loaders=$(doas sh -c 'ls /mnt/esp/EFI/*/*.efi /mnt/esp/EFI/*/*.EFI 2>/dev/null' | sed 's|^/mnt/esp||' | tr '\n' ' ')
if [ -n "$loaders" ]; then pass "the EFI partition has the boot menu's program ($loaders)"
else fail "the EFI partition has the boot menu's program" "nothing under /EFI: $(doas ls -R /mnt/esp/EFI 2>&1 | head -n 5 | tr '\n' ' ')"; fi
doas umount /mnt/esp 2>/dev/null || true
# The startup image's own words go to the serial port too, so a start that
# stops after GRUB shows why in the runner's FAIL line (the last two runs
# stopped there with only the firmware's lines to go on). Test only.
if [ -n "$efi" ] && doas mount "$efi" /mnt/esp; then
    if doas test -f /mnt/esp/grub/grub.cfg; then
        doas sed -i '/^[[:space:]]*linux[[:space:]]/ s/$/ console=tty0 console=ttyS0,115200/' /mnt/esp/grub/grub.cfg
        n=$(doas grep -c 'console=ttyS0' /mnt/esp/grub/grub.cfg)
        look "The installed system's kernel lines now also write to the serial port ($n lines), so a failed start shows the startup image's messages"
    else
        look "No grub/grub.cfg on the EFI partition, so the start only shows the firmware's lines"
    fi
    doas umount /mnt/esp
fi

section "Cut the power between the two renames (made by hand)"
# What an mv too old for --exchange leaves when the power goes after its
# first rename: @ moved aside, the restored copy not in its place yet.
stamp=20261221-000000
gen=$(doas sh -c "ls -d $top/@snapshots/bunny-* 2>/dev/null" | grep -v '\.toml$' | grep -v 'before-rollback' | tail -n 1)
doas sh -c "echo 'the system as it was before the cut' > $top/@/etc/bunny-cut-marker"
# The start sometimes came up with no network card (dhcpcd: "no valid
# interfaces found"; December 22 to 24). Check what the network needs on
# the disk now, and have the start write what it found to the serial port.
start_needs "$root" "$efi"
network_to_serial "$root"
if [ -n "$gen" ] && doas btrfs subvolume snapshot "$gen" "$top/@restoring-$stamp" >/dev/null; then
    pass "the copy of $(basename "$gen") is made, as @restoring-$stamp"
else
    look "No generation to copy (the install made none), so the copy is left out; @ is still moved aside"
fi
if doas mv -T "$top/@" "$top/@replaced-$stamp"; then
    pass "@ is moved aside as @replaced-$stamp"
else
    fail "@ is moved aside" "mv failed"
fi
doas btrfs filesystem sync "$top" >/dev/null 2>&1 || doas sync
if doas test -e "$top/@"; then fail "the disk has no @ now, like after the cut" "@ is still there"
else pass "the disk has no @ now, like after the cut"; fi

section "Ready for the runner to start it"
uid=$(doas grep '^tester:' "$top/@replaced-$stamp/etc/passwd" | cut -d: -f3,4)
if doas test -d "$top/@home/tester"; then
    doas mkdir -p "$top/@home/tester/.ssh"
    doas cp "$HOME/.ssh/authorized_keys" "$top/@home/tester/.ssh/authorized_keys"
    doas chown -R "${uid:-1000:1000}" "$top/@home/tester/.ssh"
    doas chmod 700 "$top/@home/tester/.ssh"
    doas chmod 600 "$top/@home/tester/.ssh/authorized_keys"
    pass "the runner's key is in tester's home"
else
    fail "the runner's key is in tester's home" "no @home/tester"
fi
doas umount "$top"
# Everything on the spare disk is written out before the runner starts it.
doas sync

cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
# starts: 3
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
ok "the system started, although the disk had no @"
# The startup image only mends when the kernel line starts @.
grep -Eq 'rootflags=([^ ]*,)?subvol=/?@([ ,]|$)' /proc/cmdline && ok "the kernel line starts @ (rootflags=subvol=@), so the startup image looks for a cut" \
    || no "the kernel line starts @ (rootflags=subvol=@)" "$(cat /proc/cmdline)"
grep -q ' / btrfs .*subvol=/@[ ,]' /proc/mounts && ok "/ is the @ subvolume" \
    || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
if [ -f /etc/bunny-cut-marker ]; then
    ok "it's the system as it was before the cut ($(cat /etc/bunny-cut-marker))"
else
    no "it's the system as it was before the cut" "no /etc/bunny-cut-marker: a different subvolume became @"
fi
said=$(dmesg 2>/dev/null | grep 'bunny:' | tail -n 3)
[ -n "$said" ] && echo "--- what the startup image said: $said"
if mv --help 2>&1 | grep -q -- '--exchange'; then
    ok "this system's mv knows --exchange, so its undos are one step ($(mv --version | head -n 1))"
else
    echo "LOOK  this system's mv is too old for --exchange ($(mv --version | head -n 1)): undos use two renames, and the startup image mends a cut"
fi
out=$(bunny status 2>&1); echo "--- bunny status:"; echo "$out" | head -14
CHECK
network_boot_check >> "$HOME/boot-check.sh"
look "The runner starts the installed system three times after this test (its PASS/FAIL lines follow): the first start mends the disk, and every start must come up from @, with /etc/bunny-cut-marker and its network card"
finish
