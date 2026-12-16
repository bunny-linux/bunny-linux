#!/bin/sh
# needs: spare-disk
# bunny install checks Gentoo's signature on the stage3 (its .asc, with
# gpgv and the release key on the live system), not only a checksum from
# the same mirror. Three real runs on the spare disk: without the key (it
# stops before touching the disk), with a key that isn't Gentoo's (it stops
# before unpacking), and with Gentoo's (it installs and names the key).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

KEY=/usr/share/openpgp-keys/gentoo-release.asc

# bunny as root, with an environment variable (doas doesn't pass them on).
broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas env "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}
install_args="install --disk /dev/vdb --yes --no-encrypt --user tester --hostname signed \
    --timezone UTC --keymap us --licenses free --password-stdin"

section "What the check needs is on this system"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real installs were skipped: run it with tools/test-prs.sh"
    finish
fi
if command -v gpgv >/dev/null; then pass "gpgv is installed"; else fail "gpgv is installed" "not found"; fi
if [ -s "$KEY" ]; then pass "Gentoo's release key is installed"; else fail "Gentoo's release key is installed" "$KEY is missing"; fi

section "Without Gentoo's key, it stops before touching the disk"
# shellcheck disable=SC2086
ANSWERS='bunny-test-pw-1' broot BUNNY_GENTOO_KEY=/nonexistent/gentoo-release.asc "$BUNNY" $install_args
failed_with_error "it stops"
expect "it says what's missing" "doesn't have Gentoo's release key"
expect "it says nothing changed" "Nothing was changed."
expect "it says how to get it" "sec-keys/openpgp-keys-gentoo-release"
refuse "no partitioning" "==> Partitioning"
if [ -z "$(doas blkid /dev/vdb* 2>/dev/null)" ]; then
    pass "the spare disk is still empty"
else
    fail "the spare disk is still empty" "$(doas blkid /dev/vdb* 2>&1 | tr '\n' ' ')"
fi

section "A stage3 checked with a key that isn't Gentoo's is refused"
# A throwaway key: the real stage3's signature can't match it.
home=$(mktemp -d)
chmod 700 "$home"
gpg --homedir "$home" --batch --quiet --passphrase '' \
    --quick-gen-key 'Not Gentoo <not-gentoo@example.invalid>' ed25519 sign never 2>/dev/null
gpg --homedir "$home" --armor --export > "$HOME/not-gentoo.asc"
gpgconf --homedir "$home" --kill all 2>/dev/null
rm -rf "$home"
if [ -s "$HOME/not-gentoo.asc" ]; then
    # shellcheck disable=SC2086
    ANSWERS='bunny-test-pw-1' broot BUNNY_GENTOO_KEY="$HOME/not-gentoo.asc" "$BUNNY" $install_args
    failed_with_error "the install stops"
    expect "it downloads the signature" "==> Checking the download"
    expect "it says the check failed" "didn't pass"
    expect "it says why" "not with any of Gentoo's release keys"
    expect "it says what to do" "Run bunny install again"
    refuse "nothing is unpacked" "==> Unpacking"
    refuse "no panic" "panicked at"
    if findmnt /mnt/bunny >/dev/null 2>&1; then
        fail "the new disk is unmounted again" "$(findmnt -R /mnt/bunny | head -3)"
    else
        pass "the new disk is unmounted again"
    fi
else
    fail "a throwaway key could be made" "gpg didn't export one"
fi

section "Gentoo's real signature passes and the install finishes"
# shellcheck disable=SC2086
ANSWERS='bunny-test-pw-1' broot BUNNY_GENTOO_KEY= "$BUNNY" $install_args
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
expect "it names the key that signed it" "Signed by Gentoo's release key"
signed_by=$(printf '%s\n' "$out" | sed -n "s/.*Signed by Gentoo's release key \([0-9A-F ]*\)\..*/\1/p" | tr -d ' ' | head -1)
if [ -n "$signed_by" ] && gpg --show-keys --with-colons "$KEY" 2>/dev/null | grep -q "^fpr:*$signed_by:"; then
    pass "that key is one of the keys in $KEY ($signed_by)"
else
    fail "that key is one of the keys in $KEY" "printed: ${signed_by:-nothing}"
fi
look "The fingerprint it printed: compare with https://www.gentoo.org/downloads/signatures/ ($signed_by)"
if doas sh -c 'ls /var/log/bunny/*-install.log' >/dev/null 2>&1; then
    log=$(doas sh -c 'ls -t /var/log/bunny/*-install.log | head -1')
    if doas grep -q 'GOODSIG' "$log"; then
        pass "gpgv's own answer is in the install log"
    else
        fail "gpgv's own answer is in the install log" "no GOODSIG in $log"
    fi
fi

section "The package list is signature-checked by Portage itself"
if grep -Eq '^sync-webrsync-verify-signature *= *(yes|true)' /usr/share/portage/config/repos.conf 2>/dev/null; then
    pass "Gentoo's repos.conf turns on emerge-webrsync's signature check"
else
    look "sync-webrsync-verify-signature isn't 'yes' in /usr/share/portage/config/repos.conf: $(grep -h webrsync /usr/share/portage/config/repos.conf 2>/dev/null | tr '\n' ' ')"
fi

finish
