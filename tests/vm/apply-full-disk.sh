#!/bin/sh
# Unhappy path: a full disk before `bunny apply` (#321, Trust; the fixes-only
# week, item 7). The disk is filled until only a little room is left; then
# `bunny apply` with one small change must stop before changing anything,
# say in plain words that the disk is full and what to free, and leave no
# half-applied generation. `bunny update` stops the same way. After the room
# is given back, the same apply finishes.
# failure case: the disk is filled to about 200 MB free before an apply
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
fill=/var/tmp/bunny-full-disk.fill
trap 'doas rm -f "$fill"' EXIT

snapshots() { doas ls /.snapshots 2>/dev/null | grep -c '^bunny-[0-9-]*$'; }
emerge_log_lines() { doas sh -c 'wc -l < /var/log/emerge.log' 2>/dev/null || echo 0; }
sum() { if [ -e "$1" ]; then doas md5sum "$1" | cut -d' ' -f1; else echo missing; fi; }
half_written() {
    doas find /etc/bunny /etc/portage /var/lib/bunny "$HOME" -maxdepth 3 \
        -name '*.bunny-new' 2>/dev/null
}
free_mb() { df --output=avail -BM "$1" | tail -1 | tr -dc '0-9'; }

# One small change: tree.
sed -i '/^packages = \[/a\  "app-text/tree",' bunny.toml
grep -q '"app-text/tree"' bunny.toml && pass "the config now lists tree" ||
    fail "the config now lists tree" "the sed didn't add it"

before_snapshots=$(snapshots)
before_lock=$(sum "$HOME/bunny.lock")
before_toml=$(sum "$HOME/bunny.toml")
lines=$(emerge_log_lines)

# ---------------------------------------------------------------------------
section "Filling the disk"
avail=$(df --output=avail -B1 / | tail -1 | tr -dc '0-9')
leave=$((200 * 1024 * 1024))
# btrfs's free figure is an estimate, so step back a little if it refuses.
for extra in 0 100 300; do
    size=$((avail - leave - extra * 1024 * 1024))
    [ "$size" -gt 0 ] || break
    doas fallocate -l "$size" "$fill" 2>/dev/null && break
    doas rm -f "$fill"
done
left=$(free_mb /)
if [ "$left" -lt 1024 ]; then
    pass "the disk is nearly full (${left} MB free on /)"
else
    fail "the disk is nearly full" "still ${left} MB free on / after filling it"
fi

# ---------------------------------------------------------------------------
section "bunny apply stops before changing anything"
ANSWERS='y' b apply bunny.toml
failed_with_error "bunny apply stops with an error"
expect "it says the disk is full" "The disk is full: only"
expect "it says nothing was changed" "Nothing was changed."
expect "it says why it stopped" "runs out of room halfway can leave programs half-installed"
expect "it says what to free" "bunny clean --keep 3"
expect "it points to the Guide" "Free up space"
refuse "it never asked to apply" "Apply these changes?"
refuse "it doesn't claim it finished" "This system now matches"
refuse "no panic" "panicked at"
look "the full-disk message: $(printf '%s\n' "$out" | grep -A6 'The disk is full' | tr '\n' '|')"

[ "$(snapshots)" -eq "$before_snapshots" ] && pass "no new snapshot was taken" ||
    fail "no new snapshot was taken" "snapshots: $before_snapshots before, $(snapshots) now"
[ "$(emerge_log_lines)" -eq "$lines" ] && pass "emerge never ran" ||
    fail "emerge never ran" "emerge.log grew"
[ "$(sum "$HOME/bunny.lock")" = "$before_lock" ] && pass "bunny.lock is untouched" ||
    fail "bunny.lock is untouched" "it changed"
[ "$(sum "$HOME/bunny.toml")" = "$before_toml" ] && pass "bunny.toml is untouched" ||
    fail "bunny.toml is untouched" "it changed"
[ -z "$(half_written)" ] && pass "nothing is left half-written" ||
    fail "nothing is left half-written" "$(half_written)"
[ ! -e /usr/bin/tree ] && pass "tree wasn't installed" ||
    fail "tree wasn't installed" "/usr/bin/tree exists"

# ---------------------------------------------------------------------------
section "bunny update stops the same way"
ANSWERS='n' b update bunny.toml
failed_with_error "bunny update stops with an error"
expect "it says the disk is full" "The disk is full: only"
expect "it names the update" "An update that runs out of room"
refuse "it never asked to update" "Update now?"
refuse "no panic" "panicked at"
[ "$(emerge_log_lines)" -eq "$lines" ] && pass "emerge still never ran" ||
    fail "emerge still never ran" "emerge.log grew"

# ---------------------------------------------------------------------------
section "With room again, the same apply finishes"
doas rm -f "$fill"
# btrfs hands deleted space back only when it commits (up to 30 seconds),
# so flush it and wait for the room to show before trying again.
doas sync
doas btrfs filesystem sync / >/dev/null 2>&1 || true
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
    left=$(free_mb /)
    [ "$left" -ge 1024 ] && break
    sleep 5
done
[ "$left" -ge 1024 ] && pass "the room is back (${left} MB free)" ||
    fail "the room is back" "only ${left} MB free"
# "Apply these changes?", then emerge's list ("Install these?"): yes to both.
ANSWERS='y
y' b apply bunny.toml
status_is "bunny apply works" 0
expect "it finished" "This system now matches"
refuse "no full-disk message now" "The disk is full"
[ -e /usr/bin/tree ] && pass "tree is installed" ||
    fail "tree is installed" "/usr/bin/tree is missing"

finish
