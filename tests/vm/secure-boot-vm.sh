#!/bin/sh
# needs: spare-disk
# changes: firmware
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
if grep -q '^\[boot\]' sb.toml; then
    sed -i '/^\[boot\]/a secure_boot = true' sb.toml
else
    printf '\n[boot]\nsecure_boot = true\n' >>sb.toml
fi
ANSWERS='bunny-test-pw-1' broot install --config sb.toml --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname secure --timezone UTC --keymap us --password-stdin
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
    doas umount "$m"
    cat >"$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
sb=$(od -An -t u1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | tr -d ' ')
[ "$sb" = 1 ] && ok "it started with Secure Boot on" || no "it started with Secure Boot on" "SecureBoot variable: ${sb:-unreadable}"
out=$(bunny status 2>&1)
case "$out" in *"on, with your own keys (sbctl)"*) ok "bunny status says Secure Boot is on, with your own keys" ;;
    *) no "bunny status says Secure Boot is on, with your own keys" "$(echo "$out" | grep -i secure)" ;; esac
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
