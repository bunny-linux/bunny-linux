#!/bin/sh
# needs: spare-disk
# changes: firmware
# failure case: enroll with no keys refuses and changes nothing; answering no to enroll changes nothing
# The milestone review's fixes (December 16): "with your own keys" now means
# the firmware's db has your certificate (checked as your user too, from
# bunny's public copy), and "signed with your key" matches the signer record.
# Otherwise the same run as secure-boot-vm.sh:
# Secure Boot with your own keys, in the VM (OVMF with Secure Boot, in
# Setup Mode): a real install from a config with `[boot] secure_boot = true`
# (its first switch makes the keys, signs the kernel through Gentoo's
# secureboot USE flag, and sets GRUB up and signs it), then
# `bunny secure-boot enroll` puts the keys into this VM's firmware, and the
# runner starts the installed system with those firmware settings, so with
# Secure Boot on.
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

section "The firmware is ready for your own keys"
b status
expect "status sees the firmware in Setup Mode" "Setup Mode"
expect "status says how to turn it on" "bunny secure-boot enroll"

section "Enroll refuses without keys"
broot secure-boot enroll --yes
failed_with_error "it stops"
expect "it says there are no keys yet" "no Secure Boot keys on this system yet"

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi

section "This VM has a TPM"
# GRUB set up for your own keys (no shim) only starts Linux with Secure Boot
# on when there's a TPM: without one it refuses every kernel.
if [ -e /sys/class/tpm/tpm0 ]; then pass "there's a TPM (GRUB needs one with Secure Boot)"
else fail "there's a TPM (GRUB needs one with Secure Boot)" "no /sys/class/tpm/tpm0: enroll will refuse"; fi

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

section "Enroll the installed system's keys into this VM's firmware"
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
if doas test -f "$m/var/lib/bunny/secure-boot/db.pem" && ! doas grep -q PRIVATE "$m/var/lib/bunny/secure-boot/db.pem" \
    && [ "$(doas stat -c %a "$m/var/lib/bunny/secure-boot/db.pem")" = 644 ]; then
    pass "a public copy of your certificate (no key) is readable by anyone"
else
    fail "a public copy of your certificate (no key) is readable by anyone" "$(doas ls -la "$m/var/lib/bunny/secure-boot" 2>&1 | tr '\n' ' ')"
fi
doas test -f "$m/var/lib/sbctl/keys/db/db.key" && pass "the keys are on the installed system" ||
    fail "the keys are on the installed system"
doas grep -q 'secureboot' "$m/etc/portage/make.conf" && pass "make.conf has the secureboot USE flag" ||
    fail "make.conf has the secureboot USE flag" "$(doas grep '^USE' "$m/etc/portage/make.conf")"
ANSWERS='n' broot secure-boot enroll --root "$m"
expect "it shows what it will do first" "This puts your own Secure Boot keys into the firmware"
# "Signed" now means signed with this system's own key, as sbctl made it:
# a kernel signed only by whoever built it would stop enroll here.
expect "GRUB and the kernel are signed with your key" "checked and signed: GRUB and the newest kernel"
refuse "nothing is signed only by someone else" "signed, but not with your key"
expect "no means nothing changed" "Nothing was changed."
broot secure-boot enroll --root "$m" --yes
status_is "enroll finishes" 0
expect "it says the keys are in" "✓ Your keys are in the firmware (Microsoft's kept)."
show

section "What the installed system will start with"
# Printed for the case where it doesn't start: which file the firmware
# starts, what GRUB's menu loads, whose signatures are on what, and whether
# the kernel's modules are signed (with Secure Boot on, the kernel locks
# down and refuses modules it can't check).
info() { printf '      %s\n' "$@"; }
echo "  The firmware's boot entries:"
doas efibootmgr -v 2>&1 | sed 's/^/      /' | head -n 12
echo "  EFI files on the installed system:"
doas find "$m/boot/EFI" -iname '*.efi' 2>/dev/null | sed "s|^$m|      |"
echo "  sbctl verify (inside the installed system):"
doas chroot "$m" sbctl verify 2>&1 | sed 's/^/      /' | head -n 20
echo "  The kernel and the startup image in /boot:"
doas ls -la "$m/boot" 2>&1 | grep -E 'vmlinuz|initramfs|kernel' | sed 's/^/      /'
echo "  grub.cfg's insmod lines that GRUB's built-in list doesn't have:"
# secureboot::GRUB_MODULES, the modules built into GRUB's signed file.
builtin=" all_video boot btrfs cat chain configfile cryptodisk echo efifwsetup efinet ext2 fat font gcry_rijndael gcry_sha256 gcry_sha512 gettext gfxmenu gfxterm gfxterm_background gzio halt help keystatus loadenv linux ls luks2 minicmd normal part_gpt part_msdos png probe reboot regexp search search_fs_file search_fs_uuid search_label sleep test tpm true video zstd "
doas grep -ho 'insmod [a-z0-9_]*' "$m/boot/grub/grub.cfg" 2>/dev/null | sort -u | while read -r _ mod; do
    case "$builtin" in
        *" $mod "*) ;;
        *) info "insmod $mod (not built in: refused with Secure Boot on)" ;;
    esac
