#!/bin/sh
# When bunny.lock holds back several packages a program needs (the G16,
# December 29: a newer Firefox needed newer nspr, nss and libaom), bunny finds
# all of them first and asks once, not once per package.
#
# A tiny test repository stands in for them, so nothing big is compiled: six
# libraries, and then programs that need newer versions of them. The first one
# needs five: one more than bunny used to get through before it gave up.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

repo=/var/db/repos/bunny-test
pins=/etc/portage/package.mask/zz-bunny-lock
libs="one two three four five six"

# ebuild <name> <version> <what it needs> [keywords]
ebuild() {
    doas mkdir -p "$repo/bunny-test/$1"
    doas tee "$repo/bunny-test/$1/$1-$2.ebuild" >/dev/null <<EOF
EAPI=8
DESCRIPTION="A stand-in"
HOMEPAGE="https://example.org"
LICENSE="GPL-2"
SLOT="0"
KEYWORDS="${4:-amd64}"
RDEPEND="$3"
S="\${WORKDIR}"
src_install() { keepdir /usr/share/bunny-test/$1-$2; }
EOF
}
cache() {
    doas egencache --update --repo bunny-test >/dev/null 2>&1 \
        && pass "$1" || fail "$1" "egencache failed"
}
add_package() { sed -i "/^packages = \[/a\\  \"$1\"," bunny.toml; }
# has <folder in /usr/share/bunny-test> <what's checked>
has() { if [ -d "/usr/share/bunny-test/$1" ]; then pass "$2"; else fail "$2" "$1 isn't installed"; show; fi; }
hasnt() { if [ -d "/usr/share/bunny-test/$1" ]; then fail "$2" "$1 is installed"; show; else pass "$2"; fi; }
# printed <number> <text> <what's checked>: how often bunny printed it
printed() {
    n=$(printf '%s\n' "$out" | grep -cF -- "$2")
    if [ "$n" = "$1" ]; then pass "$3"; else fail "$3" "\"$2\" came $n times, expected $1"; show; fi
}
pins_are_back() {
    doas cmp -s "$pins" pins.before && pass "the version pins are as they were" \
        || fail "the version pins are as they were" "$(doas diff pins.before "$pins")"
}

doas mkdir -p "$repo/profiles" "$repo/metadata" /etc/portage/repos.conf
echo bunny-test | doas tee "$repo/profiles/repo_name" "$repo/profiles/categories" >/dev/null
printf 'masters = gentoo\nthin-manifests = true\nsign-manifests = false\n' \
    | doas tee "$repo/metadata/layout.conf" >/dev/null
printf '[bunny-test]\nlocation = %s\nauto-sync = no\n' "$repo" \
    | doas tee /etc/portage/repos.conf/bunny-test.conf >/dev/null
all=""
for lib in $libs; do
    ebuild "$lib" 1 ""
    all="$all bunny-test/$lib"
done
ebuild old-program 1 "$all"
cache "the test repository is ready"

config
section "Six libraries, installed and locked"
add_package "bunny-test/old-program"
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch worked" 0
has six-1 "the libraries are installed"
doas cp "$pins" pins.before
grep -qx '>bunny-test/five-1' pins.before && pass "they're pinned" || fail "they're pinned"

# The newer versions, and programs that need them.
for lib in $libs; do
    ebuild "$lib" 2 ""
    ebuild "$lib" 3 ""
done
ebuild new-program 1 ">=bunny-test/one-2 >=bunny-test/two-2 >=bunny-test/three-2 >=bunny-test/four-2 >=bunny-test/five-2"
ebuild testing-program 1 ">=bunny-test/six-3" "~amd64"
cache "newer versions came out"

# failure case: you say no (2)
section "A program that needs five newer ones: stop (2)"
add_package "bunny-test/new-program"
cp bunny.toml before.toml
ANSWERS=$(printf 'y\n2') b switch bunny.toml
expect "it says how many" "bunny.lock is holding back 5 packages:"
for lib in one two three four five; do
    expect "it names $lib" "a newer $lib, which new-program needs (you have 1)"
done
refuse "it leaves out what nobody needs newer" "a newer six"
printed 1 "What would you like to do?" "it asks once"
expect "it offers to let them all in" "1) Let all 5 in for this switch."
expect "it says nothing changed" "Nothing was changed."
refuse "no panic" "panicked at"
look "how it reads: $(printf '%s' "$out" | grep -A16 'bunny.lock is in the way' | tr '\n' '|')"
hasnt new-program-1 "the program isn't installed"
has one-1 "the libraries are as they were"
pins_are_back
cmp -s before.toml bunny.toml && pass "bunny.toml is as it was" || fail "bunny.toml is as it was"

# failure case: bunny can't ask
section "The same with --yes"
b switch bunny.toml --yes
failed_with_error "it stops"
expect "it says why it didn't ask" "bunny didn't ask, because of --yes."
expect "it still names all of them" "bunny.lock is holding back 5 packages:"
hasnt new-program-1 "the program isn't installed"
pins_are_back

section "Let them in (1)"
# Apply, let them in (1), then straight to the install.
ANSWERS=$(printf 'y\n1\ny') b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
printed 1 "What would you like to do?" "it asks once"
printed 1 "Apply these changes?" "it doesn't ask about the same plan again"
has new-program-1 "the program is installed"
for lib in one two three four five; do has "$lib-3" "$lib moved"; done
has six-1 "six, which it didn't need, stayed"
grep -q '"bunny-test/five" = "3"' bunny.lock && pass "bunny.lock has the new versions" \
    || fail "bunny.lock has the new versions" "$(grep bunny-test bunny.lock)"
doas grep -qx '>bunny-test/five-3' "$pins" && pass "they're pinned again" || fail "they're pinned again"

# A testing version as well: bunny finds both what the lock holds back and
# the setting that's needed, and asks about each once.
section "A program that also needs a setting"
add_package "bunny-test/testing-program"
# Apply, let it in (1), write the setting, apply the new plan, install.
ANSWERS=$(printf 'y\n1\ny\ny\ny') b switch bunny.toml
status_is "the switch worked" 0
expect "it says what the lock holds back" "bunny.lock is holding back a newer six, which testing-program needs."
printed 1 "What would you like to do?" "it asks about the lock once"
printed 1 "Should bunny write them for you and continue?" "it asks about the setting once"
has testing-program-1 "the program is installed"
has six-3 "six moved"
grep -A1 'pkg."bunny-test/testing-program"' bunny.toml | grep -q '~amd64' \
    && pass "bunny.toml has the setting" || fail "bunny.toml has the setting"

finish
