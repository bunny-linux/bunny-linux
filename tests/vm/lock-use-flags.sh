#!/bin/sh
# bunny.lock notes the USE flags each package was built with, and bunny says
# so when a package has the locked version but was built with other flags.
#
# A tiny test package stands in for a real one, so nothing big is compiled:
# bunny-test/flaggy has two flags, `ears` (on by itself) and `tail` (off).
# failure case: the lock and the system have the same versions, a package is
# rebuilt by hand with another flag, and bunny still calls them the same.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

repo=/var/db/repos/bunny-test
doas mkdir -p "$repo/profiles" "$repo/metadata" "$repo/bunny-test/flaggy" /etc/portage/repos.conf
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = %s\nauto-sync = no\n' "$repo" \
    | doas tee /etc/portage/repos.conf/eselect-flags-test.conf >/dev/null
doas tee "$repo/bunny-test/flaggy/flaggy-1.ebuild" >/dev/null <<'EBUILD'
EAPI=8
DESCRIPTION="A stand-in with two USE flags"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="amd64"
IUSE="+ears tail"
S="${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/flaggy; }
EBUILD
if doas egencache --update --repo bunny-test >/dev/null 2>&1; then
    pass "the test repository is ready"
else
    fail "the test repository is ready" "egencache failed"
fi

# The lines of the lock's [use] table.
noted() { sed -n '/^\[use\]$/,/^\[/p' bunny.lock | grep '^"'; }

section "A switch notes the flags"
# A new import, so the test repository is in the config too. (The smoke test
# made bunny.toml before the repository was there, and then every switch
# still has something to do: stop using it.)
rm -f bunny.toml
config
if grep -q '"bunny-test"' bunny.toml; then
    pass "the config has the test repository"
else
    fail "the config has the test repository" "$(grep repositories bunny.toml)"
fi
sed -i '/^packages = \[/a\  "bunny-test/flaggy",' bunny.toml
# "Apply these changes?", then "Install these?": yes to both.
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch worked" 0
refuse "no panic" "panicked at"
if noted | grep -qx '"bunny-test/flaggy" = "ears"'; then
    pass "the lock says flaggy was built with ears"
else
    fail "the lock says flaggy was built with ears" "$(grep flaggy bunny.lock)"
fi

section "They are Portage's own answer, for real packages too"
# Every tenth package in the table, asked from Portage itself.
checked=0
wrong=""
for line in $(noted | awk 'NR % 10 == 1' | sed 's/^"\([^"]*\)" = "\(.*\)"$/\1=\2/; s/ /,/g'); do
    name=${line%%=*}
    flags=$(printf '%s' "${line#*=}" | tr ',' '\n' | sort)
    version=$(sed -n '/^\[packages\]$/,/^\[use\]$/p' bunny.lock \
        | sed -n "s|^\"$name\" = \"\(.*\)\"$|\1|p")
    package="${name%%:*}-$version"
    portageq metadata / installed "$package" IUSE | tr ' ' '\n' | sed 's/^[+-]//' | sort -u >iuse.txt
    portageq metadata / installed "$package" USE | tr ' ' '\n' | sort -u >use.txt
    portage_says=$(comm -12 iuse.txt use.txt | sed '/^$/d')
    checked=$((checked + 1))
    [ "$(printf '%s\n' "$flags" | LC_ALL=C sort)" = "$(printf '%s\n' "$portage_says" | LC_ALL=C sort)" ] \
        || wrong="$wrong $package"
done
if [ "$checked" -ge 5 ] && [ -z "$wrong" ]; then
    pass "the lock's flags are Portage's, for $checked packages"
else
    fail "the lock's flags are Portage's" "checked $checked; different:${wrong:- none}"
fi

section "Nothing differs right after"
b diff bunny.toml
status_is "bunny diff finds nothing" 0
expect "it says so" "No differences"

section "The same version, rebuilt by hand with another flag"
cp bunny.lock before.lock
if said=$(doas env USE="tail -ears" emerge --oneshot --quiet --usepkg=n bunny-test/flaggy 2>&1); then
    pass "emerge rebuilt it"
else
    fail "emerge rebuilt it" "$(printf '%s' "$said" | tail -n 5)"
fi
b diff bunny.toml
status_is "bunny diff no longer calls them the same" 1
expect "it says what kind of difference" "Same versions, built with other USE flags (bunny.lock)"
expect "it says what's on here" "system only   tail"
expect "and what the lock has" "lock only     ears"
refuse "it doesn't call it another version" "Versions (bunny.lock)"
look "how bunny diff reads: $(printf '%s' "$out" | tr '\n' '|')"
b plan bunny.toml
expect "bunny plan says it too" "Same versions, built with other USE flags"
b status bunny.toml
expect "bunny status: the versions still match" "packages match bunny.lock"
expect "and one was built differently" "One was built with other USE flags"
if cmp -s before.lock bunny.lock; then
    pass "looking didn't change the lock"
else
    fail "looking didn't change the lock"
fi

section "A switch with nothing else to do notes them"
# As if the package tree was synced after the lock was written.
sed -i 's/^timestamp = ".*"/timestamp = "Sun, 01 Nov 2026 00:45:01 +0000"/' bunny.lock
b switch bunny.toml
status_is "the switch worked" 0
expect "it says what changed" "bunny-test/flaggy: +tail -ears"
b diff bunny.toml
refuse "then the flags don't differ" "built with other USE flags"
if grep -q '^timestamp = "Sun, 01 Nov 2026' bunny.lock; then
    expect "the moved package tree is still a difference" "package tree"
else
    look "Gentoo's tree has no timestamp in this lock, so the moved tree wasn't tried"
fi
cp before.lock bunny.lock
b lock bunny.toml

section "A lock from an older bunny, without flags"
sed -i '/^\[use\]$/,$d' bunny.lock
b diff bunny.toml
status_is "it still matches" 0
expect "bunny says the flags aren't noted yet" "doesn't note USE flags yet"
b switch bunny.toml
expect "the next switch adds them, and says so" "now also notes the USE flags"
if noted | grep -q '^"bunny-test/flaggy" = "tail"$'; then
    pass "the flags are in the lock"
else
    fail "the flags are in the lock" "$(grep flaggy bunny.lock)"
fi

finish
