#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: b2sum fails after a startup image changed; the old menu must stay whole
# With `[boot] secure_boot`, every kernel and startup image in Limine's menu
# has its hash behind it. Are they right, do they follow a changed file, and
# does the real Limine accept them when it's strict?
#
# bunny doesn't lock the menu into Limine yet (a switch still refuses
# `secure_boot = true` with Limine), so this test does that part by hand:
# `limine enroll-config`, then sbctl's signature. After that Limine refuses
# any file without the right hash, and the runner starts the installed
# system that way, with Secure Boot on.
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
rm -f hashes.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config hashes.toml --user tester --hostname hashes --licenses firmware
status_is "the config is written" 0
sed -i '0,/^packages = \[/s//packages = [\n    "app-crypt\/sbctl",/' hashes.toml
ANSWERS='bunny-test-pw-1' broot install --config hashes.toml --disk /dev/vdb --yes --no-encrypt \
    --loader limine --user tester --hostname hashes --timezone UTC --keymap us --ssh --password-stdin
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
# An install finishes even when its first switch doesn't (a server that
# doesn't answer, say). Without that switch there's no sbctl and no
# going-back entry, so nothing below would mean anything (December 30).
if doas test -x "$m/usr/bin/sbctl" || doas test -x "$m/usr/sbin/sbctl"; then
    pass "the install's first switch worked (sbctl is there)"
else
    fail "the install's first switch worked (sbctl is there)" "it isn't, so the rest wasn't tested; the end of the install:"
    printf '%s\n' "$out" | tail -n 120 | sed 's/^/      | /'
    finish
fi
# (Not called $conf: limine_to_serial, from limine-start.sh, sets that one.)
menu_file=/boot/limine/limine.conf
menu() { doas cat "$m$menu_file"; }
# The files the menu starts, one per line, with their hashes if they have any.
listed() { menu | sed -n 's|^ *\(module_\)\{0,1\}path: boot():||p'; }
# Every file in the menu, compared with what b2sum says about it now.
check_hashes() {
    wrong=""
    for entry in $(listed); do
        file=${entry%%#*}
        real=$(doas b2sum "$m/boot$file" | cut -d' ' -f1)
        [ "$entry" = "$file#$real" ] || wrong="$wrong $file"
    done
    if [ -n "$(listed)" ] && [ -z "$wrong" ]; then pass "$1"; else fail "$1" "not right for:${wrong:- (an empty menu)}"; fi
}

section "Without the setting there are no hashes"
if listed | grep -q '#'; then fail "the menu has no hashes" "$(listed)"; else pass "the menu has no hashes"; fi

section "With secure_boot = true, every file has one"
host=/etc/bunny/hosts/hashes.toml
doas sed -i 's/^\[boot\]$/[boot]\nsecure_boot = true/' "$m$host"
if doas grep -q '^secure_boot = true' "$m$host"; then pass "the host file asks for Secure Boot"
else fail "the host file asks for Secure Boot" "$(doas grep -n -A3 boot "$m$host")"; fi
said=$(inside bunny boot-menu); code=$?
status_is "bunny boot-menu works" 0
[ "$code" = 0 ] || printf '%s\n' "$said" | sed 's/^/      | /'
check_hashes "each kernel and startup image has the right hash"
if listed | grep -q '^/bunny/files/.*#'; then pass "the going-back entries too"
else fail "the going-back entries too" "$(listed | cut -c1-80)"; fi
said=$(inside bunny plan)
case "$said" in *"works with GRUB for now"*) pass "a switch still refuses the setting with Limine" ;;
    *) fail "a switch still refuses the setting with Limine" "$(printf '%s' "$said" | tail -n 3)" ;; esac

section "A startup image that changed, and a b2sum that fails"
image=$(doas sh -c "ls $m/boot/initramfs-*.img" | head -n 1)
doas cp "$image" "$m/root/image-before"
doas sh -c "echo changed >> '$image'"
doas mkdir -p "$m/root/broken"
printf '#!/bin/sh\nexit 1\n' | doas tee "$m/root/broken/b2sum" >/dev/null
doas chmod 755 "$m/root/broken/b2sum"
before=$(menu)
said=$(inside env PATH="/root/broken:/usr/sbin:/usr/bin:/sbin:/bin" bunny boot-menu); code=$?
if [ "$code" != 0 ]; then pass "bunny boot-menu says it failed"; else fail "bunny boot-menu says it failed" "exit 0"; fi
case "$said" in *"Couldn't work out the hash of /boot/"*"left as it was"*) pass "it says why, and that the menu stays" ;;
    *) fail "it says why, and that the menu stays" "$said" ;; esac
if [ "$(menu)" = "$before" ]; then pass "the old menu is still there, whole"; else fail "the old menu is still there, whole" "it changed"; fi

hook=/etc/kernel/postinst.d/91-bunny-limine.install
inside "$hook" >/dev/null
check_hashes "the kernel-install hook gives the changed image its new hash"
doas cp "$m/root/image-before" "$image"
inside "$hook" >/dev/null
check_hashes "and the first one again once it's back"

section "Lock the menu into Limine by hand, and sign it"
# The start's lines on the serial port: this changes the menu, so it comes
# before the menu's own hash is taken.
doas umount "$m/boot"
limine_to_serial "$efi"
network_to_serial "$root"
doas mount "$efi" "$m/boot"
check_hashes "the hashes are still right"
said=$(inside sbctl create-keys); code=$?
status_is "sbctl makes the keys" 0
sum=$(doas b2sum "$m$menu_file" | cut -d' ' -f1)
locked=yes
for f in EFI/limine/BOOTX64.EFI EFI/BOOT/BOOTX64.EFI; do
    if said=$(inside limine enroll-config "/boot/$f" "$sum"); then pass "/boot/$f has the menu's hash"
    else fail "/boot/$f has the menu's hash" "$said"; locked=no; fi
    if said=$(inside sbctl sign -s "/boot/$f"); then pass "/boot/$f is signed"
    else fail "/boot/$f is signed" "$said"; fi
done
if said=$(inside sbctl enroll-keys --microsoft); then pass "the keys go into this VM's firmware (Microsoft's kept)"
else fail "the keys go into this VM's firmware (Microsoft's kept)" "$said"; fi
firmware_room "after the keys"

section "Start the installed system with Secure Boot on"
if [ "$locked" = no ]; then
    # Limine wouldn't check anything, so a start would pass and prove nothing.
    fail "the start checks the hashes" "not started: the menu isn't locked into Limine"
    finish
fi
for d in proc sys dev; do doas umount -R "$m/$d" 2>/dev/null; done
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
doas umount "$m/boot"
doas umount "$m"
limine_start_info "$efi"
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
case "$info" in *imine*) ok "Limine started it, with the menu locked in ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on and Limine strict; its PASS/FAIL lines follow"
finish
