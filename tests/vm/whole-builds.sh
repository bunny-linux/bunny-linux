#!/bin/sh
# Half a download is never tested as if it were bunny.
# failure case: a build cut short, one without its checksums and one that never came are each named, and the check ends with 1
# needs: file tools/test-box/check-builds.sh
#
# Made-up builds in a temporary folder, packed the way the workflows pack
# them. The workflows themselves only run from main.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# Runs the check, keeping what it said and its exit status.
try_check() { out=$(sh "$check" "$t" "$@" 2>&1); code=$?; }

check="$HOME/check-builds.sh"
t=$(mktemp -d)

new_build() {
    mkdir -p "$t/bunny-$1"
    printf 'daily/%s\tA title\tabc123\n' "$1" >"$t/bunny-$1/info"
    cp "$BUNNY" "$t/bunny-$1/bunny"
    (cd "$t/bunny-$1" && sha256sum info bunny >SHA256SUMS)
}

section "Builds that arrived whole"
new_build 1
new_build 2
try_check 1 2
status_is "the check is happy" 0
expect "it says so" "Every build arrived whole: 1 2"

section "A pull request that didn't build has only its info"
new_build 3
rm "$t/bunny-3/bunny"
(cd "$t/bunny-3" && sha256sum info >SHA256SUMS)
try_check 3
status_is "that isn't a broken download (test-prs.sh says it didn't build)" 0

section "failure case: a download that stopped halfway"
new_build 4
head -c 100000 "$BUNNY" >"$t/bunny-4/bunny"
try_check 1 4
status_is "the check fails" 1
expect "it names the build" "bunny-4 isn't the file that was built"
refuse "it doesn't blame the whole one" "bunny-1 "

section "failure case: the checksums never arrived"
new_build 5
rm "$t/bunny-5/SHA256SUMS"
try_check 5
status_is "the check fails" 1
expect "it says why" "bunny-5 came without its checksums"

section "failure case: nothing arrived"
try_check 6
status_is "the check fails" 1
expect "it says so" "bunny-6 isn't here"

rm -rf "$t"
finish
