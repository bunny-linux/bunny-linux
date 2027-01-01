#!/bin/sh
# A package that needs systemd (by its `systemd` USE flag, or always) can't
# be installed on OpenRC: bunny says that, instead of turning the flag on for
# more packages and quoting emerge's blocked packages (fixes list, 17).
# failure case: tmux with the systemd flag, a package that always needs systemd, one that also needs a testing version, and two packages that block each other; each changes nothing and says why
#
# The stand-in packages come from a tiny test repository, so nothing big is
# compiled. tmux and systemd are Gentoo's own.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

repo=/var/db/repos/bunny-test
doas mkdir -p "$repo/profiles" "$repo/metadata" /etc/portage/repos.conf
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = %s\nauto-sync = no\n' "$repo" \
    | doas tee /etc/portage/repos.conf/bunny-test.conf >/dev/null

# A package that installs one empty folder: name, keyword, what it needs,
# its flags, the rule between them.
package() {
    doas mkdir -p "$repo/bunny-test/$1"
    doas tee "$repo/bunny-test/$1/$1-1.ebuild" >/dev/null <<EBUILD
EAPI=8
DESCRIPTION="A stand-in for a test"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="$2"
IUSE="${4:-}"
REQUIRED_USE="${5:-}"
RDEPEND="${3:-}"
S="\${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/$1; }
EBUILD
}
package needs-systemd amd64 "sys-apps/systemd"
package testing-needs-systemd "~amd64" "sys-apps/systemd"
package either-one amd64 "systemd? ( sys-apps/systemd )" "systemd openrc" "^^ ( systemd openrc )"
package first amd64
package second "~amd64" "!!bunny-test/first"
doas egencache --update --repo bunny-test >/dev/null 2>&1 \
    && pass "the test repository is ready" \
    || fail "the test repository is ready" "egencache failed"

# The programs installed on purpose, to compare before and after.
world() { grep -v '^#' /var/lib/portage/world | sort; }

# After a refusal: the config ($1 is its copy) and the system are as before.
nothing_changed() {
    cmp -s "$1" bunny.toml && pass "bunny.toml is as it was" \
        || fail "bunny.toml is as it was" "$(diff "$1" bunny.toml)"
    world | cmp -s world-before.txt - \
        && pass "the list of installed programs is as it was" \
        || fail "the list of installed programs is as it was"
    # systemd-utils has a letter after the dash, systemd a number.
    if ls -d /var/db/pkg/sys-apps/systemd-[0-9]* >/dev/null 2>&1; then
        fail "systemd isn't installed" "it is"
    else
        pass "systemd isn't installed"
    fi
    refuse "no panic" "panicked at"
}

# Only what you asked for is named, never what systemd brings along (emerge
# lists those on some runs only).
one_reason() {
    reasons=$(printf '%s\n' "$out" | grep '^✗ .* needs systemd')
    if [ "$(printf '%s\n' "$reasons" | wc -l)" = 1 ]; then
        pass "it gives one reason"
    else
        fail "it gives one reason" "$reasons"
    fi
}

section "tmux with the systemd flag"
config
ls -d /var/db/pkg/app-misc/tmux-* >/dev/null 2>&1 && look "tmux was installed already"
printf '\n[pkg."app-misc/tmux"]\nuse = ["systemd"]\n' >>bunny.toml
cp bunny.toml with-flag.toml
world >world-before.txt
b add --yes --config bunny.toml app-misc/tmux
failed_with_error "it stops"
expect "it names the flag" "tmux's USE flag \`systemd\` needs systemd"
expect "it says why" "Bunny Linux starts with OpenRC"
expect "it says what to do" 'use = ["-systemd"]'
expect "it says nothing was changed" "nothing was changed"
refuse "it doesn't suggest the flag for dbus" "dbus's USE flag"
one_reason
refuse "it doesn't look for settings that can't help" "Finding them"
refuse "it doesn't quote emerge" "Conflict:"
nothing_changed with-flag.toml
look "how it reads: $(printf '%s' "$out" | grep -A8 '✗ tmux' | tr '\n' '|')"

section "bunny explain says the same about emerge's own message"
log=$(printf '%s\n' "$out" | sed -n "s/^.*emerge's full output is in \(.*\)\.$/\1/p")
if [ -n "$log" ] && doas cat "$log" >emerge.txt; then
    b explain emerge.txt
    expect "it names the flag" "tmux's USE flag \`systemd\` needs systemd"
    refuse "it doesn't suggest dbus" "dbus's USE flag"
else
    fail "bunny says where emerge's output is" "no such line, or no such file: ${log:-none}"
fi

section "Doing what it says: tmux without the flag installs"
sed -i 's/^use = \["systemd"\]/use = ["-systemd"]/' bunny.toml
b add --yes --config bunny.toml app-misc/tmux
status_is "it worked" 0
command -v tmux >/dev/null && pass "tmux is installed" || fail "tmux is installed"
cp bunny.toml with-tmux.toml
world >world-before.txt

section "A package that always needs systemd"
b add --yes --config bunny.toml bunny-test/needs-systemd
failed_with_error "it stops"
expect "it says so" "✗ needs-systemd needs systemd, which this system doesn't use."
one_reason
refuse "it doesn't blame a flag" "'s USE flag"
nothing_changed with-tmux.toml

section "The same, and only a testing version (found by the settings finder)"
b add --yes --config bunny.toml bunny-test/testing-needs-systemd
failed_with_error "it stops"
expect "it says so" "✗ testing-needs-systemd needs systemd, which this system"
one_reason
refuse "it doesn't blame a flag" "'s USE flag"
refuse "it doesn't show settings that can't help" "these settings need to change"
nothing_changed with-tmux.toml

section "systemd or OpenRC, one of them needed: it picks OpenRC"
b add --yes --config bunny.toml bunny-test/either-one
status_is "it worked" 0
[ -d /usr/share/bunny-test/either-one ] && pass "either-one is installed" \
    || fail "either-one is installed"
grep -A3 'bunny-test/either-one"\]' bunny.toml | grep -q '"openrc"' \
    && pass "bunny.toml has the openrc flag" \
    || fail "bunny.toml has the openrc flag" "$(grep -A1 'either-one' bunny.toml)"

section "Settings that aren't enough: what's still in the way, in bunny's words"
b add --yes --config bunny.toml bunny-test/first
status_is "the first one installs" 0
cp bunny.toml with-first.toml
world >world-before.txt
b add --yes --config bunny.toml bunny-test/second
failed_with_error "the second one stops"
expect "it shows the setting" "Testing versions"
expect "it says that's not enough" "Those settings aren't enough, so nothing was changed."
expect "it says what's in the way" "second and first can't be installed at the same time."
refuse "it doesn't quote emerge" "[blocks"
nothing_changed with-first.toml

finish
