#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# needs: file tests/vm/helpers/start-network.sh
# Limine as the boot menu: a dry run, then one real install onto the
# runner's spare disk (/dev/vdb) with --loader limine; the menu and the
# kernel-install hook are checked on the disk, and then the runner starts
# the installed system (~/boot-check.sh) to prove Limine really boots it.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
# Shows how far a start that stops got (tests/vm/helpers/limine-start.sh).
. "$HOME/limine-start.sh"
# The network at the end of the start (tests/vm/helpers/start-network.sh).
. "$HOME/start-network.sh"

# Like b, as root: a real install needs it. Sets out and code.
broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

section "The option"
b install --help
expect "--loader is listed" "--loader"
expect "with both menus" "limine"

section "A real install onto the spare disk, with Limine"
firmware_room "before the install"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt --loader limine \
    --user tester --hostname limine --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin
status_is "the install finishes" 0
expect "the summary says Limine" "Boot menu: Limine"
expect "it writes Limine's menu" "Writing Limine's boot menu"
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
refuse "GRUB isn't installed" "grub-install"

doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
doas mkdir -p /mnt/installed /mnt/installed/boot
if [ -z "$root" ] || ! doas mount -o subvol=@ "$root" /mnt/installed; then
    fail "the new system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
if [ -z "$efi" ] || ! doas mount "$efi" /mnt/installed/boot; then
    fail "the EFI partition mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    doas umount /mnt/installed
    finish
fi
pass "the new system and its EFI partition mount"

section "What's on the disk"
for f in EFI/limine/BOOTX64.EFI EFI/BOOT/BOOTX64.EFI; do
    doas test -s "/mnt/installed/boot/$f" && pass "Limine is at /boot/$f" || fail "Limine is at /boot/$f" "missing"
done
doas test -e /mnt/installed/boot/grub && fail "no GRUB on the EFI partition" "/boot/grub exists" || pass "no GRUB on the EFI partition"
menu=$(doas cat /mnt/installed/boot/limine/limine.conf 2>&1)
case "$menu" in *"written by bunny"*) pass "the menu is bunny's" ;; *) fail "the menu is bunny's" "$(printf '%s' "$menu" | head -3)" ;; esac
uuid=$(doas blkid -s UUID -o value "$root")
case "$menu" in *"cmdline: root=UUID=$uuid ro rootflags=subvol=@"*) pass "it starts this disk's @ subvolume" ;;
    *) fail "it starts this disk's @ subvolume" "$(printf '%s' "$menu" | grep cmdline)" ;; esac
kernel=$(doas sh -c 'ls /mnt/installed/boot/vmlinuz-* 2>/dev/null' | head -1 | sed 's|.*/vmlinuz-||')
case "$menu" in *"path: boot():/vmlinuz-$kernel"*"module_path: boot():/initramfs-$kernel.img"*) pass "it lists the kernel ($kernel) and its startup image" ;;
    *) fail "it lists the kernel and its startup image" "$(printf '%s' "$menu" | grep path)" ;; esac
doas test -x /mnt/installed/etc/kernel/postinst.d/91-bunny-limine.install \
    && pass "the kernel-install hook is there" || fail "the kernel-install hook is there" "missing"
host=$(doas cat /mnt/installed/etc/bunny/hosts/limine.toml 2>&1)
case "$host" in *'loader = "limine"'*) pass "the host file says Limine" ;; *) fail "the host file says Limine" "$(printf '%s' "$host" | grep -n -i -A1 'boot\|limine')" ;; esac
case "$host" in *'"sys-boot/grub"'*) fail "the host file doesn't list GRUB" "it does" ;; *) pass "the host file doesn't list GRUB" ;; esac
doas sh -c 'ls -d /mnt/installed/var/db/pkg/sys-boot/limine-*' >/dev/null 2>&1 \
    && pass "sys-boot/limine is installed" || fail "sys-boot/limine is installed" "$(doas ls /mnt/installed/var/db/pkg/sys-boot/ 2>&1)"

section "A new kernel appears in the menu (the hook, as the kernel installer runs it)"
# The kernel installer runs it inside a working system, with /proc (bunny
# needs it to find itself).
doas mount -t proc proc /mnt/installed/proc
# A second "kernel": a copy of the real one under a newer version name.
doas cp "/mnt/installed/boot/vmlinuz-$kernel" /mnt/installed/boot/vmlinuz-99.0.0-test
doas cp "/mnt/installed/boot/initramfs-$kernel.img" /mnt/installed/boot/initramfs-99.0.0-test.img
hook=$(doas chroot /mnt/installed /etc/kernel/postinst.d/91-bunny-limine.install 99.0.0-test /boot/vmlinuz-99.0.0-test 2>&1)
printf '%s\n' "$hook" | grep -q "lists the kernels" && pass "the hook runs bunny boot-menu" || fail "the hook runs bunny boot-menu" "$hook"
menu=$(doas cat /mnt/installed/boot/limine/limine.conf)
case "$menu" in *"/Bunny Linux
    protocol: linux
    path: boot():/vmlinuz-99.0.0-test"*) pass "the newest kernel is the main entry" ;;
    *) fail "the newest kernel is the main entry" "$(printf '%s' "$menu" | grep -A2 '^/')" ;; esac
case "$menu" in *"//Bunny Linux, kernel $kernel"*) pass "the other one is under Other kernels" ;; *) fail "the other one is under Other kernels" "$(printf '%s' "$menu" | grep '^/')" ;; esac
# Take the test kernel out again, so the real one starts below.
doas rm -f /mnt/installed/boot/vmlinuz-99.0.0-test /mnt/installed/boot/initramfs-99.0.0-test.img
doas chroot /mnt/installed /etc/kernel/postinst.d/91-bunny-limine.install >/dev/null 2>&1
menu=$(doas cat /mnt/installed/boot/limine/limine.conf)
case "$menu" in *99.0.0*) fail "the menu is back to the real kernel" "still lists the test kernel" ;; *) pass "the menu is back to the real kernel" ;; esac
doas umount /mnt/installed/proc
doas umount /mnt/installed/boot

# What the start depends on, and its words on the serial port.
firmware_room "after the install"
limine_start_info "$efi"
limine_to_serial "$efi"
network_to_serial "$root"

# Let the runner log in to the installed system (the test key into
# tester's home, on @home) and check it from inside.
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
grep -q 'Bunny Linux' /etc/os-release && ok "it says Bunny Linux (/etc/os-release)" || no "it says Bunny Linux" "$(head -2 /etc/os-release)"
case "$(uname -r)" in *gentoo*) ok "it runs Gentoo's kernel ($(uname -r))" ;; *) no "it runs Gentoo's kernel" "$(uname -r)" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
# Limine tells the system it started it (the Boot Loader Interface).
info=$(cat /sys/firmware/efi/efivars/LoaderInfo-* 2>/dev/null | tr -d '\000' | tr -cd '[:print:]')
case "$info" in *imine*) ok "Limine started it ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
out=$(bunny status 2>&1); echo "$out" | grep -q 'Last change' && ok "bunny status works" || no "bunny status works" "$(echo "$out" | tail -3)"
CHECK
    network_boot_check >> "$HOME/boot-check.sh"
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test (its PASS/FAIL lines follow)"
finish
