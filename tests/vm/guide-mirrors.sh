#!/bin/sh
# Guide: "Pick faster download servers (mirrors)". Runs the page's own
# commands on a fresh install, with Gentoo's own address standing in for
# "a server near you" (so the test doesn't depend on one mirror being up),
# and checks that bunny leaves the result alone.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

conf=/etc/portage/make.conf
bins=/etc/portage/binrepos.conf
# The file step 4 changes: gentoo.conf today, gentoobinhost.conf before.
bin=$(grep -l '^sync-uri.*/releases/' "$bins"/*.conf 2>/dev/null | head -n 1)
repo=/etc/portage/repos.conf/gentoo.conf

# What bunny says before the page's steps, to compare with afterwards.
b plan bunny.toml
plan_before=$out
b status bunny.toml
repos_before=$(printf '%s\n' "$out" | grep -c "Repositories")

section "What a fresh install has (what the page says before step 1)"
if portageq envvar GENTOO_MIRRORS | grep -q "distfiles.gentoo.org"; then
    pass "source code comes from Gentoo's own address"
else
    fail "source code comes from Gentoo's own address" "$(portageq envvar GENTOO_MIRRORS)"
fi
if [ -n "$bin" ]; then
    pass "binrepos.conf/ has a file whose sync-uri has /releases/ in it (step 4 relies on it)"
    look "that file is $(basename "$bin") (the page says gentoo.conf on installs from late 2026)"
else
    fail "binrepos.conf/ has a file whose sync-uri has /releases/ in it" "$(ls -la "$bins" 2>&1)"
    finish
fi
before_uri=$(sed -n 's/^sync-uri *= *//p' "$bin")
[ -e /etc/portage/repos.conf ] && look "/etc/portage/repos.conf exists here; the page says a fresh install has none" \
    || pass "a fresh install has no /etc/portage/repos.conf yet (step 5 makes it)"

section "Step 2: the address, and the check that it answers"
MIRROR="https://distfiles.gentoo.org"
MIRROR="${MIRROR%/}/"
[ "$MIRROR" = "https://distfiles.gentoo.org/" ] && pass "a missing / at the end is added" \
    || fail "a missing / at the end is added" "$MIRROR"
if wget -q --spider "${MIRROR}releases/amd64/autobuilds/latest-stage3-amd64-openrc.txt"; then
    pass "the page's check finds the file on a complete mirror"
else
    fail "the page's check finds the file on a complete mirror" "no network in the VM?"
    finish
fi
# failure case: an address that isn't a mirror prints nothing, as the box says
if wget -q --spider "https://distfiles.gentoo.org/not-a-mirror/releases/amd64/autobuilds/latest-stage3-amd64-openrc.txt"; then
    fail "a wrong address fails the check"
else
    pass "a wrong address fails the check"
fi

section "Step 3: source code"
echo "GENTOO_MIRRORS=\"${MIRROR} https://distfiles.gentoo.org/\"" | doas tee -a "$conf" >/dev/null
got=$(portageq envvar GENTOO_MIRRORS)
[ "$got" = "https://distfiles.gentoo.org/ https://distfiles.gentoo.org/" ] \
    && pass "portageq shows the address, then Gentoo's as the spare" \
    || fail "portageq shows the address, then Gentoo's as the spare" "$got"

section "Step 4: ready-made packages"
doas sed -i "s|^sync-uri *= *.*/releases/|sync-uri = https://mirror.invalid/gentoo/releases/|" "$bins"/*.conf
tail_before=${before_uri#*/releases/}
tail_now=$(sed -n 's/^sync-uri *= *//p' "$bin"); tail_now=${tail_now#*/releases/}
grep -q '^sync-uri = https://mirror.invalid/gentoo/releases/' "$bin" \
    && pass "the server part of sync-uri is replaced" \
    || fail "the server part of sync-uri is replaced" "$(cat "$bin")"
[ -n "$tail_before" ] && [ "$tail_before" = "$tail_now" ] \
    && pass "the end of the address is kept ($tail_now)" \
    || fail "the end of the address is kept" "before: $tail_before, now: $tail_now"
# failure case: a server without the packages prints nothing, as the box says
page_check() {
    wget -q --spider "$(grep -h '^sync-uri.*/releases/' "$bins"/*.conf | head -n 1 | sed 's|^sync-uri *= *||; s|/*$||')/Packages"
}
if page_check; then
    fail "the check prints nothing for a server that doesn't have them"
else
    pass "the check prints nothing for a server that doesn't have them"
fi
# The box's way back, which is also "Changing your mind".
doas sed -i "s|^sync-uri *= *.*/releases/|sync-uri = https://distfiles.gentoo.org/releases/|" "$bins"/*.conf
now_uri=$(sed -n 's/^sync-uri *= *//p' "$bin")
if page_check; then
    pass "with Gentoo's address back, the check finds the packages"
else
    fail "with Gentoo's address back, the check finds the packages" "$now_uri"
fi
if [ "$now_uri" = "$before_uri" ]; then
    pass "and the file's address is what the install wrote"
else
    fail "and the file's address is what the install wrote" "the install's: '$before_uri', after the page's way back: '$now_uri'"
fi
info=$(emerge --info 2>/dev/null | grep -A 6 "Binary Repositories")
printf '%s\n' "$info" | grep -q "sync-uri: https://distfiles.gentoo.org/releases/" \
    && pass "Portage reads the file" \
    || fail "Portage reads the file" "$info"
printf '%s\n' "$info" | grep -q "verify-signature: True" \
    && pass "and still checks the packages' signatures (the page's safety paragraph)" \
    || fail "and still checks the packages' signatures (the page's safety paragraph)" "$info"

section "Step 5: the package list"
CC="de"
if getent hosts "rsync.${CC}.gentoo.org" >/dev/null; then
    pass "getent finds rsync.de.gentoo.org"
else
    fail "getent finds rsync.de.gentoo.org" "no name lookups in the VM?"
fi
# failure case: a country code Gentoo has no servers for prints nothing
getent hosts "rsync.zz.gentoo.org" >/dev/null \
    && fail "a made-up country code finds nothing" \
    || pass "a made-up country code finds nothing"
doas mkdir -p /etc/portage/repos.conf
[ -z "$(ls /etc/portage/repos.conf/ | grep -v '^bunny-')" ] \
    && pass "ls shows nothing but bunny's own files, as the page says" \
    || look "ls /etc/portage/repos.conf/ shows: $(ls /etc/portage/repos.conf/ | tr '\n' ' ')"
printf '[gentoo]\nsync-uri = rsync://rsync.%s.gentoo.org/gentoo-portage\n' "$CC" | doas tee "$repo" >/dev/null
cfg=$(portageq repos_config / 2>&1)
printf '%s\n' "$cfg" | grep -q "sync-uri = rsync://rsync.de.gentoo.org/gentoo-portage" \
    && pass "portageq shows the new address (the page's check)" \
    || fail "portageq shows the new address (the page's check)" "$(printf '%s' "$cfg" | head -20)"
gentoo=$(printf '%s\n' "$cfg" | sed -n '/^\[gentoo\]/,/^\[/p')
printf '%s\n' "$gentoo" | grep -q "location = /var/db/repos/gentoo" \
    && pass "the rest of the repository's settings are still Portage's (location)" \
    || fail "the rest of the repository's settings are still Portage's (location)" "$gentoo"
printf '%s\n' "$gentoo" | grep -q "sync-type = rsync" \
    && pass "and it still syncs with rsync" \
    || fail "and it still syncs with rsync" "$gentoo"
printf '%s\n' "$gentoo" | grep -q "sync-rsync-verify-metamanifest = yes" \
    && pass "and the list is still checked against Gentoo's signature" \
    || look "sync-rsync-verify-metamanifest isn't 'yes' for [gentoo]: check what a fresh install has (the page says the checking stays as Portage ships it)"

section "bunny leaves all three alone"
b plan bunny.toml
status_is "bunny plan works" 0
refuse "no panic" "panicked at"
if [ "$out" = "$plan_before" ]; then
    pass "the plan is word for word what it was before the page"
else
    fail "the plan is word for word what it was before the page"
    show
fi
b status bunny.toml
repos_now=$(printf '%s\n' "$out" | grep -c "Repositories")
[ "$repos_now" = "$repos_before" ] \
    && pass "status doesn't call gentoo.conf an extra repository" \
    || fail "status doesn't call gentoo.conf an extra repository" "$(printf '%s\n' "$out" | grep -A 3 Repositories)"
grep -q '^GENTOO_MIRRORS=' "$conf" && pass "the make.conf line is still there" \
    || fail "the make.conf line is still there"
[ -f "$repo" ] && pass "gentoo.conf is still there" || fail "gentoo.conf is still there"

section "Changing your mind"
doas sed -i '/^GENTOO_MIRRORS=/d' "$conf"
portageq envvar GENTOO_MIRRORS | grep -q "distfiles.gentoo.org" && ! grep -q '^GENTOO_MIRRORS=' "$conf" \
    && pass "source code is back to Gentoo's default" \
    || fail "source code is back to Gentoo's default" "$(portageq envvar GENTOO_MIRRORS)"
doas rm "$repo"
portageq repos_config / | grep -q "sync-uri = rsync://rsync.gentoo.org/gentoo-portage" \
    && pass "the package list is back to Gentoo's default" \
    || look "after removing gentoo.conf, sync-uri is: $(portageq repos_config / | grep 'sync-uri' | head -3 | tr '\n' ' ')"
b plan bunny.toml
[ "$out" = "$plan_before" ] && pass "and the plan is still what it was" \
    || fail "and the plan is still what it was"

look "The page itself reads well? docs/guide/src/tasks/mirrors.md (mdbook serve docs/guide)"
finish
