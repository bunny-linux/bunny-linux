#!/bin/sh
# failure case: the package list calls the installed glibc a testing version, so emerge plans to take glibc back
#
# Gentoo's package list can be a day behind its prebuilt packages (roadmap
# fix 58, December 30): the installed glibc is then "testing" in the list,
# emerge plans to go back to the older one, glibc refuses, and the switch
# stops. bunny accepts the installed version until the list has caught up.
#
# The list is changed by hand here: the installed glibc becomes ~amd64 in it,
# and an older one is made available. No glibc is ever installed or removed.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

tree=/var/db/repos/gentoo
mine=/etc/portage/package.accept_keywords/zz-bunny-glibc
have=$(basename "$(find /var/db/pkg/sys-libs -maxdepth 1 -name 'glibc-[0-9]*' | head -n 1)")
saved=$(mktemp -d)
binhost=/etc/portage/binrepos.conf

put_back() {
    doas cp "$saved/$have.ebuild" "$tree/sys-libs/glibc/"
    doas cp "$saved/$have" "$tree/metadata/md5-cache/sys-libs/"
    doas rm -f /etc/portage/package.unmask/bunny-test-glibc
    [ ! -e "$binhost.off" ] || doas mv "$binhost.off" "$binhost"
}

section "The case: a package list that's behind the installed glibc ($have)"
if ! cp "$tree/sys-libs/glibc/$have.ebuild" "$tree/metadata/md5-cache/sys-libs/$have" "$saved/"; then
    fail "the package list has the installed glibc" "$(ls "$tree/sys-libs/glibc" | tr '\n' ' ')"
    finish
fi
trap put_back EXIT
# Without the prebuilt packages: what's in them changes by the day, and on some
# days they bring a newer glibc, which would hide the case.
[ ! -e "$binhost" ] || doas mv "$binhost" "$binhost.off"
# Older versions are masked by Gentoo some time after a new one is stable.
doas mkdir -p /etc/portage/package.unmask
echo "<sys-libs/$have" | doas tee /etc/portage/package.unmask/bunny-test-glibc >/dev/null
doas sed -i '/KEYWORDS=/s/\([" ]\)amd64\b/\1~amd64/' "$tree/sys-libs/glibc/$have.ebuild"
md5=$(md5sum "$tree/sys-libs/glibc/$have.ebuild" | cut -d' ' -f1)
doas sed -i -e '/^KEYWORDS=/s/\([= ]\)amd64\b/\1~amd64/' -e "s/^_md5_=.*/_md5_=$md5/" \
    "$tree/metadata/md5-cache/sys-libs/$have"
out=$(grep '^KEYWORDS=' "$tree/metadata/md5-cache/sys-libs/$have")
expect "the list calls it a testing version" "~amd64"
out=$(doas emerge --pretend --color=n --ask=n --update --deep --newuse @world 2>&1 | grep glibc)
printf '%s' "$out" | grep -q 'D.*sys-libs/glibc' && pass "on its own, emerge would take glibc back" \
    || fail "on its own, emerge would take glibc back" "so the checks below prove nothing: ${out:-no glibc in its plan}"

section "A switch keeps the glibc you have"
config
sed -i '/^packages = \[/a\  "app-text/tree",' bunny.toml
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch finishes" 0
refuse "glibc isn't in its plan" "sys-libs/glibc"
expect "it says why, in plain words" "glibc can't go back to an older one"
[ -d "/var/db/pkg/sys-libs/$have" ] && pass "the same glibc is still installed" || fail "the same glibc is still installed"
command -v tree >/dev/null && pass "the program it was asked for is there" || fail "the program it was asked for is there"
out=$(cat "$mine" 2>&1)
expect "bunny's file names exactly this version" "=sys-libs/$have ~amd64"

section "Once the list has caught up, bunny's file goes"
put_back
sed -i '/app-text\/tree/d' bunny.toml
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch finishes" 0
[ ! -e "$mine" ] && pass "the file is gone" || fail "the file is gone" "$(cat "$mine")"
refuse "and it doesn't mention glibc any more" "glibc can't go back"
finish
