#!/bin/sh
# The start check: a switch adds the bunny-boot-check service, which writes
# what went wrong at each start to /var/log/bunny/boot-check.log; developer
# mode keeps what's new for `bunny report`; `check = false` takes it away.
# The test can't restart the VM, so it runs the service by hand (what OpenRC
# does at the end of each start) and fakes a failed service the way OpenRC
# marks one at start-up (/run/openrc/failed).
# failure case: a service that failed at start is logged as new, then as old; the service still starts with bunny missing
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

LOG=/var/log/bunny/boot-check.log

section "The plan adds it"
config
b plan bunny.toml
refuse "no panic" "panicked at"
expect "the plan says so" "Checking each start ([boot] check):"
expect "with the service's name" "+ the bunny-boot-check service"
expect "and how to leave it out" "check = false under [boot]"

section "A switch puts it in place"
ANSWERS='y' b switch bunny.toml
refuse "no panic" "panicked at"
expect "the switch says so" "Each start is checked from the next one on"
if [ -x /etc/init.d/bunny-boot-check ]; then pass "the service file is there"; else fail "the service file is there" "no /etc/init.d/bunny-boot-check"; fi
if [ -L /etc/runlevels/default/bunny-boot-check ]; then
    pass "it runs at each start (default runlevel)"
else
    fail "it runs at each start (default runlevel)" "$(ls /etc/runlevels/default | tr '\n' ' ')"
fi
b plan bunny.toml
refuse "the next plan has nothing more to do for it" "Checking each start"
b import -o "$HOME/imported.toml"
if grep -q "bunny-boot-check" "$HOME/imported.toml"; then
    fail "bunny's own service isn't one of yours" "bunny import put it in services"
else
    pass "bunny's own service isn't one of yours"
fi
b status bunny.toml
refuse "status doesn't call it a service started outside bunny" "bunny-boot-check"

section "The service at start-up"
# The service runs /usr/bin/bunny or /usr/local/bin/bunny: put this build there.
if [ -x /usr/bin/bunny ]; then
    look "/usr/bin/bunny exists, so the service runs that one, not this build"
fi
doas install -m 755 "$HOME/bunny" /usr/local/bin/bunny
doas rm -f "$LOG" /var/lib/bunny/boot-check.toml
if doas rc-service bunny-boot-check restart >/dev/null 2>&1; then pass "the service starts"; else fail "the service starts" "rc-service failed"; fi
if doas grep -q "^== .* · kernel " "$LOG"; then
    pass "it wrote a block to $LOG"
else
    fail "it wrote a block to $LOG" "$(doas cat "$LOG" 2>&1 | tail -n 5)"
fi
if doas grep -q "Nothing went wrong" "$LOG"; then
    pass "nothing went wrong at this start"
else
    look "this VM's start had a problem: $(doas grep '^⚠' "$LOG" | head -n 3)"
fi

section "A service that failed at start"
# failure case: a failed service is new at the first check, old at the next.
printf '#!/sbin/openrc-run\ndescription="bunny test"\nstart() {\n\treturn 0\n}\n' \
    | doas tee /etc/init.d/test-start-fails >/dev/null
doas chmod 755 /etc/init.d/test-start-fails
doas mkdir -p /run/openrc/failed
doas ln -sf /etc/init.d/test-start-fails /run/openrc/failed/test-start-fails
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
status_is "boot-check works" 0
expect "it names the service, as new" "⚠ test-start-fails didn't start, and is not running. (new)"
expect "with what to do on a line of its own" "      doas rc-service test-start-fails start"
expect "and where it's written" "Written to $LOG."
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
expect "at the next check it's not new" "(also at the start before)"
out=$(doas cat "$LOG")
expect "the log has it" "test-start-fails didn't start"

section "Developer mode keeps what's new"
config_add dev 'report = true'
doas ln -sf /etc/init.d/test-start-fails /run/openrc/failed/test-start-fails-too
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
expect "the new one is kept for a report" "Developer mode: kept for a report"
kept=$(ls "$HOME"/.local/state/bunny/sessions/*-boot-check.log 2>/dev/null | tail -n 1)
if [ -n "$kept" ]; then pass "a recording in your sessions folder"; else fail "a recording in your sessions folder" "none"; fi
if [ -n "$kept" ] && [ "$(stat -c %U "$kept")" = "$(id -un)" ]; then
    pass "the recording is yours, not root's"
else
    fail "the recording is yours, not root's" "$(ls -l "$kept" 2>&1)"
fi
b report --dry-run bunny.toml
expect "bunny report would send it" "bunny boot-check"
expect "with what went wrong" "test-start-fails-too didn't start"
out=$(doas "$HOME/bunny" boot-check --config "$HOME/bunny.toml" 2>&1); code=$?
expect "the same problems again: not kept twice" "nothing new since the start before"
doas rm -f /run/openrc/failed/test-start-fails /run/openrc/failed/test-start-fails-too \
    /etc/init.d/test-start-fails

section "Without bunny, the start goes on"
# failure case: bunny missing; the service warns and still counts as started.
doas mv /usr/local/bin/bunny /usr/local/bin/bunny.away
doas rc-service bunny-boot-check restart >/dev/null 2>&1
code=$?
status_is "the service still starts" 0
if doas rc-service bunny-boot-check status >/dev/null 2>&1; then pass "OpenRC says it's started"; else fail "OpenRC says it's started" "$(doas rc-service bunny-boot-check status 2>&1)"; fi
doas mv /usr/local/bin/bunny.away /usr/local/bin/bunny

section "Turning it off"
config_add boot 'check = false'
b plan bunny.toml
expect "the plan says it's turned off" "Checking each start: turned off"
ANSWERS='y' b switch bunny.toml
expect "the switch says so" "Starts aren't checked any more"
if [ -e /etc/init.d/bunny-boot-check ] || [ -L /etc/runlevels/default/bunny-boot-check ]; then
    fail "the service is gone" "$(ls -l /etc/init.d/bunny-boot-check /etc/runlevels/default/bunny-boot-check 2>&1)"
else
    pass "the service is gone"
fi
if doas test -s "$LOG"; then pass "the log stays"; else fail "the log stays" "no $LOG"; fi
b plan bunny.toml
refuse "and the next plan leaves it alone" "Checking each start"
finish
