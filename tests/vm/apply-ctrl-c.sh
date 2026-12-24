#!/bin/sh
# Unhappy path: Ctrl+C in the middle of `bunny apply` (#321, Trust; the
# fixes-only week, item 6). An apply with one small change is interrupted
# while emerge installs; then: the last finished change is still the one
# before, `bunny status` says what happened in plain words, nothing is left
# half-written (/etc/bunny, /etc/portage, bunny.lock, bunny's own notes),
# and the next `bunny apply` finishes cleanly.
# failure case: Ctrl+C (SIGINT to the whole process group) while emerge runs
# The VM is thrown away after the test, so nothing is tidied at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
snapshots() { doas ls /.snapshots 2>/dev/null | grep -c '^bunny-[0-9-]*$'; }
emerge_log_lines() { doas sh -c 'wc -l < /var/log/emerge.log' 2>/dev/null || echo 0; }
sum() { if [ -e "$1" ]; then doas md5sum "$1" | cut -d' ' -f1; else echo missing; fi; }
half_written() {
    doas find /etc/bunny /etc/portage /var/lib/bunny "$HOME" -maxdepth 3 \
        -name '*.bunny-new' 2>/dev/null
}
last_change() { "$BUNNY" status bunny.toml 2>&1 | grep 'Last change' | sed 's/(.*//'; }

# One small change: Go. It's a big download, so there's time to press
# Ctrl+C once emerge has started.
sed -i '/^packages = \[/a\  "dev-lang/go",' bunny.toml
grep -q '"dev-lang/go"' bunny.toml && pass "the config now lists Go" ||
    fail "the config now lists Go" "the sed didn't add it"

before_snapshots=$(snapshots)
before_lock=$(sum "$HOME/bunny.lock")
before_toml=$(sum "$HOME/bunny.toml")
before_last=$(last_change)
lines=$(emerge_log_lines)

# ---------------------------------------------------------------------------
section "Ctrl+C while bunny apply installs"
# As in a terminal, the signal goes to bunny's whole process group (bunny,
# doas, emerge): setsid gives it a group of its own. y to the plan, y to
# emerge's list if it asks.
(
    printf 'y\ny\n' | setsid "$BUNNY" apply bunny.toml >/tmp/apply-ctrlc.out 2>&1
    echo $? >/tmp/apply-ctrlc.code
) &
started=""
i=0
while [ $i -lt 600 ]; do
    [ "$(emerge_log_lines)" -gt "$lines" ] && { started=1; break; }
    sleep 1
    i=$((i + 1))
done
pid=$(pgrep -o -f "apply bunny.toml" || true)
if [ -n "$started" ] && [ -n "$pid" ]; then
    pgid=$(ps -o pgid= -p "$pid" | tr -d ' ')
    sleep 2
    # emerge runs as root, so the group's signal is sent as root.
    doas kill -INT -- "-$pgid"
    pass "Ctrl+C was pressed once emerge had started"
else
    fail "Ctrl+C was pressed once emerge had started" "emerge didn't start within 10 minutes"
fi
i=0
while [ ! -s /tmp/apply-ctrlc.code ] && [ $i -lt 180 ]; do
    sleep 1
    i=$((i + 1))
done
out=$(cat /tmp/apply-ctrlc.out)
code=$(cat /tmp/apply-ctrlc.code 2>/dev/null || echo "still running")
failed_with_error "bunny apply stops with an error"
expect "it says it was stopped with Ctrl+C" "Stopped with Ctrl+C while installing."
expect "it offers to undo the whole attempt" "bunny rollback"
expect "it says how to finish the job" "picks up where this stopped"
refuse "it doesn't claim it finished" "This system now matches"
refuse "no panic" "panicked at"

# ---------------------------------------------------------------------------
section "Still on the system from before"
if [ "$(snapshots)" -gt "$before_snapshots" ]; then
    pass "the snapshot from before the apply is kept (the way back)"
else
    fail "the snapshot from before the apply is kept (the way back)" \
        "snapshots: $before_snapshots before, $(snapshots) now"
fi
now_last=$(last_change)
if [ "$now_last" = "$before_last" ]; then
    pass "the last finished change is still the one from before"
else
    fail "the last finished change is still the one from before" "before: $before_last; now: $now_last"
