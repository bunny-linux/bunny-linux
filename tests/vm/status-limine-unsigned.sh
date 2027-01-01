#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/limine-start.sh
# changes: firmware
# failure case: Secure Boot on, with your keys in the firmware, and kernels nobody signed with them: with GRUB they wouldn't start, with Limine they do, so bunny status must not ask to sign them. Then Limine's second copy is replaced by an unsigned one: that one the firmware won't start, so status must warn
# `bunny status` with Limine: it used to suggest `secure_boot = true`, which
# bunny then refuses, and as root it asked to sign kernels that start fine.
# And it said ✓ when one of Limine's two copies wasn't signed, the one file
# the firmware does check. (Until December 30: status-limine-secure-boot.sh.)
#
# First on the test VM itself, only by what the config says. Then a real
# install with Limine: only Limine gets signed (as the Guide's Fortnite page
# says), the keys go into this VM's firmware, and the runner starts it with
# Secure Boot on. That it starts with that kernel is the proof that the old
# advice was wrong. There, the package's unsigned Limine is copied over the
# second copy, as a person might after an update, and the command status then
# gives has to put it right. The other side, a GRUB system that must still
# get the warning about its kernels, is tests/vm/status-unsigned-kernel.sh.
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

section "The config decides the advice"
config
b status bunny.toml
case "$out" in
    *"Secure Boot   off"*)
        expect "with GRUB, status still says how to turn it on" "\`secure_boot = true\` under [boot]"
        config_add boot 'loader = "limine"'
        b status bunny.toml
        refuse "no panic" "panicked at"
        expect "with Limine, status says it's Limine" "This computer starts with Limine"
        refuse "and doesn't suggest what bunny refuses" "secure_boot = true"
        # And bunny does refuse it: once that changes, so must the advice.
        config_add boot 'secure_boot = true'
        b plan bunny.toml
        failed_with_error "bunny plan still refuses secure_boot = true with Limine"
        expect "and says why" "secure_boot works with GRUB for now"
        ;;
    *) look "NOT TESTED here: this VM's Secure Boot isn't off ($(printf '%s' "$out" | grep 'Secure Boot'))" ;;
esac

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi

section "A real install with Limine, and sbctl"
firmware_room "before the install"
rm -f signed.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config signed.toml --user tester --hostname signed --licenses firmware
status_is "the config is written" 0
sed -i '0,/^packages = \[/s//packages = [\n    "app-crypt\/sbctl",/' signed.toml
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

section "Only Limine signed, and your keys in the firmware"
said=$(inside sbctl create-keys); code=$?
status_is "sbctl makes the keys" 0
for f in EFI/limine/BOOTX64.EFI EFI/BOOT/BOOTX64.EFI; do
    if said=$(inside sbctl sign -s "/boot/$f"); then pass "/boot/$f is signed"; else fail "/boot/$f is signed" "$said"; fi
done
if said=$(inside sbctl enroll-keys --microsoft); then pass "the keys go into this VM's firmware"
else fail "the keys go into this VM's firmware" "$said"; fi
firmware_room "after the keys"
# The failure case is only real if no kernel is signed with these keys.
kernels=$(doas ls "$m/boot" | grep '^vmlinuz-')
[ -n "$kernels" ] || fail "the installed system has a kernel in /boot" "$(doas ls "$m/boot" 2>&1 | tr '\n' ' ')"
for k in $kernels; do
    if inside sbctl verify "/boot/$k" | grep -F "$k" | grep -q '✗'; then
        pass "$k isn't signed with your key"
    else
        fail "$k isn't signed with your key" "$(inside sbctl verify "/boot/$k")"
    fi
done
# /boot is root's only on a Bunny install. For this test only, tester may
# run anything as root without a password.
if doas test -f "$m/etc/doas.conf"; then
    echo "permit nopass tester as root" | doas tee -a "$m/etc/doas.conf" >/dev/null
fi
if doas test -d "$m/etc/sudoers.d"; then
    echo "tester ALL=(root) NOPASSWD: ALL" |
        doas tee "$m/etc/sudoers.d/zz-bunny-test" >/dev/null
    doas chmod 440 "$m/etc/sudoers.d/zz-bunny-test"
fi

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
# has / hasnt <what> <text>: whether the Secure Boot part of status has it.
has() { case "$part" in *"$2"*) ok "$1" ;; *) no "$1" "expected: $2" ;; esac; }
hasnt() { case "$part" in *"$2"*) no "$1" "didn't expect: $2" ;; *) ok "$1" ;; esac; }
sb=$(od -An -t u1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | tr -d ' ')
[ "$sb" = 1 ] && ok "it started with Secure Boot on, and a kernel not signed with your key" ||
    no "it started with Secure Boot on" "SecureBoot variable: ${sb:-unreadable}"

out=$(bunny status 2>&1)
part=$(printf '%s\n' "$out" | sed -n '/Secure Boot  /,$p')
echo "      As your user:"
printf '%s\n' "$part" | sed 's/^/      | /'
has "as your user: Secure Boot is on" "✓ Secure Boot   on"
hasnt "as your user: nothing about kernels to check as root" "Whether every kernel"
hasnt "as your user: no secure_boot = true" "secure_boot = true"

if command -v doas >/dev/null && doas -n true 2>/dev/null; then admin="doas -n"; else admin="sudo -n"; fi
# The Secure Boot part of status as root, in $part; $1 says when.
root_status() {
    part=$($admin bunny status 2>&1 | sed -n '/Secure Boot  /,$p')
    echo "      As root, $1:"
    printf '%s\n' "$part" | sed 's/^/      | /'
}
root_status "both copies of Limine signed"
has "as root: on, with your own keys" "✓ Secure Boot   on, with your own keys"
has "as root: it says how far that goes" "The firmware checks only Limine itself."
hasnt "as root: it doesn't ask to sign the kernels" "sbctl sign"
hasnt "as root: no warning about them" "signed with your key"

second=/boot/EFI/BOOT/BOOTX64.EFI
if $admin cp /usr/share/limine/BOOTX64.EFI "$second"; then
    ok "Limine's second copy is now an unsigned one"
else
    no "Limine's second copy is now an unsigned one"
fi
root_status "the second copy not signed"
has "status warns about it" "⚠ Secure Boot   on, but 1 copy of Limine in /boot isn't signed with your key:"
has "and says something needs a look" "Things marked ⚠ or ✗ need a look"
has "it gives the command that signs it" "sbctl sign -s $second"
hasnt "it leaves the signed copy alone" "sbctl sign -s /boot/EFI/limine"
hasnt "and the kernels" "sbctl sign -s /boot/vmlinuz"
# The command as status printed it, without its doas or sudo.
fix=$(printf '%s\n' "$part" | sed -n 's/^ *\(doas\|sudo\) \(sbctl sign -s .*\)$/\2/p')
echo "      Running: $fix"
# shellcheck disable=SC2086 # the command's words, split on purpose
said=$($admin ${fix:-false} 2>&1) && ok "that command works" || no "that command works" "$said"
root_status "after that command"
has "and status is content again" "✓ Secure Boot   on, with your own keys"
hasnt "with no warning left" "signed with your key"
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test with Secure Boot on; its PASS/FAIL lines follow"
finish
