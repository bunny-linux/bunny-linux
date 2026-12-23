#!/bin/sh
# needs: spare-disk
# changes: firmware
# failure case: a kernel changed after it was signed must not start; the boot menu tries it first and falls back
# Secure Boot, attacked on purpose (the maintainer, December 19: test it to
# find gaps, not only to see it work). The same real install and enroll as
# secure-boot-honest-checks.sh, then, before the runner starts the installed
# system with Secure Boot on:
#   1. Every kernel the menu can start, undo copies included, really is
#      signed: `sbctl verify` checks the signature's maths, which bunny's
#      own check before enrolling leaves to the firmware.
#   2. The boot menu tries a kernel with one byte changed after signing
#      first, then the real kernel with an option added, then the normal
#      entry (GRUB's fallback). Which one started shows in /proc/cmdline.
#   3. At start, as root (/etc/local.d), the kernel is asked to load a
#      module with its signature cut off: what happens to NVIDIA's unsigned
#      driver with Secure Boot on.
# A real hole that Secure Boot should close is a FAIL. A gap that's already
# known and on the roadmap (Secure Boot, part 2) is a LOOK line naming it,
# so the nightly run doesn't go red over it every night; if one of those
# starts passing, the LOOK line says so too.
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

firmware_space "at the start (left by earlier tests, if any)"

section "Enroll refuses without keys"
broot secure-boot enroll --yes
failed_with_error "it stops"
expect "it says there are no keys yet" "no Secure Boot keys on this system yet"

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the attacks were skipped: run it with tools/test-prs.sh"
    finish
fi
if [ ! -e /sys/class/tpm/tpm0 ]; then
    fail "there's a TPM (GRUB needs one with Secure Boot)" "no /sys/class/tpm/tpm0"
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
# sbctl runs inside the installed system (its keys are there) and needs the
# firmware's variables.
for d in proc sys dev; do doas mount --rbind "/$d" "$m/$d"; done
firmware_space "just before enroll"
broot secure-boot enroll --root "$m" --yes
status_is "enroll finishes" 0
expect "it says the keys are in" "✓ Your keys are in the firmware (Microsoft's kept)."

section "1. Every kernel the menu can start is really signed"
# sbctl checks the signature's maths, not only who signed. ✓ and ✗ lines.
verify=$(doas chroot "$m" sbctl verify 2>&1)
kernels=$(printf '%s\n' "$verify" | grep 'vmlinuz')
bad=$(printf '%s\n' "$kernels" | grep '✗')
if [ -z "$kernels" ]; then
    fail "sbctl verify lists the kernels" "$(printf '%s\n' "$verify" | head -n 15)"
elif [ -n "$bad" ]; then
    fail "every kernel in /boot and every undo copy is signed with your key" "$bad"
else
    pass "every kernel in /boot and every undo copy is signed with your key ($(printf '%s\n' "$kernels" | wc -l) checked)"
fi

section "2. The boot menu tries a changed kernel first"
cfg="$m/boot/grub/grub.cfg"
# The first entry of the menu, as it is: "Bunny Linux", the one that starts.
block=$(doas awk '/^menuentry /{f=1} f{print} f&&/^}/{exit}' "$cfg")
kpath=$(printf '%s\n' "$block" | awk '$1 == "linux" {print $2; exit}')
if [ -z "$kpath" ] || ! doas test -f "$m/boot$kpath"; then
    fail "the boot menu's first entry starts a kernel in /boot" "$(printf '%s\n' "$block" | head -n 12)"
    finish
fi
dir=$(dirname "$kpath"); [ "$dir" = / ] && dir=""
tpath="$dir/bunny-attack-vmlinuz"
doas cp "$m/boot$kpath" "$m/boot$tpath"
# One byte in the middle flipped: the signature stays, the file no longer
# matches it.
size=$(doas stat -c %s "$m/boot$tpath")
at=$((size / 2))
byte=$(doas od -An -tu1 -j "$at" -N1 "$m/boot$tpath" | tr -d ' ')
# shellcheck disable=SC2059 # the octal escape is the point
printf "\\$(printf '%03o' $((255 - byte)))" | doas dd of="$m/boot$tpath" bs=1 seek="$at" conv=notrunc status=none
doas cmp -s "$m/boot$kpath" "$m/boot$tpath" && fail "the copy differs from the kernel by one byte" ||
    pass "a copy of the kernel with one byte changed, its signature kept ($tpath)"
entry() { # title, linux line's new path, marker
    printf '%s\n' "$block" | sed \
        -e "1s/.*/menuentry '$1' --class bunny {/" \
        -e "s|^\([[:space:]]*linux[[:space:]]\{1,\}\)$kpath\([[:space:]].*\)\{0,1\}$|\1$2\2 bunny_attack=$3|"
}
{
    entry "Attack: a kernel changed after signing" "$tpath" tampered-kernel
    entry "Attack: the real kernel, an option added" "$kpath" edited-options
} >"$HOME/attack-entries"
# Read as root, written to your own folder (no doas needed there).
# shellcheck disable=SC2024
doas awk -v add="$HOME/attack-entries" \
    '!done && /^menuentry /{while ((getline l < add) > 0) print l; done = 1} {print}' \
    "$cfg" >"$HOME/grub.cfg.new"
# Last, so it wins over the default set above: the two attacks, then the
# normal entry (now third) if both fail to start.
printf '\nset default=0\nset fallback="1 2"\n' >>"$HOME/grub.cfg.new"
doas cp "$HOME/grub.cfg.new" "$cfg"
n=$(doas grep -c "bunny_attack=" "$cfg")
[ "$n" = 2 ] && pass "the menu tries the changed kernel, then an added option, then the normal entry" ||
    fail "the menu tries the changed kernel, then an added option, then the normal entry" "$n attack lines in grub.cfg"

