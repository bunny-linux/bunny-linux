#!/bin/sh
# failure case: the package list doesn't know the installed glibc, so emerge plans to take glibc back, which glibc refuses
#
# Gentoo's package list on a computer is often older than its prebuilt
# packages (roadmap fix 58). A newer glibc can come in with one of those, and
# then the list still calls it a testing version, or doesn't have it at all.
# Going by the list, emerge plans to go back, glibc refuses, and the switch
# stops. bunny keeps out every glibc older than the installed one.
#
# The list is changed by hand here. No glibc is ever installed or removed.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

tree=/var/db/repos/gentoo
mine=/etc/portage/package.mask/zz-bunny-glibc
have=$(basename "$(find /var/db/pkg/sys-libs -maxdepth 1 -name 'glibc-[0-9]*' | head -n 1)")
ebuild=$tree/sys-libs/glibc/$have.ebuild
cached=$tree/metadata/md5-cache/sys-libs/$have
manifest=$tree/sys-libs/glibc/Manifest
masks=$tree/profiles/package.mask
saved=$(mktemp -d)
binhost=/etc/portage/binrepos.conf

put_back() {
    doas cp "$saved/$have.ebuild" "$ebuild"
    doas cp "$saved/$have" "$cached"
    doas cp "$saved/Manifest" "$manifest"
    doas cp "$saved/package.mask" "$masks"
    [ ! -e "$binhost.off" ] || doas mv "$binhost.off" "$binhost"
}

if ! cp "$ebuild" "$cached" "$manifest" "$masks" "$saved/"; then
    fail "the package list has the installed glibc" "$have isn't in $tree"
    finish
fi
trap put_back EXIT
# Without the prebuilt packages: what's in them changes by the day, and on some
# days they bring a newer glibc, which would hide the case.
[ ! -e "$binhost" ] || doas mv "$binhost" "$binhost.off"
# Gentoo masks older versions some time after a new one is stable. Lifted in
# Gentoo's own file: a line in package.unmask would beat bunny's mask too.
doas sed -i 's|^<sys-libs/glibc-|#&|' "$masks"

# keeps <package>: emerge alone would take glibc back; a switch that adds
# <package> doesn't, and finishes.
keeps() {
    doas rm -f "$mine"
    out=$(doas emerge --pretend --color=n --ask=n --update --deep --newuse @world 2>&1 | grep glibc)
    if printf '%s' "$out" | grep -q 'D.*sys-libs/glibc'; then
        pass "on its own, emerge would take glibc back"
    else
        fail "on its own, emerge would take glibc back" "so the checks below prove nothing: ${out:-no glibc in its plan}"
    fi
    sed -i "/^packages = \[/a\\  \"$1\"," bunny.toml
    ANSWERS=$(printf 'y\ny') b switch bunny.toml
    status_is "the switch finishes" 0
    refuse "glibc isn't in its plan" "sys-libs/glibc"
    if [ -d "/var/db/pkg/sys-libs/$have" ]; then pass "the same glibc is still installed"
    else fail "the same glibc is still installed"; fi
    if find "/var/db/pkg/${1%/*}" -maxdepth 1 -name "${1#*/}-[0-9]*" | grep -q .; then pass "$1 is installed"
    else fail "$1 is installed"; fi
    out=$(cat "$mine" 2>&1)
    expect "bunny keeps out what's older" "<sys-libs/$have"
}

config

section "A list that calls the installed glibc a testing version ($have)"
doas sed -i '/KEYWORDS=/s/\([" ]\)amd64\b/\1~amd64/' "$ebuild"
md5=$(md5sum "$ebuild" | cut -d' ' -f1)
doas sed -i -e '/^KEYWORDS=/s/\([= ]\)amd64\b/\1~amd64/' -e "s/^_md5_=.*/_md5_=$md5/" "$cached"
keeps app-text/tree

section "A list that doesn't have it at all"
doas rm "$ebuild" "$cached"
doas sed -i "/^EBUILD $have\.ebuild /d" "$manifest"
keeps app-misc/figlet
finish
