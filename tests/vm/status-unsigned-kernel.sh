#!/bin/sh
# needs: spare-disk
# changes: firmware
# failure case: a kernel in /boot that isn't signed with your key (copied in with its signature cut off) gets a ⚠ in bunny status, naming it, with the command that signs it; the signed kernel next to it isn't named
# Fix 14: with Secure Boot on, `bunny status` warns about a kernel the
# firmware won't start. The same real install as secure-boot-vm.sh (a
# config with `[boot] secure_boot = true`, then `bunny secure-boot enroll`
# into this VM's firmware), plus one more kernel in the installed system's
# /boot: a copy of its own kernel with the signature cut off, as plain
# `emerge` or a failed signing would leave it. The runner then starts the
# installed system with Secure Boot on, and `bunny status` there, as your
# user, must name that copy and the command that signs it.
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

section "Secure Boot off: no warning about kernels"
b status
refuse "status doesn't warn about kernels with Secure Boot off" "in /boot isn't signed with your key"
refuse "nor about several" "in /boot aren't signed with your key"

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
refuse "no panic" "panicked at"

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
for d in proc sys dev; do doas mount --rbind "/$d" "$m/$d"; done
broot secure-boot enroll --root "$m" --yes
status_is "enroll finishes" 0
expect "it says the keys are in" "✓ Your keys are in the firmware (Microsoft's kept)."
show

section "One more kernel in /boot, not signed with your key"
# A copy of the installed kernel with its certificate table emptied: the
# same file, unsigned. Named to sort before the real one, so it isn't
# "the newest kernel" (no restart reminder) and the boot menu, already
# written, doesn't list it: the system still starts with the signed one.
real=$(doas ls "$m/boot" | grep '^vmlinuz-' | grep -v '\.old$' | sort -V | tail -n 1)
unsigned=vmlinuz-6.0.0-unsigned-test
if [ -z "$real" ]; then
    fail "the installed system has a kernel in /boot" "$(doas ls "$m/boot" 2>&1 | tr '\n' ' ')"
else
    pass "the installed system has a kernel in /boot ($real)"
    doas cp "$m/boot/$real" "$m/boot/$unsigned"
    said=$(doas python3 - "$m/boot/$unsigned" <<'PY' 2>&1
import struct, sys
path = sys.argv[1]
data = bytearray(open(path, "rb").read())
pe = struct.unpack_from("<I", data, 0x3C)[0]
optional = pe + 24
magic = struct.unpack_from("<H", data, optional)[0]
directories = optional + (112 if magic == 0x20B else 96)
entry = directories + 4 * 8
offset, size = struct.unpack_from("<II", data, entry)
if size == 0:
    print("it had no signature")
else:
    struct.pack_into("<II", data, entry, 0, 0)
    del data[offset:offset + size]
    open(path, "wb").write(bytes(data))
    print("signature cut off")
PY
)
    echo "      ($said)"
    case "$said" in
        "signature cut off"|"it had no signature") pass "the copy has no signature" ;;
        *) fail "the copy has no signature" "$said" ;;
    esac
    echo "  sbctl verify (inside the installed system):"
    doas chroot "$m" sbctl verify 2>&1 | sed 's/^/      /' | head -n 12
fi
# On a Bunny install /boot (the EFI partition) is root's only, so the
# kernels can only be checked as root. For this test only, the installed
# system's tester may run bunny as root without a password (doas or sudo,
# whichever the installed system uses).
if doas test -f "$m/etc/doas.conf"; then
    echo "permit nopass tester as root cmd bunny" | doas tee -a "$m/etc/doas.conf" >/dev/null
fi
if doas test -d "$m/etc/sudoers.d"; then
    echo "tester ALL=(root) NOPASSWD: /usr/bin/bunny, /usr/local/bin/bunny" |
        doas tee "$m/etc/sudoers.d/zz-bunny-test" >/dev/null
    doas chmod 440 "$m/etc/sudoers.d/zz-bunny-test"
fi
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
    {
        echo "# user: tester"
        echo "real=$real"
    } >"$HOME/boot-check.sh"
    cat >>"$HOME/boot-check.sh" <<'CHECK'
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
gap() { echo "LOOK  $1"; }
unsigned=vmlinuz-6.0.0-unsigned-test
sb=$(od -An -t u1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | tr -d ' ')
[ "$sb" = 1 ] && ok "it started with Secure Boot on" || no "it started with Secure Boot on" "SecureBoot variable: ${sb:-unreadable}"
# As your user: /boot is root's only, so status can't look, and says so.
out=$(bunny status 2>&1)
printf '%s\n' "$out" | sed -n '/Secure Boot/,$p' | sed 's/^/      | /'
if ls /boot >/dev/null 2>&1; then
    gap "/boot can be read as your user here, so status looked at the kernels without root"
else
    case "$out" in *"/boot can only be read as root. To check it too:"*)
        ok "as your user, status says the kernels weren't checked and how to check them" ;;
        *) no "as your user, status says the kernels weren't checked and how to check them" ;; esac
fi
# As root: the unsigned copy is named, with the command that signs it.
if command -v doas >/dev/null && doas -n bunny --version >/dev/null 2>&1; then
    out=$(doas -n bunny status 2>&1)
else
    out=$(sudo -n bunny status 2>&1)
fi
sbpart=$(printf '%s\n' "$out" | sed -n '/Secure Boot/,/sbctl verify/p')
printf '%s\n' "$sbpart" | sed 's/^/      | /'
case "$out" in *"⚠ Secure Boot   on, but 1 kernel in /boot isn't signed with your key:"*)
    ok "status warns that a kernel in /boot isn't signed with your key" ;;
    *) no "status warns that a kernel in /boot isn't signed with your key" "$(printf '%s\n' "$out" | tail -n 12 | tr '\n' '|')" ;; esac
case "$sbpart" in *"$unsigned"*) ok "it names the unsigned kernel" ;;
    *) no "it names the unsigned kernel" ;; esac
case "$sbpart" in *"sbctl sign -s /boot/$unsigned"*) ok "it gives the command that signs it" ;;
    *) no "it gives the command that signs it" ;; esac
case "$sbpart" in *"$real "*|*"$real,"*|*"$real
"*) no "the signed kernel ($real) isn't named" ;;
    *) ok "the signed kernel ($real) isn't named" ;; esac
case "$out" in *"Things marked ⚠ or ✗ need a look"*) ok "status doesn't say everything is in order" ;;
    *) no "status doesn't say everything is in order" ;; esac
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on; its PASS/FAIL lines follow"
finish
