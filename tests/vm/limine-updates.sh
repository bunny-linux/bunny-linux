#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: signing the new Limine fails (sbctl refuses): the old, signed one must stay in both places, with nothing half-written next to it
# An update of Limine reaches the EFI partition, where the computer starts
# it, and it's signed again when the old one was signed with your own keys.
#
# A real install with Limine. Both copies on the EFI partition are replaced
# by an "old" Limine (the same program with one letter changed, so they can
# be told apart and both start), signed with sbctl's own keys. Then `bunny
# switch` inside the installed system installs Limine again (a USE flag
# changes), once with an sbctl that fails and once with the real one. A
# third program next to them stands for the Guide's Fortnite start: it must
# never change. In the end the runner starts the system with Secure Boot on.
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

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A real install with Limine, and sbctl"
firmware_room "before the install"
rm -f updates.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config updates.toml --user tester --hostname updates --licenses firmware
status_is "the config is written" 0
sed -i '0,/^packages = \[/s//packages = [\n    "app-crypt\/sbctl",/' updates.toml
ANSWERS='bunny-test-pw-1' broot install --config updates.toml --disk /dev/vdb --yes --no-encrypt \
    --loader limine --user tester --hostname updates --timezone UTC --keymap us --ssh --password-stdin
status_is "the install finishes" 0
expect "it's installed" "✓ Bunny Linux is installed on /dev/vdb."
refuse "no panic" "panicked at"
[ "$code" = 0 ] || finish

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
if ! doas mount -o subvol=@ "$root" "$m"; then
    fail "the installed system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
# Runs a command inside the installed system as root ($out and $code, like b).
inside() {
    # shellcheck disable=SC2034
    out=$(doas chroot "$m" "$@" 2>&1 </dev/null)
    # shellcheck disable=SC2034
    code=$?
    return 0
}
# As the installer does: the network's settings, /proc and the rest, then
# the installed system's own fstab (/boot, the snapshots).
doas cp --dereference /etc/resolv.conf "$m/etc/"
doas mount --types proc /proc "$m/proc"
for d in sys dev; do doas mount --rbind "/$d" "$m/$d" && doas mount --make-rslave "$m/$d"; done
doas mount -t tmpfs -o mode=0755,nosuid,nodev tmpfs "$m/run" && doas mkdir -p "$m/run/lock" "$m/run/udev" \
    && doas mount --bind /run/udev "$m/run/udev"
inside mount -a -t btrfs,vfat
if doas mountpoint -q "$m/.snapshots" && doas mountpoint -q "$m/boot"; then
    pass "the installed system's own mounts are in place (snapshots, /boot)"
else
    fail "the installed system's own mounts are in place (snapshots, /boot)" "$out"
    finish
fi

main="$m/boot/EFI/limine/BOOTX64.EFI"
fallback="$m/boot/EFI/BOOT/BOOTX64.EFI"
other="$m/boot/EFI/cachyos-eac/BOOTX64.EFI"
new="$m/usr/share/limine/BOOTX64.EFI"
sum() { doas sha256sum "$1" 2>/dev/null | cut -d' ' -f1; }
is_old() { doas grep -qaF 'No volume contained A Limine' "$1"; }
# Signed with this system's own key, by sbctl's own check.
is_signed() { doas chroot "$m" sbctl verify 2>&1 | grep -F "${1#"$m"} " | grep -q '✓'; }
check() { # what, then the command that must succeed
    what=$1; shift
    if "$@"; then pass "$what"; else fail "$what" "$(doas ls -la "$m/boot/EFI/limine" "$m/boot/EFI/BOOT" 2>&1 | tr '\n' ' ')"; fi
}
not() { ! "$@"; }
# The same file as before, by its checksum.
same() { [ "$(sum "$1")" = "$2" ]; }
nothing_left() { [ -z "$(doas find "$m/boot/EFI" -name '*bunny-new*')" ]; }
# Notes wrap to fit the screen: compare the words, wherever lines break.
says() {
    if printf '%s' "$out" | tr -s ' \n' '  ' | grep -qF -- "$2"; then pass "$1"
    else fail "$1" "expected to see: $2"; show; fi
}

section "An old Limine in both places, signed with your own keys"
inside sbctl create-keys
status_is "sbctl makes the keys" 0
for f in "$main" "$fallback"; do
    doas sed -i 's/No volume contained a Limine/No volume contained A Limine/' "$f"
    inside sbctl sign -s "${f#"$m"}"
    check "${f#"$m"} is the old one" is_old "$f"
    check "${f#"$m"} is signed" is_signed "$f"
done
check "the package's own file is the new one" not is_old "$new"
doas mkdir -p "${other%/*}"
doas cp "$new" "$other"
old_main=$(sum "$main"); old_fallback=$(sum "$fallback"); old_other=$(sum "$other")

# Installs Limine again through `bunny switch`: a USE flag changes ($1 to
# $2) in the host file, so emerge builds it once more.
host="$m/etc/bunny/hosts/updates.toml"
switch_limine() {
    doas sed -i "s/\"$1\"/\"$2\"/" "$host"
    check "the host file says $2" doas grep -q "\"$2\"" "$host"
    inside bunny switch --yes /etc/bunny/bunny.toml
    refuse "no panic" "panicked at"
}

section "Signing the new one fails: the old one stays"
doas mv "$m/usr/bin/sbctl" "$m/usr/bin/sbctl.real"
printf '#!/bin/sh\necho "no signing today"\nexit 1\n' | doas tee "$m/usr/bin/sbctl" >/dev/null
doas chmod 755 "$m/usr/bin/sbctl"
switch_limine -uefi-ia32 uefi-ia32
status_is "the switch itself finishes" 0
says "the note says what went wrong" "no signing today"
says "and that the old one is still there" "The old one is still"
check "Limine's own place still has the old one" same "$main" "$old_main"
check "so does the fallback" same "$fallback" "$old_fallback"
check "nothing half-written is left" nothing_left
doas mv "$m/usr/bin/sbctl.real" "$m/usr/bin/sbctl"

section "The same again, with a working sbctl"
switch_limine uefi-ia32 -uefi-ia32
status_is "the switch finishes" 0
says "the note says the new Limine is in place" "Limine itself was updated, so bunny put the new one"
says "and signed" "signed with your Secure Boot keys"
for f in "$main" "$fallback"; do
    check "${f#"$m"} is the new one" not is_old "$f"
    check "${f#"$m"} is signed" is_signed "$f"
done
check "the other start's file was never touched" same "$other" "$old_other"
saved=$(doas find "$m/var/lib/bunny/backups" -path '*limine-boot-code/EFI/limine/BOOTX64.EFI' | sort | tail -n 1)
if [ -n "$saved" ] && [ "$(sum "$saved")" = "$old_main" ]; then pass "the old one is in the backup folder"
else fail "the old one is in the backup folder" "${saved:-none}"; fi
check "nothing temporary is left" nothing_left

inside sbctl enroll-keys --microsoft
if [ "$code" = 0 ]; then pass "the keys go into this VM's firmware (Microsoft's kept)"
else fail "the keys go into this VM's firmware (Microsoft's kept)" "$out"; fi
firmware_room "after the keys"

section "Start it with Secure Boot on"
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
for d in proc sys dev run; do doas umount -R "$m/$d" 2>/dev/null; done
doas umount -R "$m"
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
case "$info" in *imine*) ok "the new Limine started it ($info)" ;; *) no "the new Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on; its PASS/FAIL lines follow"
finish
