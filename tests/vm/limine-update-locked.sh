#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: signing the new Limine fails (sbctl refuses): the old one, with its menu locked into it, must stay in both places
# An update of Limine on a computer where the menu is locked into Limine: the
# new one must be locked to the same menu. A signed Limine without that lock
# would start any menu.
#
# `bunny switch` refuses `secure_boot = true` with Limine for now, and without
# it the last step of a switch takes the lock out. So each switch here has to
# stop right after Limine was installed: a made-up package that needs Limine
# first, and then fails to build. That's also a real case: bunny puts the new
# Limine in place even when emerge stopped later.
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
rm -f relock.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config relock.toml --user tester --hostname relock --licenses firmware
status_is "the config is written" 0
sed -i '0,/^packages = \[/s//packages = [\n    "app-crypt\/sbctl",/' relock.toml
ANSWERS='bunny-test-pw-1' broot install --config relock.toml --disk /dev/vdb --yes --no-encrypt \
    --loader limine --user tester --hostname relock --timezone UTC --keymap us --ssh --password-stdin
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

host="$m/etc/bunny/hosts/relock.toml"
package="$m/usr/share/limine/BOOTX64.EFI"
check() { # what, then the command that must succeed
    what=$1; shift
    if "$@"; then pass "$what"; else fail "$what" "$(doas ls -la "$m/boot/EFI/limine" "$m/boot/EFI/BOOT" 2>&1 | tr '\n' ' ')"; fi
}
not() { ! "$@"; }
# An "old" Limine is the same program with one letter changed, so the two can
# be told apart and both start.
is_old() { doas grep -qaF 'No volume contained A Limine' "$1"; }
has_menu_hash() {
    hash=$(doas b2sum "$1/limine.conf" | cut -c1-128)
    [ "${#hash}" = 128 ] && doas grep -qaF "$hash" "$1/BOOTX64.EFI"
}
is_signed() { doas chroot "$m" sbctl verify "${1#"$m"}/BOOTX64.EFI" 2>&1 | grep -q 'is signed'; }
everything() { doas find "$m/boot/EFI" -type f -exec b2sum {} + | sort -k2; }
unchanged() { [ "$(everything)" = "$before" ]; }
nothing_left() { [ -z "$(doas find "$m/boot/EFI" -name '*bunny-new*')" ]; }
# Notes wrap to fit the screen: compare the words, wherever lines break.
says() {
    if printf '%s' "$out" | tr -s ' \n' '  ' | grep -qF -- "$2"; then pass "$1"
    else fail "$1" "expected to see: $2"; show; fi
}

section "An old Limine, with its menu locked into it"
inside sbctl create-keys
status_is "sbctl makes the keys" 0
doas sed -i 's/No volume contained a Limine/No volume contained A Limine/' "$package"
doas sed -i 's/^\[boot\]$/[boot]\nsecure_boot = true/' "$host"
inside bunny boot-menu
status_is "bunny boot-menu works" 0
says "it says the menu is locked" "The menu is locked into Limine"
for folder in "$m/boot/EFI/limine" "$m/boot/EFI/BOOT"; do
    name=${folder#"$m"}
    check "$name has the old Limine" is_old "$folder/BOOTX64.EFI"
    check "$name: its menu is locked into it" has_menu_hash "$folder"
    check "$name: it's signed" is_signed "$folder"
done
# Off again, or the switch refuses. The lock stays until the menu is written.
doas sed -i '/^secure_boot = true$/d' "$host"
before=$(everything)

section "A package that needs Limine first, and then fails"
repo="$m/var/db/repos/bunny-test"
doas mkdir -p "$repo/profiles" "$repo/metadata" "$repo/bunny-test/stops" "$m/etc/portage/repos.conf"
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = /var/db/repos/bunny-test\nauto-sync = no\n' \
    | doas tee "$m/etc/portage/repos.conf/bunny-test.conf" >/dev/null
doas sed -i '0,/^packages = \[/s//packages = [\n    "bunny-test\/stops",/' "$m/etc/bunny/bunny.toml"
check "the config asks for it" doas grep -q '"bunny-test/stops"' "$m/etc/bunny/bunny.toml"

# Installs Limine again through `bunny switch`: a USE flag changes ($1 to $2)
# in the host file. The made-up package needs Limine with that flag, so emerge
# has to install Limine before it gets there and stops.
switch_limine() {
    doas tee "$repo/bunny-test/stops/stops-1.ebuild" >/dev/null <<EOF
EAPI=8
DESCRIPTION="Fails to build, for bunny's own tests"
HOMEPAGE="https://example.org/"
S="\${WORKDIR}"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="amd64"
DEPEND="sys-boot/limine[$2]"
src_compile() { die "stopped on purpose"; }
EOF
    doas sed -i "s/\"$1\"/\"$2\"/" "$host"
    check "the host file says $2" doas grep -q "\"$2\"" "$host"
    inside bunny switch --yes /etc/bunny/bunny.toml
    failed_with_error "the switch stops"
    refuse "no panic" "panicked at"
}

section "Signing the new Limine fails: the old one stays, locked"
doas mv "$m/usr/bin/sbctl" "$m/usr/bin/sbctl.real"
printf '#!/bin/sh\necho "no signing today"\nexit 1\n' | doas tee "$m/usr/bin/sbctl" >/dev/null
doas chmod 755 "$m/usr/bin/sbctl"
switch_limine -uefi-ia32 uefi-ia32
check "emerge installed the new Limine before it stopped" not is_old "$package"
says "the note says what went wrong" "no signing today"
says "and that the old one is still there" "The old one is still"
says "and how to lock the new one by hand" "limine enroll-config /boot/EFI/limine/new.efi"
check "nothing on the EFI partition changed, and nothing is left behind" unchanged
doas mv "$m/usr/bin/sbctl.real" "$m/usr/bin/sbctl"

section "The same again, with a working sbctl"
switch_limine uefi-ia32 -uefi-ia32
says "the note says the new Limine is in place" "Limine itself was updated, so bunny put the new one"
says "and locked" "Its menu is locked into it, as before."
look "how it reads: $(printf '%s' "$out" | grep -A6 'Limine itself was updated' | tr -s ' \n' '  ')"
for folder in "$m/boot/EFI/limine" "$m/boot/EFI/BOOT"; do
    name=${folder#"$m"}
    check "$name has the new Limine" not is_old "$folder/BOOTX64.EFI"
    check "$name: the same menu is locked into it" has_menu_hash "$folder"
    check "$name: it's signed" is_signed "$folder"
done
menus_before=$(printf '%s\n' "$before" | grep 'limine.conf$')
if [ "$(everything | grep 'limine.conf$')" = "$menus_before" ]; then pass "the menus are the ones from before"
else fail "the menus are the ones from before"; fi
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
# Not limine_to_serial: it changes the shared menu, which a locked Limine
# doesn't read.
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
case "$info" in *imine*) ok "the new, locked Limine started it ($info)" ;; *) no "the new, locked Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on; its PASS/FAIL lines follow"
finish
