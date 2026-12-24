#!/bin/sh
# update-keep-going waits for a settled mirror instead of failing (group 4).
# failure case: a failure that isn't the mirror's is not tried again, and still fails
# needs: file tests/vm/helpers/update-retry.sh
#
# The helper is tried with a stand-in for bunny that prints bunny's own
# words (sync_failed in crates/bunny/src/lock.rs), so this needs no network
# and no luck with the mirror. The real update is update-keep-going.sh's job.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
. "$HOME/update-retry.sh"

fake="$HOME/fake-bunny"
cat >"$fake" <<'EOF'
#!/bin/sh
# Refuses the first $REFUSE runs the way bunny does when the mirror is
# changing ($KIND=mirror) or the network is down ($KIND=network).
n=$(cat "$HOME/fake-count" 2>/dev/null || echo 0); n=$((n + 1))
echo "$n" >"$HOME/fake-count"
if [ "$n" -le "${REFUSE:-0}" ]; then
    echo "✗ Couldn't sync the package tree, so nothing was changed."
    if [ "${KIND:-mirror}" = mirror ]; then
        echo "  The download didn't match Gentoo's signed list of files. That usually means"
        echo "  the mirror was being updated at that moment, and Portage refused it to keep"
        echo "  you safe. Try again in a few minutes: \`bunny update\`."
    else
        echo "  Check your internet connection and try again."
    fi
    exit 1
fi
echo "Updated. 1 held back: app-misc/tmux"
EOF
chmod +x "$fake"

# Runs the helper in a subshell (its LOOK lines and waits shouldn't count
# as this test's own), keeping what it printed and how often bunny ran.
try_helper() {
    rm -f "$HOME/fake-count"
    said=$(REFUSE="$1" KIND="$2" sh -c '
        . "$HOME/lib.sh"; . "$HOME/update-retry.sh"
        BUNNY="$0"; UPDATE_WAIT=1
        update_until_mirror_settles "y" bunny.toml
        echo "settled=$mirror_settled code=$code"
        [ "$mirror_settled" = no ] && not_tested_mirror "the test"
        exit 0' "$fake" 2>&1)
    runs=$(cat "$HOME/fake-count" 2>/dev/null || echo 0)
}

section "A settled mirror: one run, nothing extra"
try_helper 0 mirror
[ "$runs" = 1 ] && pass "bunny ran once" || fail "bunny ran once" "it ran $runs times"
printf '%s' "$said" | grep -q 'settled=yes code=0' && pass "the update counts as done" || fail "the update counts as done" "$said"
printf '%s' "$said" | grep -q '^LOOK' && fail "no LOOK line" "$said" || pass "no LOOK line"

section "The mirror changing twice, then settled"
try_helper 2 mirror
[ "$runs" = 3 ] && pass "bunny ran three times" || fail "bunny ran three times" "it ran $runs times"
printf '%s' "$said" | grep -q 'settled=yes code=0' && pass "the third try counts" || fail "the third try counts" "$said"
printf '%s' "$said" | grep -q '^LOOK  bunny update got a settled mirror on try 3' \
    && pass "a LOOK line says it took three tries" || fail "a LOOK line says it took three tries" "$said"

section "The mirror never settles: not tested, not FAIL"
try_helper 9 mirror
[ "$runs" = "$UPDATE_TRIES" ] && pass "bunny ran $UPDATE_TRIES times, no more" || fail "bunny ran $UPDATE_TRIES times, no more" "it ran $runs times"
printf '%s' "$said" | grep -q 'settled=no' && pass "it says the mirror never settled" || fail "it says the mirror never settled" "$said"
printf '%s' "$said" | grep -q '^LOOK  NOT TESTED: the test' && pass "it prints a NOT TESTED line" || fail "it prints a NOT TESTED line" "$said"
printf '%s' "$said" | grep -q '^FAIL' && fail "no FAIL line" "$said" || pass "no FAIL line"

section "A failure that isn't the mirror's (the failure case)"
try_helper 9 network
[ "$runs" = 1 ] && pass "it isn't tried again" || fail "it isn't tried again" "it ran $runs times"
printf '%s' "$said" | grep -q 'settled=yes code=1' \
    && pass "the test's own checks get the failure (exit status 1)" \
    || fail "the test's own checks get the failure (exit status 1)" "$said"
printf '%s' "$said" | grep -q 'NOT TESTED' && fail "it isn't called not tested" "$said" || pass "it isn't called not tested"

section "The words it looks for are still bunny's"
# bunny's binary holds sync_failed's text; if it changes, the helper must too.
if grep -aqF -- "$MIRROR_CHANGING" "$BUNNY"; then
    pass "this bunny still says \"$MIRROR_CHANGING\""
else
    fail "this bunny still says \"$MIRROR_CHANGING\"" "change MIRROR_CHANGING in tests/vm/helpers/update-retry.sh to match sync_failed"
fi
rm -f "$fake" "$HOME/fake-count"
finish
