#!/bin/sh
# failure case: sbctl can't write the keys because the firmware's store is full ("no space left on device"): enroll says so in plain words, says what to do, and the firmware is still in Setup Mode afterwards
# Every test starts with the firmware settings saved with the snapshot, not
# with what earlier tests left there (December 22: three Secure Boot tests
# on main stopped at enroll with "no space left on device"). This test
# looks at the fresh VM's firmware for what earlier tests would leave
# (Bunny Linux boot entries from real installs, enrolled keys, a full
# store), and runs enroll against a stand-in sbctl that fails the way the
# real one did, to see bunny's message.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

broot() {
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    code=$?
    ANSWERS=""
    return 0
}

efivars=/sys/firmware/efi/efivars

section "The fresh VM's firmware settings"
# (Not lib.sh's firmware_space: the runner copies lib.sh from main, which
# doesn't have it until this PR is merged.)
b status
expect "the firmware is in Setup Mode (no keys left by an earlier test)" "Setup Mode"
# Boot entries are UTF-16 text: drop the zero bytes to read their names.
left=""
for f in "$efivars"/Boot[0-9A-F][0-9A-F][0-9A-F][0-9A-F]-*; do
    [ -e "$f" ] || continue
    if doas cat "$f" | tr -d '\000' | grep -q 'Bunny Linux'; then
        left="$left $(basename "$f" | cut -c1-8)"
    fi
done
if [ -z "$left" ]; then
    pass "no Bunny Linux boot entries left by earlier tests' installs"
else
    fail "no Bunny Linux boot entries left by earlier tests' installs" "found:$left"
fi
# Linux 6.8 and newer show the firmware's own numbers through df. Your keys
# and Microsoft's take about 10 KB, and Linux keeps the last 5 KB free.
free_kb=$(df -Pk "$efivars" 2>/dev/null | awk 'NR == 2 && $2 > 0 { print $4 }')
if [ -z "$free_kb" ]; then
    look "this kernel doesn't show how full the firmware's store is (df on $efivars)"
elif [ "$free_kb" -ge 16 ]; then
    pass "the firmware's store has room for Secure Boot keys (${free_kb} KB free)"
else
    fail "the firmware's store has room for Secure Boot keys" "only ${free_kb} KB free; enroll needs about 16"
fi

section "Enroll, when the firmware's store is full"
# A system of its own with keys and an sbctl that fails as the real one did
# on December 22. bunny runs it with chroot, so it needs a shell inside.
r=$(mktemp -d)
mkdir -p "$r/usr/bin" "$r/var/lib/sbctl/keys/db"
: >"$r/var/lib/sbctl/keys/db/db.key"
cp /bin/bash "$r/usr/bin/bash"
for lib in $(ldd /bin/bash | grep -o '/[^ ]*'); do
    mkdir -p "$r$(dirname "$lib")"
    cp "$lib" "$r$lib"
done
cat >"$r/usr/bin/sbctl" <<'SBCTL'
#!/usr/bin/bash
echo "Enrolling keys to EFI variables..."
echo "With vendor keys from microsoft...✗ "
echo "couldn't sync keys: couldn't write efi variable: write /sys/firmware/efi/efivars/KEK-8be4df61-93ca-11d2-aa0d-00e098032b8c: no space left on device"
exit 1
SBCTL
chmod +x "$r/usr/bin/sbctl"
broot secure-boot enroll --root "$r" --yes
failed_with_error "enroll stops"
expect "it says sbctl couldn't put the keys in" "sbctl couldn't put the keys into the firmware."
expect "it shows what sbctl said" "no space left on device"
expect "it says nothing changed" "Secure Boot is still off."
expect "it says the store is full, in plain words" "The firmware's storage for its settings is full, so the keys didn't fit."
expect "it says to look for crash records" "doas bunny status"
expect "it says to restart" "Restart (doas reboot)"
expect "it says to run enroll again" "doas bunny secure-boot enroll\` again"
refuse "no panic" "panicked at"
show
b status
expect "the firmware is still in Setup Mode" "Setup Mode"
doas rm -rf "$r"

finish