section "3. At start: a module with its signature cut off"
# Runs as root at the end of the start (OpenRC's local service) and leaves
# what happened in /var/log/bunny-attack.txt for the check as your user.
doas tee "$m/etc/local.d/bunny-attack.start" >/dev/null <<'START'
#!/bin/sh
out=/var/log/bunny-attack.txt
{
    echo "lockdown: $(cat /sys/kernel/security/lockdown 2>/dev/null || echo unknown)"
    echo "sig_enforce: $(cat /sys/module/module/parameters/sig_enforce 2>/dev/null || echo unknown)"
    k=$(uname -r)
    file=""; name=""
    for mod in dummy nlmon veth vcan; do
        [ -e "/sys/module/$mod" ] && continue
        file=$(find "/lib/modules/$k" -name "$mod.ko*" 2>/dev/null | head -n 1)
        [ -n "$file" ] && { name=$mod; break; }
    done
    if [ -z "$file" ]; then
        echo "module: none found"
    else
        echo "module: $name ($file)"
        tmp=/tmp/bunny-attack-$name.ko
        case "$file" in
            *.zst) zstd -qdc "$file" >"$tmp" ;;
            *.xz) xz -dc "$file" >"$tmp" ;;
            *.gz) gzip -dc "$file" >"$tmp" ;;
            *) cp "$file" "$tmp" ;;
        esac
        echo "strip: $(python3 - "$tmp" <<'PY' 2>&1
import struct, sys
path = sys.argv[1]
data = open(path, "rb").read()
magic = b"~Module signature appended~\n"
if not data.endswith(magic):
    print("it had no signature")
    sys.exit(0)
info = data[-len(magic) - 12:-len(magic)]
sig_len = struct.unpack(">I", info[8:12])[0]
open(path, "wb").write(data[:len(data) - len(magic) - 12 - sig_len])
print("cut off")
PY
)"
        before=$(cat /proc/sys/kernel/tainted)
        if said=$(insmod "$tmp" 2>&1); then
            echo "insmod: loaded"
            rmmod "$name" 2>/dev/null
        else
            echo "insmod: refused ($said)"
        fi
        echo "tainted: $before -> $(cat /proc/sys/kernel/tainted)"
        rm -f "$tmp"
    fi
    echo "done"
} >"$out" 2>&1
chmod 644 "$out"
START
doas chmod 755 "$m/etc/local.d/bunny-attack.start"
doas test -e "$m/etc/runlevels/default/local" ||
    doas ln -s /etc/init.d/local "$m/etc/runlevels/default/local"
doas test -x "$m/etc/local.d/bunny-attack.start" && pass "the start-time attack is in place" ||
    fail "the start-time attack is in place"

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
gap() { echo "LOOK  $1"; }
echo
echo "== The attacks, seen from the started system"
sb=$(od -An -t u1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | tr -d ' ')
[ "$sb" = 1 ] && ok "it started with Secure Boot on" || no "it started with Secure Boot on" "SecureBoot variable: ${sb:-unreadable}"
cmdline=$(cat /proc/cmdline)
case "$cmdline" in
    *bunny_attack=tampered-kernel*)
        no "a kernel changed after signing is refused" "it started: /proc/cmdline is $cmdline. Secure Boot isn't checking the kernel." ;;
    *bunny_attack=edited-options*)
        ok "a kernel changed after signing is refused (GRUB fell back to the next entry)"
        gap "Known gap (Secure Boot part 2, a unified kernel image): the boot menu isn't signed, so an option added to it (like init=/bin/sh) was used with Secure Boot on" ;;
    *)
        ok "a kernel changed after signing is refused"
        gap "Neither attack entry started, so the normal one did: an added kernel option was refused too, or GRUB skipped both. Read the serial log before closing the boot-menu gap" ;;
esac
i=0
while [ ! -s /var/log/bunny-attack.txt ] || ! grep -q '^done' /var/log/bunny-attack.txt; do
    i=$((i + 1)); [ "$i" -gt 45 ] && break; sleep 2
done
if [ ! -s /var/log/bunny-attack.txt ]; then
    no "the start-time attack ran" "no /var/log/bunny-attack.txt (OpenRC's local service didn't run it)"
else
    r=$(cat /var/log/bunny-attack.txt)
    echo "      $(printf '%s\n' "$r" | tr '\n' ';' | sed 's/;/; /g')"
    lockdown=$(printf '%s\n' "$r" | sed -n 's/^lockdown: //p')
    case "$lockdown" in
        *"[none]"*|unknown|"") gap "Known gap (Secure Boot part 2): the kernel isn't locked down with Secure Boot on (lockdown: ${lockdown:-unknown})" ;;
        *) ok "the kernel locks down with Secure Boot on ($lockdown)" ;;
    esac
    case "$r" in
        *"insmod: refused"*) ok "a module with its signature cut off is refused (NVIDIA's driver would need signing)" ;;
        *"insmod: loaded"*) gap "Known gap (Secure Boot part 2): a module with its signature cut off loaded with Secure Boot on, marking the kernel tainted. NVIDIA's unsigned driver would load the same way" ;;
        *) gap "The module attack didn't get as far as loading: see the line above" ;;
    esac
fi
CHECK
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the installed system after this test, with Secure Boot on; the attacks' PASS, FAIL and LOOK lines follow"
finish
