#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: signing fails after a startup image changed; and the power goes while Limine is replaced
# With `[boot] secure_boot` and your own keys, `bunny boot-menu` locks the
# menu into both copies of Limine and signs them. Does each copy get its own
# menu, with that menu's hash in the program? Does everything stay as it was
# when sbctl fails?
#
# Then the real start, with Secure Boot on, as a power cut halfway would
# leave it: Limine's first copy has no program. The firmware has to go on to
# the other copy, and that one has to accept what bunny locked into it. The
# shared menu is changed by hand before that, so a Limine that reads that
# one, and not its own, refuses to start.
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
rm -f lock.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config lock.toml --user tester --hostname lock --licenses firmware
status_is "the config is written" 0
sed -i '0,/^packages = \[/s//packages = [\n    "app-crypt\/sbctl",/' lock.toml
ANSWERS='bunny-test-pw-1' broot install --config lock.toml --disk /dev/vdb --yes --no-encrypt \
    --loader limine --user tester --hostname lock --timezone UTC --keymap us --ssh --password-stdin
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
shared=$m/boot/limine/limine.conf
first=$m/boot/EFI/limine
other=$m/boot/EFI/BOOT

# Each copy: its own menu, the same as the shared one, and that menu's hash
# in the program (as text), which is signed with these keys.
check_locked() {
    for folder in "$first" "$other"; do
        name=${folder#"$m"}
        if doas cmp -s "$shared" "$folder/limine.conf"; then pass "$1: $name has the menu"
        else fail "$1: $name has the menu" "$(doas ls -la "$folder" 2>&1 | tr '\n' ' ')"; fi
        sum=$(doas b2sum "$folder/limine.conf" | cut -d' ' -f1)
        if [ -n "$sum" ] && doas grep -a -q "$sum" "$folder/BOOTX64.EFI"; then pass "$1: its hash is in $name's Limine"
        else fail "$1: its hash is in $name's Limine"; fi
        # A path sbctl doesn't keep in its list, so it's asked about this one file.
        said=$(inside sbctl verify "$name/BOOTX64.EFI")
        case "$said" in *"is signed"*) pass "$1: $name's Limine is signed" ;;
            *) fail "$1: $name's Limine is signed" "$said" ;; esac
    done
}
everything() { doas find "$first" "$other" -type f -exec b2sum {} + | sort -k2; }

section "secure_boot = true, without keys: nothing is locked"
host=/etc/bunny/hosts/lock.toml
doas sed -i 's/^\[boot\]$/[boot]\nsecure_boot = true/' "$m$host"
if doas grep -q '^secure_boot = true' "$m$host"; then pass "the host file asks for Secure Boot"
else fail "the host file asks for Secure Boot" "$(doas grep -n -A3 boot "$m$host")"; fi
before=$(everything)
said=$(inside bunny boot-menu); code=$?
status_is "bunny boot-menu works" 0
case "$said" in *"locked into Limine"*) fail "it doesn't say the menu is locked" "$said" ;; *) pass "it doesn't say the menu is locked" ;; esac
if [ "$(everything)" = "$before" ]; then pass "Limine is left alone"; else fail "Limine is left alone"; fi

section "With keys, the menu is locked into both copies"
said=$(inside sbctl create-keys); code=$?
status_is "sbctl makes the keys" 0
said=$(inside bunny boot-menu); code=$?
status_is "bunny boot-menu works" 0
[ "$code" = 0 ] || printf '%s\n' "$said" | sed 's/^/      | /'
case "$said" in *"The menu is locked into Limine, signed with your Secure Boot key."*) pass "it says so" ;;
    *) fail "it says so" "$said" ;; esac
check_locked "locked"
before=$(everything)
inside bunny boot-menu >/dev/null
if [ "$(everything)" = "$before" ]; then pass "once more changes nothing"; else fail "once more changes nothing"; fi
said=$(inside bunny plan)
case "$said" in *"works with GRUB for now"*) pass "a switch still refuses the setting with Limine" ;;
    *) fail "a switch still refuses the setting with Limine" "$(printf '%s' "$said" | tail -n 3)" ;; esac

section "A startup image that changed, and an sbctl that fails"
image=$(doas sh -c "ls $m/boot/initramfs-*.img" | head -n 1)
doas cp "$image" "$m/root/image-before"
doas sh -c "echo changed >> '$image'"
doas mkdir -p "$m/root/broken"
printf '#!/bin/sh\necho "no key for you"\nexit 1\n' | doas tee "$m/root/broken/sbctl" >/dev/null
doas chmod 755 "$m/root/broken/sbctl"
said=$(inside env PATH="/root/broken:/usr/sbin:/usr/bin:/sbin:/bin" bunny boot-menu); code=$?
if [ "$code" != 0 ]; then pass "bunny boot-menu says it failed"; else fail "bunny boot-menu says it failed" "exit 0"; fi
case "$said" in *"couldn't be locked"*"no key for you"*"still has the menu from before"*"bunny boot-menu"*) pass "it says why, and what to run" ;;
    *) fail "it says why, and what to run" "$said" ;; esac
look "how it reads: $(printf '%s' "$said" | tr '\n' ' ')"
if [ "$(everything)" = "$before" ]; then pass "both copies are as they were, with nothing left behind"
else fail "both copies are as they were, with nothing left behind" "$(everything | cut -c1-12,129-)"; fi
inside /etc/kernel/postinst.d/91-bunny-limine.install >/dev/null
check_locked "after the kernel-install hook"
doas cp "$m/root/image-before" "$image"
inside bunny boot-menu >/dev/null
check_locked "with the first image back"

section "The setting off again, and on"
doas sed -i 's/^secure_boot = true/secure_boot = false/' "$m$host"
inside bunny boot-menu >/dev/null
if doas test -e "$first/limine.conf" || doas test -e "$other/limine.conf"; then fail "no copy has its own menu any more"
else pass "no copy has its own menu any more"; fi
doas sed -i 's/^secure_boot = false/secure_boot = true/' "$m$host"
inside bunny boot-menu >/dev/null
check_locked "on again"

section "The power goes while Limine's first copy is replaced"
if said=$(inside sbctl enroll-keys --microsoft); then pass "the keys go into this VM's firmware (Microsoft's kept)"
else fail "the keys go into this VM's firmware (Microsoft's kept)" "$said"; fi
firmware_room "after the keys"
# As bunny leaves it after its first step.
doas mv "$first/BOOTX64.EFI" "$first/.BOOTX64.EFI.bunny-old"
inside bunny boot-menu >/dev/null
check_locked "the next bunny boot-menu puts it back"
doas mv "$first/BOOTX64.EFI" "$first/.BOOTX64.EFI.bunny-old"
doas sed -i 's/^timeout: .*/timeout: 1/' "$shared"
if doas cmp -s "$shared" "$other/limine.conf"; then fail "the shared menu isn't the locked one now"
else pass "the shared menu isn't the locked one now"; fi

section "Start the installed system with Secure Boot on"
for d in proc sys dev; do doas umount -R "$m/$d" 2>/dev/null; done
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
doas umount "$m/boot"
doas umount "$m"
limine_start_info "$efi"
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
case "$info" in *imine*) ok "Limine started it, from the copy that was whole ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on, from the other copy of Limine; its PASS/FAIL lines follow"
finish
