#!/bin/sh
# A package asked for with a slot (`www-client/firefox:rapid`, roadmap fix
# 52): the install list puts it first, as what you asked for, instead of
# among the packages the others need. Every question gets a no, so nothing
# is installed.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The first question applies bunny's own settings; the next one is the
# install list's.
ask_for() {
    cp "$HOME/bunny.toml.before" "$HOME/bunny.toml"
    sed -i "s|^packages = \[|packages = [\n    \"$1\",|" bunny.toml
    ANSWERS="$(printf 'y\nn')" b switch bunny.toml
    refuse "no panic" "panicked at"
    list=$(printf '%s\n' "$out" | sed -n '/^emerge will install/,/Install these/p')
}

# Whether $1 is in emerge's list, above "And … packages it needs".
is_first() {
    printf '%s\n' "$list" | sed '/^  And [0-9]* package/,$d' \
        | grep -qE "^ +\+ $1 "
}

config
cp bunny.toml bunny.toml.before
tree_there() { ls -d /var/db/pkg/app-text/tree-* >/dev/null 2>&1; }
if tree_there; then look "app-text/tree is already on this VM, so the checks below can fail"; fi

section "Without a slot, to compare"
ask_for "app-text/tree"
if is_first "app-text/tree"; then pass "it's at the top of the list"
else fail "it's at the top of the list" "$list"; fi

section "With a slot"
ask_for "app-text/tree:0"
if is_first "app-text/tree"; then pass "it's at the top of the list too"
else fail "it's at the top of the list too" "$list"; fi

section "One that needs others, with a ready-made version"
# LibreOffice has a -bin package and needs plenty of others.
ask_for "app-office/libreoffice:0"
if printf '%s\n' "$out" | grep -q "these settings need to change"; then
    look "LibreOffice needs settings first on this VM, so its list wasn't reached"
elif [ -z "$list" ]; then
    look "No list for LibreOffice on this VM: $(printf '%s\n' "$out" | tail -n 3)"
else
    if is_first "app-office/libreoffice"; then pass "it's above the packages it needs"
    else fail "it's above the packages it needs" "$list"; fi
fi

# failure case: a slot that doesn't exist stops before anything is installed
section "A slot that doesn't exist"
ask_for "app-text/tree:nonsense"
failed_with_error "bunny stops"
refuse "and doesn't offer to install it" "Install these?"

section "Nothing was installed"
if tree_there; then fail "app-text/tree isn't installed" "it is"
else pass "app-text/tree isn't installed"; fi

# One slot installed, the other one asked for, and bunny.lock holding the new
# one back (#605's test, December 30: firefox-bin esr to rapid). bunny used to
# install nothing and then remove the old one. A tiny test repository stands
# in for Firefox: slots old and new, which can't be installed together.
section "Moving to another slot"
cp bunny.toml.before bunny.toml
repo=/var/db/repos/bunny-test
doas mkdir -p "$repo/profiles" "$repo/metadata" "$repo/bunny-test/twoslots" /etc/portage/repos.conf
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = %s\nauto-sync = no\n' "$repo" \
    | doas tee /etc/portage/repos.conf/bunny-test.conf >/dev/null
for v in 1:old:new 2:new:old; do
    n=${v%%:*} rest=${v#*:}
    doas tee "$repo/bunny-test/twoslots/twoslots-$n.ebuild" >/dev/null <<EOF
EAPI=8
DESCRIPTION="A stand-in for Firefox, slot ${rest%:*}"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="${rest%:*}"
KEYWORDS="amd64"
RDEPEND="!bunny-test/twoslots:${rest#*:}"
S="\${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/twoslots-${rest%:*}; }
EOF
done
doas egencache --update --repo bunny-test >/dev/null 2>&1 \
    && pass "the test repository is ready" \
    || fail "the test repository is ready" "egencache failed"
has() {
    if [ -d "/usr/share/bunny-test/twoslots-$1" ]; then pass "$2"
    else fail "$2" "$(ls /usr/share/bunny-test 2>&1)"; fi
}
sed -i '/^packages = \[/a\  "bunny-test/twoslots:old",' bunny.toml
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the old one's switch worked" 0
has old "the old one is installed"

# failure case: bunny can't ask, so the old one has to stay
sed -i 's|twoslots:old|twoslots:new|' bunny.toml
b switch bunny.toml --yes
failed_with_error "with --yes it stops"
expect "it says what the lock holds back" "bunny.lock is holding back twoslots new."
refuse "it doesn't say all is well" "This system now matches"
has old "the old one is still installed"

# Apply, let it in (1), then the switch runs again: apply, install.
ANSWERS=$(printf 'y\n1\ny\ny\ny') b switch bunny.toml
status_is "letting it in works" 0
expect "it asked first" "Let twoslots new in"
has new "the new one is installed"
finish
