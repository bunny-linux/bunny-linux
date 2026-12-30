#!/bin/sh
# When an install needs other settings first (a testing version, a USE flag),
# bunny shows the lines to write in bunny.toml (roadmap fix 53): above the
# question, again after a no, and without a question when the config says
# `needed_settings = "show"`.
#
# A tiny test repository stands in for the real programs, so nothing big is
# compiled: bunny-test/newest is only a testing version and needs
# bunny-test/helper with its flag "extra", which is off by default.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

repo=/var/db/repos/bunny-test
doas mkdir -p "$repo/profiles" "$repo/metadata" "$repo/bunny-test/newest" \
    "$repo/bunny-test/helper" /etc/portage/repos.conf
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = %s\nauto-sync = no\n' "$repo" \
    | doas tee /etc/portage/repos.conf/bunny-test.conf >/dev/null
doas tee "$repo/bunny-test/helper/helper-1.ebuild" >/dev/null <<'EOF'
EAPI=8
DESCRIPTION="A stand-in for a library with an optional feature"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="amd64"
IUSE="extra other"
S="${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/helper; }
EOF
doas tee "$repo/bunny-test/newest/newest-1.ebuild" >/dev/null <<'EOF'
EAPI=8
DESCRIPTION="A stand-in for a program with only a testing version"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="~amd64"
RDEPEND="bunny-test/helper[extra]"
S="${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/newest; }
EOF
doas egencache --update --repo bunny-test >/dev/null 2>&1 \
    && pass "the test repository is ready" \
    || fail "the test repository is ready" "egencache failed"

config
sed -i '/^packages = \[/a\  "bunny-test/newest",' bunny.toml
cp bunny.toml before.toml
unchanged() {
    if cmp -s "$1" bunny.toml; then pass "bunny.toml is as it was"
    else fail "bunny.toml is as it was" "$(diff "$1" bunny.toml | head -5)"; fi
    if [ -d /usr/share/bunny-test/newest ]; then fail "nothing was installed" "newest is"
    else pass "nothing was installed"; fi
}
# The lines from "Add these lines …" on, as someone would copy them.
to_copy() {
    printf '%s\n' "$out" | sed -n '/Add these lines at the end of/,/^Then run/p' \
        | sed -n 's/^    //p'
}

section "No: it shows the lines again and stops"
ANSWERS=$(printf 'y\nn') b switch bunny.toml
expect "it says what has to change" "To install this, these settings need to change:"
expect "it shows them as lines" "As lines in"
expect "the testing version's line" 'keywords = ["~amd64"]'
expect "the flag's line" 'use = ["extra"]'
expect "it asks who writes them" "Should bunny write them for you and continue?"
expect "it says nothing changed" "Nothing was changed. Add these lines at the end of"
expect "it says what to do then" "Then run"
refuse "no panic" "panicked at"
unchanged before.toml
to_copy > lines.txt
look "the lines to copy: $(tr '\n' '|' < lines.txt)"

section "A package with a section already"
printf '\n[pkg."bunny-test/helper"]\nuse = ["other"]\n' >> bunny.toml
cp bunny.toml with-section.toml
ANSWERS=$(printf 'y\nn') b switch bunny.toml
expect "it says there's a section already" "already has a section for this package"
expect "it shows the whole section" 'use = ["other", "extra"]'
unchanged with-section.toml
cp before.toml bunny.toml

section "needed_settings = \"show\": never asked"
config_add system 'needed_settings = "show"'
cp bunny.toml show.toml
ANSWERS=$(printf 'y\ny\ny\ny') b switch bunny.toml
failed_with_error "it stops"
expect "it says why" "bunny only shows needed settings here"
expect "it shows the lines" 'keywords = ["~amd64"]'
refuse "it doesn't ask" "Should bunny write them"
unchanged show.toml

# failure case: a value that doesn't exist is refused before anything happens
section "A wrong value"
sed -i 's/^needed_settings = .*/needed_settings = "never"/' bunny.toml
b check bunny.toml
failed_with_error "bunny check refuses it"
expect "it names the two values" "show"
cp before.toml bunny.toml

section "The copied lines work"
{ echo; cat lines.txt; } >> bunny.toml
b check bunny.toml
status_is "bunny check finds no problems" 0
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch worked" 0
refuse "it needs nothing more" "these settings need to change"
if [ -d /usr/share/bunny-test/newest ]; then pass "it's installed"
else fail "it's installed"; fi
finish