done
echo "  grub.cfg's linux lines:"
doas grep -E '^[[:space:]]*linux' "$m/boot/grub/grub.cfg" 2>/dev/null | head -n 3 | sed 's/^[[:space:]]*/      /'
kver=$(doas ls "$m/lib/modules" 2>/dev/null | sort -V | tail -n 1)
echo "  Module signatures for kernel $kver:"
for mod in virtio_blk virtio_net virtio_pci btrfs; do
    f=$(doas find "$m/lib/modules/$kver" -name "$mod.ko*" 2>/dev/null | head -n 1)
    if [ -z "$f" ]; then info "$mod: built into the kernel (or not there)"
    else info "$mod: signer $(doas chroot "$m" modinfo -k "$kver" -F signer "$mod" 2>/dev/null || echo '?')"; fi
done
info "kernel config: $(doas grep -hE '^CONFIG_(MODULE_SIG_FORCE|MODULE_SIG_ALL|SECURITY_LOCKDOWN_LSM_EARLY|LOCK_DOWN_KERNEL_FORCE_[A-Z]*|EFI_STUB)=' "$m/lib/modules/$kver/build/.config" "$m/boot/config-$kver" 2>/dev/null | sort -u | tr '\n' ' ')"
look "If the installed system doesn't answer, read 'What the installed system will start with' next to the serial port's last lines"
for d in proc sys dev; do doas umount -R "$m/$d" 2>/dev/null; done
doas umount "$m/boot"
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
doas umount "$m"

section "Start the installed system with Secure Boot on"
if doas mount -o subvol=@home "$root" "$m"; then
    doas mkdir -p "$m/tester/.ssh"
    doas cp "$HOME/.ssh/authorized_keys" "$m/tester/.ssh/authorized_keys"
    doas chown -R "${uid:-1000:1000}" "$m/tester/.ssh"
    doas chmod 700 "$m/tester/.ssh"
    doas chmod 600 "$m/tester/.ssh/authorized_keys"
    # This PR's bunny: the installed system's own comes from the released
    # package, which may not have this PR's changes yet.
    doas cp "$BUNNY" "$m/tester/bunny-pr"
    doas chown "${uid:-1000:1000}" "$m/tester/bunny-pr"
    doas chmod 755 "$m/tester/bunny-pr"
    doas umount "$m"
    cat >"$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
sb=$(od -An -t u1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | tr -d ' ')
[ "$sb" = 1 ] && ok "it started with Secure Boot on" || no "it started with Secure Boot on" "SecureBoot variable: ${sb:-unreadable}"
out=$(~/bunny-pr status 2>&1)
case "$out" in *"on, with your own keys (sbctl)"*) ok "bunny status says Secure Boot is on, with your own keys" ;;
    *) no "bunny status says Secure Boot is on, with your own keys" "$(echo "$out" | grep -i secure || echo "$out" | head -n 15)"
       echo "      (/etc/bunny as your user: $(ls -la /etc/bunny 2>&1 | tr '\n' ' '))" ;; esac
echo "      (status's Config line: $(echo "$out" | grep -m1 Config)) (/etc/bunny: $(ls -la /etc/bunny 2>&1 | tr '\n' ' '))"
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume"
lockdown=$(cat /sys/kernel/security/lockdown 2>/dev/null)
echo "      (kernel lockdown: ${lockdown:-not shown})"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with these firmware settings (Secure Boot on); its PASS/FAIL lines follow"
finish
