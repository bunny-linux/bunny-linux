#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: the firmware doesn't have the start (never made, or gone after a firmware update): it must not be in the menu
# `[boot] other_starts`: another start of this computer as an entry in
# Limine's menu. A real install with Limine, then a second start of our own
# in the firmware's list ("Test Start": a second Limine whose kernel options
# say bunny.test=other). Limine's menu is told to pick the new entry by
# itself, and the runner starts the system: if the hand-over works, the
# computer restarts once and comes up from "Test Start".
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

section "With GRUB, bunny check says it's only for Limine"
printf 'packages = []\n[boot]\nother_starts = { Games = "Test Start" }\n' >grub.toml
b check grub.toml
expect "it says so" "other_starts only works with Limine for now"
expect "and what to do instead" "firmware's own boot menu"

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the rest was skipped: run it with tools/test-prs.sh"
    finish
fi

section "A real install, before the other start exists"
firmware_room "before the install"
rm -f other.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config other.toml --user tester --hostname other --licenses free
status_is "the config is written" 0
lines='loader = "limine"\nother_starts = { "Other system" = "Test Start" }'
if grep -q '^\[boot\]' other.toml; then sed -i "/^\[boot\]/a $lines" other.toml
else printf '\n[boot]\n%b\n' "$lines" >>other.toml; fi
b check other.toml
expect "the config is good" "looks good"
ANSWERS='bunny-test-pw-1' broot install --config other.toml --disk /dev/vdb --yes --no-encrypt \
    --loader limine --user tester --hostname other --timezone UTC --keymap us --ssh --password-stdin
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
conf="$m/boot/limine/limine.conf"
menu() { doas cat "$conf" 2>&1; }
menu_has() { if menu | grep -qF "$2"; then pass "$1"; else fail "$1" "$(menu | grep '^/' | tr '\n' ' ')"; fi; }
menu_lacks() { if menu | grep -qF "$2"; then fail "$1" "it's there"; else pass "$1"; fi; }

menu_lacks "a start the firmware doesn't have isn't in the menu" "Other system"
menu_has "the system's own entry is" "/Bunny Linux"
broot plan "$m/etc/bunny/bunny.toml" --root "$m"
# The note wraps to fit the screen: compare the words, wherever lines break.
if printf '%s' "$out" | tr -s ' \n' '  ' | grep -qF 'the firmware has no start called "Test Start"'; then
    pass "the plan says why"
else
    fail "the plan says why" "$(printf '%s' "$out" | grep -A2 '^Note')"
fi

section "The firmware gets a second start"
kernel=$(doas sh -c "ls $m/boot/vmlinuz-*" | grep -v '\.old$' | sort -V | tail -n 1 | sed 's|.*/vmlinuz-||')
cmdline=$(menu | sed -n 's/^ *cmdline: //p' | head -n 1)
doas mkdir -p "$m/boot/EFI/other"
doas cp "$m/boot/EFI/limine/BOOTX64.EFI" "$m/boot/EFI/other/BOOTX64.EFI"
# Limine reads the menu next to its own file first.
doas sh -c "cat > $m/boot/EFI/other/limine.conf" <<CONF
timeout: 1
serial: yes

/The other system
    protocol: linux
    path: boot():/vmlinuz-$kernel
    module_path: boot():/initramfs-$kernel.img
    cmdline: $cmdline bunny.test=other loglevel=6 console=tty0 console=ttyS0,115200
CONF
number() { doas efibootmgr | sed -n 's/^Boot\([0-9A-F]\{4\}\)\*\{0,1\} Test Start.*/\1/p' | head -n 1; }
make_start() {
    order=$(doas efibootmgr | sed -n 's/^BootOrder: //p')
    doas efibootmgr --quiet --create-only --disk /dev/vdb --part "$(cat "/sys/class/block/$(basename "$efi")/partition")" \
        --label "Test Start" --loader '\EFI\other\BOOTX64.EFI'
    doas efibootmgr --quiet --bootorder "$order,$(number)"
}
make_start
if [ -n "$(number)" ]; then pass "the firmware has \"Test Start\", last in its order"; else fail "the firmware has \"Test Start\"" "$(doas efibootmgr)"; fi
broot boot-menu "$m/etc/bunny/bunny.toml" --root "$m"
menu_has "now it's in the menu" "/Other system"
menu_has "and hands over to the firmware's start" "entry: Test Start"
second=$(menu | grep '^/' | sed -n 2p)
if [ "$second" = "/Other system" ]; then pass "right under Bunny Linux"; else fail "right under Bunny Linux" "second: $second"; fi

section "The firmware forgets it (as after a firmware update)"
doas efibootmgr --quiet --bootnum "$(number)" --delete-bootnum
broot boot-menu "$m/etc/bunny/bunny.toml" --root "$m"
menu_lacks "it leaves the menu" "Other system"
menu_has "Bunny Linux stays" "/Bunny Linux"
make_start
broot boot-menu "$m/etc/bunny/bunny.toml" --root "$m"
menu_has "back in the firmware, back in the menu" "/Other system"

section "Start the computer, with the new entry picked"
for d in proc sys dev; do doas umount -R "$m/$d" 2>/dev/null; done
# Test only: Limine picks the second entry by itself, as a person would.
doas sed -i 's/^timeout: .*/timeout: 1\ndefault_entry: 2/' "$conf"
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
if grep -q 'bunny.test=other' /proc/cmdline; then ok "picking the entry started the other start"
else no "picking the entry started the other start" "$(cat /proc/cmdline)"; fi
vars=/sys/firmware/efi/efivars
now=$(od -An -t x2 -j4 -N2 "$vars"/BootCurrent-* 2>/dev/null | tr -d ' ' | tr 'a-f' 'A-F')
name=$(tail -c +11 "$vars/Boot$now"-* 2>/dev/null | tr -d '\000' | tr -cd '[:print:]' | cut -c1-10)
if [ "$name" = "Test Start" ]; then ok "the firmware itself started it (Boot$now)"
else no "the firmware itself started it" "Boot$now: $name"; fi
if ls "$vars"/BootNext-* >/dev/null 2>&1; then no "only this one time (the next start is Bunny Linux)" "BootNext is still set"
else ok "only this one time (the next start is Bunny Linux)"; fi
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test (its PASS/FAIL lines follow)"
finish
