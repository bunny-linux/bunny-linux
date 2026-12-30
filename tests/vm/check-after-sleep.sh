#!/bin/sh
# The start check after waking from sleep: where elogind is set up, a switch
# adds a script elogind runs after waking, which checks again; `bunny status`
# tells "checked, fine" from "not checked". The test can't put the VM to
# sleep safely (a VM that doesn't wake would hang the run), so it runs the
# script the way elogind does, and fakes a start the check didn't see.
# failure case: notes from another start (the service didn't run) make status say "not checked", never "fine"
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

HOOK=/etc/elogind/system-sleep/bunny-boot-check
LOG=/var/log/bunny/boot-check.log
STATE=/var/lib/bunny/boot-check.toml

section "A switch adds the sleep script where elogind is set up"
if [ -d /etc/elogind ]; then
    pass "elogind is set up in this VM"
else
    look "no /etc/elogind in this VM: made it, so the switch adds the script"
    doas mkdir -p /etc/elogind
fi
config
b plan bunny.toml
refuse "no panic" "panicked at"
expect "the plan says it checks after waking" "With elogind, it checks again after waking from"
ANSWERS='y' b switch bunny.toml
refuse "no panic" "panicked at"
expect "the switch says so" "And again after waking from sleep"
if doas test -x "$HOOK"; then pass "the script is there and can run"; else fail "the script is there and can run" "$(doas ls -l "$HOOK" 2>&1)"; fi
b plan bunny.toml
refuse "the next plan has nothing more to do for it" "Checking each start"

section "Before the first check"
doas rm -f "$STATE"
b status bunny.toml
refuse "no panic" "panicked at"
expect "status says it hasn't run yet" "Start check   not run yet"
expect "and how to check now, on its own line" "                  doas bunny boot-check"

section "Checked at this start"
# The service and the script run /usr/bin/bunny or /usr/local/bin/bunny.
if [ -x /usr/bin/bunny ]; then
    look "/usr/bin/bunny exists, so the service runs that one, not this build"
fi
doas install -m 755 "$HOME/bunny" /usr/local/bin/bunny
doas rc-service bunny-boot-check restart >/dev/null 2>&1
b status bunny.toml
expect "status says it was checked just now" "Start check   checked just now"
refuse "and not that it wasn't" "not checked"
if doas grep -q '^boot_id = ' "$STATE"; then pass "the notes say which start it saw"; else fail "the notes say which start it saw" "$(doas cat "$STATE" 2>&1)"; fi

section "A start the check didn't see"
# failure case: the notes are from another start: never "fine".
doas sed -i 's/^boot_id = .*/boot_id = "another-start"/' "$STATE"
b status bunny.toml
expect "status says this start wasn't checked" "this start wasn't checked"
refuse "and doesn't say it's fine" "Start check   checked"
expect "with how to check now" "doas bunny boot-check"
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
status_is "checking by hand works" 0
refuse "a new start isn't 'after waking'" "after waking from sleep"
b status bunny.toml
expect "then status says checked" "Start check   checked just now"

section "elogind's script, before and after sleep"
blocks() { doas grep -c '^== ' "$LOG"; }
before=$(blocks)
doas "$HOOK" pre suspend
code=$?
status_is "before sleep it does nothing, and succeeds" 0
sleep 20
if [ "$(blocks)" = "$before" ]; then pass "nothing checked before sleep"; else fail "nothing checked before sleep" "$(doas tail -n 3 "$LOG")"; fi
start=$(date +%s)
doas "$HOOK" post suspend
code=$?
status_is "after waking it succeeds" 0
if [ $(($(date +%s) - start)) -lt 5 ]; then pass "waking doesn't wait for the check"; else fail "waking doesn't wait for the check" "it took $(($(date +%s) - start)) seconds"; fi
sleep 25
if [ "$(blocks)" -gt "$before" ]; then pass "it checked again about 15 seconds later"; else fail "it checked again about 15 seconds later" "no new block in $LOG"; fi
last=$(doas grep '^== ' "$LOG" | tail -n 1)
case "$last" in
    *"· after waking from sleep") pass "the block says it was after waking" ;;
    *) fail "the block says it was after waking" "$last" ;;
esac
# bunny writes the log first and then its notes, which status reads. Each is
# flushed to the disk, so on a busy disk seconds can pass in between. Notes
# that never come still fail the check below.
waited=0
until doas grep -q '^after_sleep = true' "$STATE" || [ "$waited" -ge 30 ]; do
    sleep 1
    waited=$((waited + 1))
done
[ "$waited" = 0 ] || look "bunny's notes weren't there yet when its log was: waited $waited seconds"
b status bunny.toml
expect "status says it was checked after waking" "after waking from sleep:"

section "Turning it off takes the script away"
config_add boot 'check = false'
ANSWERS='y' b switch bunny.toml
expect "the switch says so" "Starts aren't checked any more"
if doas test -e "$HOOK"; then fail "the script is gone" "$(doas ls -l "$HOOK")"; else pass "the script is gone"; fi
b status bunny.toml
refuse "status has no start check line" "Start check"
finish
