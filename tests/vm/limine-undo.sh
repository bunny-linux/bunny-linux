#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# needs: file tests/vm/helpers/start-network.sh
# Limine's "Undo the last change" and "Earlier versions": a real install
# with --loader limine (the installer turns the undo entry on, and its first
# switch takes a generation), checks of the menu and the kernel copies it
# points at, then the runner starts the installed system *through "Undo the
# last change"* (picked with Limine's one-shot EFI variable) and checks the
# undo happened.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
# Shows how far a start that stops got (tests/vm/helpers/limine-start.sh).
. "$HOME/limine-start.sh"
# The network at the end of the start (tests/vm/helpers/start-network.sh).
. "$HOME/start-network.sh"

broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

section "A real install onto the spare disk, with Limine"
firmware_room "before the install"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt --loader limine \
    --user tester --hostname undo --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
refuse "no note that the undo entry is missing" "isn't in Limine's menu yet"

doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
doas mkdir -p /mnt/esp /mnt/installed
if [ -z "$efi" ] || ! doas mount -o ro "$efi" /mnt/esp; then
    fail "the EFI partition mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi

section "The menu"
menu=$(doas cat /mnt/esp/limine/limine.conf 2>&1)
case "$menu" in *"# BEGIN bunny: going back"*) pass "the menu has the going-back entries" ;;
    *) fail "the menu has the going-back entries" "$(printf '%s' "$menu" | grep '^/')" ;; esac
undo_title=$(printf '%s\n' "$menu" | sed -n 's|^/\(Undo the last change.*\)$|\1|p' | head -1)
[ -n "$undo_title" ] && pass "it has \"$undo_title\"" || fail "it has \"Undo the last change\"" "$(printf '%s' "$menu" | grep '^/')"
case "$menu" in *"/Earlier versions ("*" saved)"*) pass "it has Earlier versions" ;; *) fail "it has Earlier versions" "$(printf '%s' "$menu" | grep '^/')" ;; esac
case "$menu" in *"bunny.rollback=bunny-"*) pass "the entries undo to a generation" ;; *) fail "the entries undo to a generation" "no bunny.rollback=" ;; esac
uuid=$(doas blkid -s UUID -o value "$root")
undo_cmd=$(printf '%s\n' "$menu" | grep 'bunny.rollback=' | head -1)
case "$undo_cmd" in *"root=UUID=$uuid"*) pass "they start this disk, not the test VM's" ;; *) fail "they start this disk, not the test VM's" "$undo_cmd" ;; esac
# Every file the going-back entries name is on the EFI partition.
missing=""
for f in $(printf '%s\n' "$menu" | sed -n '/BEGIN bunny: going back/,$p' | sed -n 's|^ *\(module_\)\{0,1\}path: boot():||p'); do
    doas test -s "/mnt/esp$f" || missing="$missing $f"
done
[ -z "$missing" ] && pass "the kernel copies they start are there" || fail "the kernel copies they start are there" "missing:$missing"
# The main entry is still the current system, first.
first=$(printf '%s\n' "$menu" | grep -m1 '^/')
[ "$first" = "/Bunny Linux" ] && pass "\"Bunny Linux\" is still first" || fail "\"Bunny Linux\" is still first" "$first"
doas umount /mnt/esp

section "Start the installed system through \"Undo the last change\""
# Limine reads LoaderEntryOneShot (the Boot Loader Interface) once, at the
# next start. The runner's boot VM starts from a copy of this VM's firmware
# variables, so setting it here picks the entry there.
var=/sys/firmware/efi/efivars/LoaderEntryOneShot-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f
escaped=$(printf '%s' "$undo_title" | sed 's|\\|\\\\|g; s|/|\\/|g; s|#|\\#|g')
{ printf '\007\000\000\000'; printf '%s' "$escaped" | iconv -f UTF-8 -t UTF-16LE; printf '\000\000'; } > /tmp/oneshot
doas chattr -i "$var" 2>/dev/null || true
if [ -n "$undo_title" ] && doas dd if=/tmp/oneshot of="$var" bs=4096 status=none 2>/tmp/oneshot.err; then
    pass "the next start picks \"$undo_title\""
else
    fail "the next start picks the undo entry" "$(cat /tmp/oneshot.err 2>/dev/null)"
fi

firmware_room "after the install and the one-shot choice"
limine_start_info "$efi"
limine_to_serial "$efi"
network_to_serial "$root"

# The runner logs in to the installed system with the test key.
doas mount -o subvol=@ "$root" /mnt/installed
uid=$(doas grep '^tester:' /mnt/installed/etc/passwd | cut -d: -f3,4)
doas umount /mnt/installed
if doas mount -o subvol=@home "$root" /mnt/installed; then
    doas mkdir -p /mnt/installed/tester/.ssh
    doas cp "$HOME/.ssh/authorized_keys" /mnt/installed/tester/.ssh/authorized_keys
    doas chown -R "${uid:-1000:1000}" /mnt/installed/tester/.ssh
    doas chmod 700 /mnt/installed/tester/.ssh
    doas chmod 600 /mnt/installed/tester/.ssh/authorized_keys
    doas umount /mnt/installed
    cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
info=$(cat /sys/firmware/efi/efivars/LoaderInfo-* 2>/dev/null | tr -d '\000' | tr -cd '[:print:]')
case "$info" in *imine*) ok "Limine started it ($info)" ;; *) no "Limine started it" "LoaderInfo: ${info:-not set}" ;; esac
case "$(cat /proc/cmdline)" in *bunny.rollback=bunny-*) ok "it was started through the undo entry" ;; *) no "it was started through the undo entry" "$(cat /proc/cmdline)" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
out=$(bunny generations 2>&1); echo "--- bunny generations:"; echo "$out" | head -8
out=$(bunny status 2>&1); echo "--- bunny status:"; echo "$out" | head -12
# The install's first switch added Bunny Linux's own packages (bunny-release
# makes /etc/os-release say Bunny Linux); undoing it goes back to before
# that, when the system still said Gentoo.
if grep -q 'Bunny Linux' /etc/os-release; then
    no "the system is back to before the last change" "/etc/os-release still says Bunny Linux"
else
    ok "the system is back to before the last change (/etc/os-release: $(sed -n 's/^NAME=//p' /etc/os-release))"
fi
CHECK
    network_boot_check >> "$HOME/boot-check.sh"
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test, through the undo entry (its PASS/FAIL lines follow, with bunny generations and status)"
finish
