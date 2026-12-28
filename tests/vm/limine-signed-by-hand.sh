#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: a driver without a signature (what NVIDIA's is) with Secure Boot on
# Does a computer that starts with Limine start with Secure Boot on, when
# only Limine itself is signed, by hand, with your own keys? And does its
# kernel then still load a driver nobody signed, like NVIDIA's?
#
# bunny doesn't do this itself yet (it refuses `secure_boot = true` with
# Limine). This proves the by-hand way before anyone tries it on a laptop
# that has both Bunny's start and the Fortnite one, where switching Secure
# Boot on and off for each is the annoying part.
#
# A real install with Limine, sbctl's own keys, both copies of Limine
# signed, the keys put into this VM's firmware; then the runner starts the
# installed system with those firmware settings, so with Secure Boot on.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
. "$HOME/limine-start.sh"

broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}
info() { printf '      %s\n' "$@"; }

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A real install with Limine, and sbctl"
firmware_room "before the install"
rm -f signed.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config signed.toml --user tester --hostname signed --licenses firmware
status_is "the config is written" 0
sed -i '0,/^packages = \[/s//packages = [\n    "app-crypt\/sbctl",/' signed.toml
grep -q '"app-crypt/sbctl"' signed.toml && pass "sbctl is in the config" ||
    fail "sbctl is in the config" "$(grep -n -A3 '^packages' signed.toml)"
ANSWERS='bunny-test-pw-1' broot install --config signed.toml --disk /dev/vdb --yes --no-encrypt \
    --loader limine --user tester --hostname signed --timezone UTC --keymap us --ssh --password-stdin
status_is "the install finishes" 0
expect "it's installed" "✓ Bunny Linux is installed on /dev/vdb."
refuse "no panic" "panicked at"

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
for d in proc sys dev; do doas mount --rbind "/$d" "$m/$d"; doas mount --make-rslave "$m/$d"; done
inside() { doas chroot "$m" "$@" 2>&1; }

section "Your own keys, and only Limine signed with them"
said=$(inside sbctl create-keys); code=$?
status_is "sbctl makes the keys" 0
for f in EFI/limine/BOOTX64.EFI EFI/BOOT/BOOTX64.EFI; do
    said=$(inside sbctl sign -s "/boot/$f"); code=$?
    if [ "$code" = 0 ]; then pass "/boot/$f is signed"; else fail "/boot/$f is signed" "$said"; fi
done
echo "  sbctl verify (the kernel isn't signed with these keys: Limine loads it, not the firmware):"
inside sbctl verify | sed 's/^/      /' | head -n 12
info "Limine: $(inside sh -c 'ls -d /var/db/pkg/sys-boot/limine-*' | sed 's|.*/||')"

said=$(inside sbctl enroll-keys --microsoft); code=$?
if [ "$code" = 0 ]; then pass "the keys go into this VM's firmware (Microsoft's kept)"
else fail "the keys go into this VM's firmware (Microsoft's kept)" "$said"; fi
firmware_room "after the keys"

section "A driver nobody signed, for the start to try"
# What NVIDIA's driver is to the kernel: a module without a signature. One
# of the kernel's own small ones, with its signature cut off (strip drops
# what's appended to the file).
kver=$(doas ls "$m/lib/modules" | sort -V | tail -n 1)
f=""
for name in dummy ifb netconsole; do
    f=$(doas find "$m/lib/modules/$kver/kernel" -name "$name.ko*" 2>/dev/null | head -n 1)
    [ -n "$f" ] && break
done
if [ -z "$f" ]; then
    fail "a small driver to try" "none of dummy, ifb and netconsole is a module of kernel $kver"
else
    doas cp "$f" "$m/root/"
    copy="/root/$(basename "$f")"
    case "$copy" in
        *.xz) inside unxz -f "$copy"; copy=${copy%.xz} ;;
        *.zst) inside unzstd -q --rm -f "$copy"; copy=${copy%.zst} ;;
        *.gz) inside gunzip -f "$copy"; copy=${copy%.gz} ;;
    esac
    info "$name as the kernel came: signer '$(inside modinfo -F signer "$copy")'"
    inside strip --strip-debug "$copy"
    signer=$(inside modinfo -F signer "$copy")
    if [ -z "$signer" ]; then pass "$name has no signature now"; else fail "$name has no signature now" "signer: $signer"; fi
    # Loaded by root at the end of the start (OpenRC's local service); the
    # check below reads what it wrote.
    doas sh -c "cat > '$m/etc/local.d/bunny-test-module.start'" <<START
#!/bin/sh
{
    said=\$(insmod "$copy" 2>&1) && echo "loaded" || echo "refused: \$said"
    dmesg | grep -i -E 'lockdown|signature|taint|$name' | tail -n 8
} > /var/tmp/bunny-test-module 2>&1
chmod 644 /var/tmp/bunny-test-module
START
    doas chmod 755 "$m/etc/local.d/bunny-test-module.start"
fi
info "kernel config: $(doas grep -hE '^CONFIG_(MODULE_SIG|MODULE_SIG_FORCE|SECURITY_LOCKDOWN_LSM|SECURITY_LOCKDOWN_LSM_EARLY|LOCK_DOWN[A-Z_]*)=' "$m/lib/modules/$kver/build/.config" "$m/boot/config-$kver" 2>/dev/null | sort -u | tr '\n' ' ')"

section "Start the installed system with Secure Boot on"
for d in proc sys dev; do doas umount -R "$m/$d" 2>/dev/null; done
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
doas umount "$m/boot"
doas umount "$m"
limine_start_info "$efi"
limine_to_serial "$efi"
network_to_serial "$root"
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
info=$(cat /sys/firmware/efi/efivars/LoaderInfo-* 2>/dev/null | tr -d '\000' | tr -cd '[:print:]')
case "$info" in *imine*) ok "Limine started it ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume"
echo "      (kernel lockdown: $(cat /sys/kernel/security/lockdown 2>/dev/null || echo 'not shown'))"
for _ in 1 2 3 4 5 6; do [ -s /var/tmp/bunny-test-module ] && break; sleep 5; done
result=$(cat /var/tmp/bunny-test-module 2>/dev/null)
case "$result" in
    loaded*) ok "the kernel loads a driver without a signature (what NVIDIA's is)" ;;
    *) no "the kernel loads a driver without a signature (what NVIDIA's is)" "$(echo "${result:-nothing was written}" | head -n 1)" ;;
esac
echo "$result" | sed 's/^/      | /'
out=$(bunny status 2>&1)
echo "      status: $(echo "$out" | grep -i -A2 'secure boot' | tr '\n' ' ')"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on; its PASS/FAIL lines follow"
finish
