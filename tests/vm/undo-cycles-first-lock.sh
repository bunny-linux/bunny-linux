#!/bin/sh
# The daytime undo cycles start from a real bunny.lock, and put it back the
# same way after each undo (tools/test-box/daytime.sh). bunny is unchanged:
# this checks the steps the round relies on, with the same commands.
# failure case: a lock left over from an add (naming a package that isn't
# installed, owned by root as `bunny add` leaves it) is caught by bunny diff,
# and putting the saved lock back clears it.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "bunny import writes no lock (why the round runs bunny lock)"
rm -f bunny.toml bunny.lock bunny.lock.before
config
if [ -f bunny.lock ]; then
    look "bunny import wrote a bunny.lock now: the round's own bunny lock just updates it"
else
    pass "bunny import alone leaves no bunny.lock to put back"
fi

section "The lock the round starts from"
# The same command as the round, run as the user (no doas).
b lock bunny.toml
status_is "bunny lock works as the user" 0
expect "it says it saved the lock" "Saved"
if [ -f bunny.lock ] && grep -q '^\[packages\]' bunny.lock; then
    pass "bunny.lock is there, with its packages"
else
    fail "bunny.lock is there, with its packages" "$(ls -l bunny.lock 2>&1)"
fi
cp bunny.lock bunny.lock.before

b diff bunny.toml
refuse "right after bunny lock, bunny diff finds no version differences" "Versions (bunny.lock)"
refuse "bunny diff: no panic" "panicked at"
look "bunny diff's exit status on the fresh VM: $code (1 means it found something else to show; its Versions part is what this test checks)"
# What else it found matters to the daytime round: after an undo the system
# is back to this fresh state, and the round wants bunny diff to exit 0.
if [ "$code" != 0 ]; then
    look "what bunny diff found on the fresh VM (if this is still there after an undo, the round's check fails for it):"
    printf '%s\n' "$out" | head -n 25 | sed 's/^/      | /'
    # bunny diff counts some changes it doesn't list (roadmap fix 47);
    # bunny plan lists every change, so it names the one diff left out.
    b plan bunny.toml
    look "what bunny plan says a switch would change on the fresh VM (names what bunny diff counted but didn't list):"
    printf '%s\n' "$out" | head -n 25 | sed 's/^/      | /'
fi

section "Failure case: the lock left over from an add"
# What happened on issue #499: the lock written by `bunny add` names what
# that add brought in, and the undo took those packages away again.
sed -i '/^\[packages\]/a "app-misc/not-installed-here" = "1.0"' bunny.lock
doas chown root:root bunny.lock
b diff bunny.toml
expect "bunny diff names the package that's locked but not installed" "app-misc/not-installed-here   1.0 locked, not installed"
failed_with_error "bunny diff says the system doesn't match"

section "Putting the saved lock back, as the round does"
# The same line as tools/test-box/daytime.sh after each undo. A plain cp
# can't write over a lock owned by root; removing it from your own home
# folder works.
rm -f bunny.lock; cp bunny.lock.before bunny.lock
if cmp -s bunny.lock bunny.lock.before && [ "$(stat -c %U bunny.lock)" = "$(id -un)" ]; then
    pass "the saved lock is back, owned by the user"
else
    fail "the saved lock is back, owned by the user" "$(ls -l bunny.lock 2>&1)"
fi
b diff bunny.toml
refuse "bunny diff finds no version differences again" "Versions (bunny.lock)"
refuse "the made-up package is gone from what it shows" "not-installed-here"

finish