fi
if pgrep -f "bin/emerge " >/dev/null 2>&1; then
    fail "emerge stopped too" "an emerge is still running"
else
    pass "emerge stopped too"
fi

# ---------------------------------------------------------------------------
section "bunny status says what happened"
b status bunny.toml
expect "it names the stopped apply" "Unfinished    a switch was stopped with Ctrl+C"
expect "it says what the apply was doing" "It was doing: + go"
# The commands need root, so status puts the admin command (doas here,
# sudo on a sudo system) in front, each on a line of its own to copy.
expect "it says how to finish it, on its own line" "                  doas bunny switch"
expect "it says how to undo it, on its own line" "                  doas bunny rollback"
refuse "it doesn't say all is in order" "Everything is in order."
refuse "another bunny isn't still holding the lock" "is running right now"
# The Unfinished line and the lines under it, in characters (awk counts
# bytes, and ✓ ⚠ ✗ are three each). The other status lines are item 3's.
widest=$(printf '%s\n' "$out" | python3 -c '
import sys
lines = sys.stdin.read().splitlines()
start = next((i for i, l in enumerate(lines) if "Unfinished" in l), None)
block = []
if start is not None:
    block = [lines[start]]
    for l in lines[start + 1:]:
        if not l.startswith("  "):
            break
        block.append(l)
print(max((len(l) for l in block), default=0))
')
[ "$widest" -le 80 ] && pass "the Unfinished lines fit 80 columns" ||
    fail "the Unfinished lines fit 80 columns" "widest: $widest"
# The Unfinished lines themselves, for the LOOK below (show would print
# the end of status, which is other lines).
printf '%s\n' "$out" | sed -n '/Unfinished/,/^[^ ]/p' | sed '$!b; /^[^ ]/d' | sed 's/^/      | /'
look "Read the Unfinished lines above: do they say plainly what happened and what to do?"

# ---------------------------------------------------------------------------
section "Nothing is left half-written"
[ "$(sum "$HOME/bunny.lock")" = "$before_lock" ] && pass "bunny.lock is exactly as before" ||
    fail "bunny.lock is exactly as before" "it changed"
[ "$(sum "$HOME/bunny.toml")" = "$before_toml" ] && pass "bunny.toml is exactly as you left it" ||
    fail "bunny.toml is exactly as you left it" "it changed"
half=$(half_written)
[ -z "$half" ] && pass "no half-written files in /etc/bunny, /etc/portage, /var/lib/bunny or home" ||
    fail "no half-written files in /etc/bunny, /etc/portage, /var/lib/bunny or home" "$half"
if doas grep -q 'stopped = "ctrl-c"' /var/lib/bunny/unfinished.toml 2>/dev/null; then
    pass "bunny's note says the apply was stopped with Ctrl+C"
else
    fail "bunny's note says the apply was stopped with Ctrl+C" \
        "$(doas cat /var/lib/bunny/unfinished.toml 2>&1)"
fi
latest=$(doas ls /.snapshots 2>/dev/null | grep '^bunny-[0-9-]*$' | sort | tail -n 1)
if [ -n "$latest" ] && ! doas test -e "/.snapshots/$latest/var/lib/bunny/unfinished.toml"; then
    pass "the snapshot from before has no note (rolling back to it takes the note away)"
else
    fail "the snapshot from before has no note (rolling back to it takes the note away)" \
        "snapshot: ${latest:-none}"
fi

# ---------------------------------------------------------------------------
section "The next bunny apply finishes cleanly"
ANSWERS=$(printf 'y\ny') b apply bunny.toml
status_is "bunny apply finishes" 0
expect "it says the system matches the config" "This system now matches"
refuse "the lock wasn't left held" "Another bunny command is changing this system"
command -v go >/dev/null 2>&1 && pass "Go is installed" || fail "Go is installed"
doas test -e /var/lib/bunny/unfinished.toml && fail "the note is gone" "it's still there" ||
    pass "the note is gone"
b status bunny.toml
refuse "status no longer says Unfinished" "Unfinished"
expect "the last change is now this apply" "Last change   a switch"
grep -q 'dev-lang/go' "$HOME/bunny.lock" 2>/dev/null && pass "bunny.lock now records Go" ||
    fail "bunny.lock now records Go" "$(ls -l "$HOME/bunny.lock" 2>&1)"
finish
