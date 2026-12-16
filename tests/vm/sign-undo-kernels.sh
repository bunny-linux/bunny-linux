#!/bin/sh
# needs: spare-disk
# failure case: a kernel copy that sbctl can't sign is named in a note with the command to sign it (unit test: secure_boot_signs_the_undo_kernel_copies covers which files are picked)
# The boot menu's "Undo the last change" entries with Secure Boot on: a
# real install from a config with `[boot] secure_boot = true`, then the
# undo entries' kernel copies in /boot/bunny/files must be signed with the
# installed system's own key (sbctl verify), not only /boot's kernel.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi

section "A real install with secure_boot = true"
rm -f sb.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config sb.toml --user tester --hostname secure --licenses firmware
status_is "the config is written" 0
# The kernel also writes to the serial port (console=ttyS0), so if the
# installed system never answers, the runner shows how far it got.
if grep -q '^\[boot\]' sb.toml; then
    sed -i '/^\[boot\]/a secure_boot = true\nkernel_options = ["console=tty0", "console=ttyS0,115200"]' sb.toml
else
    printf '\n[boot]\nsecure_boot = true\nkernel_options = ["console=tty0", "console=ttyS0,115200"]\n' >>sb.toml
fi
ANSWERS='bunny-test-pw-1' broot install --config sb.toml --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname secure --timezone UTC --keymap us --ssh --password-stdin
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
expect "the first switch makes the keys first" "Secure Boot: making your own keys before anything is installed"
expect "it made them" "Made your Secure Boot keys"
expect "it signed GRUB" "GRUB's boot code is signed with your Secure Boot keys"
refuse "no panic" "panicked at"
case "$out" in
    *"with your Secure Boot keys (sbctl): vmlinuz-"*)
        look "bunny signed the kernel itself: it came signed by someone else (a ready-made package)" ;;
    *) look "bunny didn't need to sign the kernel: Gentoo's secureboot USE flag signed it with your key" ;;
esac

section "The installed system's undo copies are signed"
doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
m=/mnt/installed
doas mkdir -p "$m"
if ! doas mount -o subvol=@ "$root" "$m" || ! doas mount "$efi" "$m/boot"; then
    fail "the installed system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
# sbctl runs inside the installed system (its keys are there) and needs the
# firmware's variables.
for d in proc sys dev; do doas mount --rbind "/$d" "$m/$d"; done
copies=$(doas find "$m/boot/bunny/files" -name 'vmlinuz-*' 2>/dev/null)
if [ -n "$copies" ]; then pass "there are undo copies of the kernel"
else fail "there are undo copies of the kernel" "$(doas ls -la "$m/boot/bunny/files" 2>&1 | tr '\n' ' ')"; fi
said=$(doas chroot "$m" sbctl verify 2>&1)
printf '%s\n' "$said" | sed 's/^/      /'
# One line per file: only a copy's own line counts (GRUB's core.efi and
# grub.efi are never signed and never started).
unsigned=$(printf '%s\n' "$said" | grep 'bunny/files/vmlinuz' | grep 'not signed')
if [ -z "$unsigned" ] && printf '%s\n' "$said" | grep -q 'bunny/files/vmlinuz.* is signed'; then
    pass "every undo copy of the kernel is signed"
else
    fail "every undo copy of the kernel is signed" "${unsigned:-no undo copy listed by sbctl verify}"
fi
expect "the install says so" "Signed the boot menu's undo copies"
for d in proc sys dev; do doas umount -R "$m/$d" 2>/dev/null; done
doas umount "$m/boot"
doas umount "$m"
finish
