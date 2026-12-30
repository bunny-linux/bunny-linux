#!/bin/sh
# changes: firmware
# failure case: the firmware refuses the list of keys because the added ones make it too long ("invalid argument"): enroll says so, names them, and the firmware is still in Setup Mode; answering no never starts sbctl
# `bunny secure-boot enroll` left out certificates you added next to your own
# keys, so a start signed with one of them (the Guide's Fortnite page adds
# CachyOS's) would stop working. And with Limine it told you to add
# `secure_boot = true`, which bunny then refuses.
#
# First with a stand-in sbctl that only writes down what it was asked. Then
# the real sbctl puts your keys, Microsoft's and a test certificate into this
# VM's firmware, and the firmware's own list must have all of them. Nothing
# is restarted: that a system starts with Secure Boot on after enroll is
# tests/vm/secure-boot-vm.sh.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

broot() {
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    code=$?
    ANSWERS=""
    return 0
}

# Copies a program and the libraries it needs into the small system $r, for
# chroot.
into_root() {
    mkdir -p "$r/usr/bin"
    doas cp "$1" "$r/usr/bin/"
    for lib in $(ldd "$1" 2>/dev/null | grep -o '/[^ ]*'); do
        mkdir -p "$r$(dirname "$lib")"
        cp -L "$lib" "$r$lib"
    done
}

r=$(mktemp -d)
added=$r/var/lib/sbctl/keys/custom/db
mkdir -p "$r/var/lib/sbctl/keys/db" "$added"
: >"$r/var/lib/sbctl/keys/db/db.key"
into_root /bin/bash
# What a stand-in sbctl was asked for ends up in $r/asked.
stand_in() {
    printf '#!/usr/bin/bash\necho "$*" >>/asked\n%s\n' "$1" >"$r/usr/bin/sbctl"
    chmod +x "$r/usr/bin/sbctl"
    doas rm -f "$r/asked"
}
asked_is() {
    asked=$(cat "$r/asked" 2>/dev/null)
    if [ "$asked" = "$2" ]; then pass "$1"
    else fail "$1" "sbctl was asked: ${asked:-nothing}"; fi
}

section "The firmware is ready for keys"
b status
expect "status sees Setup Mode" "Setup Mode"

section "No keys of someone else's: as before"
stand_in 'exit 0'
broot secure-boot enroll --root "$r" --yes
status_is "enroll finishes" 0
refuse "it lists no added keys" "keys you added yourself"
asked_is "sbctl gets your keys and Microsoft's" "enroll-keys --microsoft"

section "A key you added goes in too"
: >"$added/their-ca.der"
stand_in 'exit 0'
ANSWERS='n' broot secure-boot enroll --root "$r"
expect "the list names it before asking" "+ keys you added yourself (in /var/lib/sbctl/keys/custom): their-ca.der"
expect "no means nothing changed" "Nothing was changed."
asked_is "and sbctl never ran" ""
broot secure-boot enroll --root "$r" --yes
status_is "enroll finishes" 0
asked_is "sbctl is asked for it too" "enroll-keys --microsoft --custom"

section "The firmware refuses a list that's too long"
stand_in 'echo "couldn'"'"'t sync keys: couldn'"'"'t write efi variable: write /sys/firmware/efi/efivars/db-d719b2cb-3d3a-4596-a3bc-dad00e67656f: invalid argument"; exit 1'
broot secure-boot enroll --root "$r" --yes
failed_with_error "enroll stops"
expect "it shows what sbctl said" "invalid argument"
expect "it names the key that makes the list longer" "yours longer: their-ca.der."
expect "it says how to go on without it" "move them out of /var/lib/sbctl/keys/custom"
expect "it says nothing changed" "Secure Boot is still off."
refuse "no panic" "panicked at"
show
b status
expect "the firmware is still in Setup Mode" "Setup Mode"

section "With Limine, no advice that bunny then refuses"
mkdir -p "$r/boot/limine"
: >"$r/boot/limine/limine.conf"
stand_in 'exit 0'
broot secure-boot enroll --root "$r" --yes
failed_with_error "enroll stops"
expect "it says it's Limine" "This computer starts with Limine"
expect "it says nothing changed" "Nothing was changed."
refuse "no secure_boot = true" "secure_boot = true"
asked_is "sbctl never ran" ""
rm "$r/var/lib/sbctl/keys/db/db.key"
broot secure-boot enroll --root "$r" --yes
expect "the same before any keys are made" "This computer starts with Limine"
refuse "and still no secure_boot = true" "secure_boot = true"
rm -r "$r/boot/limine"
broot secure-boot enroll --root "$r" --yes
failed_with_error "with GRUB and no keys, it stops as before"
expect "and says how to make them" "secure_boot = true"

section "The real sbctl, and this VM's firmware"
if ! command -v sbctl >/dev/null; then
    said=$(doas emerge --oneshot --noreplace --quiet --color=n --ask=n app-crypt/sbctl 2>&1 </dev/null) || {
        printf '%s\n' "$said" | tail -n 5 | sed 's/^/      | /'
        look "NOT TESTED: the real sbctl didn't install (see above)"
        doas rm -rf "$r"
        finish
    }
fi
doas rm -rf "$r/var/lib/sbctl"
into_root "$(command -v sbctl)"
for d in proc sys dev; do
    mkdir -p "$r/$d"
    doas mount --rbind "/$d" "$r/$d"
    doas mount --make-rslave "$r/$d"
done
mkdir -p "$r/etc" "$r/tmp" "$r/usr/share" "$r/var/tmp"
inside() { doas chroot "$r" "$@" 2>&1; }
if said=$(inside sbctl create-keys); then pass "sbctl makes your own keys"
else fail "sbctl makes your own keys" "$said"; fi
# A certificate only this test knows. RSA, because this firmware takes no
# other kind, and small: it takes about 10 KB of keys in all.
doas mkdir -p "$added"
openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj "/CN=Bunny test CA" \
    -keyout /dev/null -outform DER -out "$HOME/test-ca.der" 2>/dev/null
doas cp "$HOME/test-ca.der" "$added/test-ca.der"
broot secure-boot enroll --root "$r" --yes
status_is "enroll finishes" 0
expect "the list names the test certificate" "test-ca.der"
expect "the keys are in" "✓ Your keys are in the firmware (Microsoft's kept)."
show
# The firmware's own list of who may start (db). The names in a certificate
# are plain text.
db=/sys/firmware/efi/efivars/db-d719b2cb-3d3a-4596-a3bc-dad00e67656f
for who in "Bunny test CA" "Microsoft" "Database Key"; do
    if doas grep -aqF "$who" "$db"; then pass "the firmware's list has $who"
    else fail "the firmware's list has $who" "$(doas ls -l "$db" 2>&1)"; fi
done
for d in proc sys dev; do doas umount -R "$r/$d" 2>/dev/null; done
# Never delete through a mount that didn't come off (/sys holds the
# firmware's variables).
if grep -q " $r/" /proc/mounts; then look "couldn't unmount everything under $r, so it stays"
else doas rm -rf "$r"; fi
finish
