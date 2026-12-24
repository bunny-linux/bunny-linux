# A helper for the VM tests that run `bunny update` (update-keep-going.sh).
# A test gets this file with
#   # needs: file tests/vm/helpers/update-retry.sh
# near its top, and reads it with `. "$HOME/update-retry.sh"` after lib.sh.
# (It lives in helpers/ so the runner doesn't take it for a test.)
#
# Why it exists: `bunny update` downloads Gentoo's package tree first. When
# the mirror is being updated during that download, Portage finds files that
# don't match Gentoo's signed list ("Manifest verification failed"), and
# bunny rightly refuses the download and changes nothing (December 24's run
# of main: update-keep-going failed 5 checks that never got to run). That is
# the mirror's moment, not something the test checks, so the test waits a
# few minutes and tries again, the way bunny's own message tells a person to.
#
# shellcheck shell=sh
# $out comes from lib.sh; $mirror_settled is read by the test:
# shellcheck disable=SC2154,SC2034

# What bunny says when the download didn't match Gentoo's signed list
# (sync_failed in crates/bunny/src/lock.rs). Only this refusal is tried
# again: any other failure goes to the test's checks as it is.
MIRROR_CHANGING="didn't match Gentoo's signed list of files"

# How many times to run `bunny update` in all, and how long to wait between
# tries. Gentoo's mirrors take a few minutes to update, so three waits of
# three minutes see most of them through without making a normal run slower.
UPDATE_TRIES="${UPDATE_TRIES:-4}"
UPDATE_WAIT="${UPDATE_WAIT:-180}"

# Runs `b update <args>` with the answers in $1, again after a wait while
# bunny refuses the download because the mirror was changing. Afterwards
# $out and $code are from the last try, as after `b`, and $mirror_settled
# is "no" when every try was refused that way (the test can't check what it
# is for: say "not tested", never PASS or FAIL).
#   update_until_mirror_settles "$(printf 'y\ny')" bunny.toml
update_until_mirror_settles() {
    answers="$1"; shift
    try=1
    while :; do
        ANSWERS="$answers" b update "$@"
        if ! printf '%s' "$out" | grep -qF -- "$MIRROR_CHANGING"; then
            mirror_settled=yes
            [ "$try" -gt 1 ] && look "bunny update got a settled mirror on try $try of $UPDATE_TRIES (the earlier tries were refused while Gentoo's mirror was changing)"
            return 0
        fi
        if [ "$try" -ge "$UPDATE_TRIES" ]; then
            mirror_settled=no
            return 0
        fi
        echo "      (try $try of $UPDATE_TRIES: Gentoo's mirror was changing, and bunny refused the download; waiting $UPDATE_WAIT seconds)"
        sleep "$UPDATE_WAIT"
        try=$((try + 1))
    done
}

# One LOOK line saying the checks that follow an update weren't run, and
# why, with the end of bunny's last output. Not a FAIL: bunny did the right
# thing, and nothing it's meant to do was tested.
not_tested_mirror() {
    look "NOT TESTED: $1. Gentoo's mirror was changing on all $UPDATE_TRIES tries, $UPDATE_WAIT seconds apart, so bunny refused the download each time (rightly) and nothing after it could be checked. The next run will try again."
    show
}
