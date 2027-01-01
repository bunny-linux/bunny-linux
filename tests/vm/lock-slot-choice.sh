#!/bin/sh
# When bunny.lock holds back a newer slot a package picks by itself (the G16,
# December 16: Firefox picked LLVM 23 while the lock held lld at 22), bunny
# says so in plain words and asks: keep what you have, let it in, or stop.
#
# A tiny test repository stands in for LLVM and Firefox, so nothing big is
# compiled: bunny-test/slotty in slots 1 and 2 (like lld 22 and 23), and two
# programs that pick slot 2 by themselves with a flag (like llvm_slot_23).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

repo=/var/db/repos/bunny-test
doas mkdir -p "$repo/profiles" "$repo/metadata" "$repo/bunny-test/slotty" \
    "$repo/bunny-test/needs-slotty" "$repo/bunny-test/needs-slotty-too" /etc/portage/repos.conf
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = %s\nauto-sync = no\n' "$repo" \
    | doas tee /etc/portage/repos.conf/bunny-test.conf >/dev/null
for v in 1 2; do
    doas tee "$repo/bunny-test/slotty/slotty-$v.ebuild" >/dev/null <<EOF
EAPI=8
DESCRIPTION="A stand-in for lld, slot $v"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="$v"
KEYWORDS="amd64"
S="\${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/slotty-$v; }
EOF
done
for p in needs-slotty needs-slotty-too; do
    doas tee "$repo/bunny-test/$p/$p-1.ebuild" >/dev/null <<'EOF'
EAPI=8
DESCRIPTION="A stand-in for Firefox: picks slotty 2 by itself"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="amd64"
IUSE="slotty_slot_1 +slotty_slot_2"
REQUIRED_USE="^^ ( slotty_slot_1 slotty_slot_2 )"
RDEPEND="slotty_slot_1? ( bunny-test/slotty:1 ) slotty_slot_2? ( bunny-test/slotty:2 )"
S="${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/${PN}; }
EOF
done
# The metadata cache is where bunny reads a package's flags from.
doas egencache --update --repo bunny-test >/dev/null 2>&1 \
    && pass "the test repository is ready" \
    || fail "the test repository is ready" "egencache failed"

config
add_package() { sed -i "/^packages = \[/a\\  \"$1\"," bunny.toml; }

section "slotty 1 is installed and locked (like lld 22)"
add_package "bunny-test/slotty:1"
# "Apply these changes?", then "Install these?" (the VM's config from
# `bunny import` also rebuilds a few packages, so the list is longer than
# the plan): yes to both.
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
grep -q '"bunny-test/slotty" = "1"' bunny.lock && pass "the lock has slotty 1" \
    || fail "the lock has slotty 1" "$(grep slotty bunny.lock)"
doas grep -qx '>bunny-test/slotty-1' /etc/portage/package.mask/zz-bunny-lock \
    && pass "it's pinned: nothing newer than 1" || fail "it's pinned: nothing newer than 1"

section "A program that picks slotty 2 by itself: stop (3)"
add_package "bunny-test/needs-slotty"
cp bunny.toml before.toml
ANSWERS=$(printf 'y\n3') b switch bunny.toml
expect "it says what the lock holds back" "bunny.lock is holding back slotty 2, which needs-slotty needs."
expect "it says what's installed" "slotty 1 (slot 1)"
expect "it names the flag" "with its USE flag slotty_slot_2"
expect "it offers to keep slot 1" "1) Keep slotty 1: needs-slotty uses the one you have"
expect "it offers to let slot 2 in" "2) Let slotty 2 in for this switch, beside slotty 1."
expect "it says nothing changed" "Nothing was changed."
refuse "it doesn't call it Gentoo's block" "Gentoo has blocked"
refuse "it doesn't show emerge's raw message" "have been masked"
refuse "no panic" "panicked at"
[ -d /usr/share/bunny-test/needs-slotty ] && fail "needs-slotty isn't installed" "it is" \
    || pass "needs-slotty isn't installed"
cmp -s before.toml bunny.toml && pass "bunny.toml is as it was" || fail "bunny.toml is as it was"

section "The same with --yes (failure case: bunny can't ask)"
b switch bunny.toml --yes
failed_with_error "it stops"
expect "it says why it didn't ask" "bunny didn't ask, because of --yes."
expect "it prints the lines to add" 'use = ["slotty_slot_1", "-slotty_slot_2"]'
cmp -s before.toml bunny.toml && pass "bunny.toml is as it was" || fail "bunny.toml is as it was"

section "Keep what you have (1)"
# Apply, keep (1), then the switch runs again: apply, install.
ANSWERS=$(printf 'y\n1\ny\ny') b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
expect "it added the flags" "Added them to"
grep -q '"slotty_slot_1", "-slotty_slot_2"' bunny.toml && pass "bunny.toml has the flags" \
    || fail "bunny.toml has the flags" "$(grep -A2 needs-slotty bunny.toml)"
[ -d /usr/share/bunny-test/needs-slotty ] && pass "needs-slotty is installed" \
    || fail "needs-slotty is installed"
[ -d /usr/share/bunny-test/slotty-2 ] && fail "slotty 2 didn't come in" "it did" \
    || pass "slotty 2 didn't come in"

section "Let it in for this switch (2)"
add_package "bunny-test/needs-slotty-too"
# Apply, let it in (2), then the switch runs again: apply, install.
ANSWERS=$(printf 'y\n2\ny\ny') b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
expect "it asked" "bunny.lock is holding back slotty 2, which needs-slotty-too needs."
[ -d /usr/share/bunny-test/slotty-2 ] && pass "slotty 2 came in" || fail "slotty 2 came in"
[ -d /usr/share/bunny-test/slotty-1 ] && pass "slotty 1 is still there" || fail "slotty 1 is still there"
grep -q '"bunny-test/slotty:1"' bunny.lock && grep -q '"bunny-test/slotty:2"' bunny.lock \
    && pass "the lock records both slots" || fail "the lock records both slots" "$(grep slotty bunny.lock)"
doas grep -qx '>bunny-test/slotty-2:2' /etc/portage/package.mask/zz-bunny-lock \
    && pass "both are pinned again afterwards" || fail "both are pinned again afterwards"
look "how the question reads: $(printf '%s' "$out" | grep -A12 'holding back' | head -14 | tr '\n' '|')"

finish
