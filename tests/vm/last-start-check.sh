#!/bin/sh
# bunny status says what went wrong at the last start: a service that
# failed to start (OpenRC's /run/openrc/failed), with what to do. OpenRC
# only marks failures while the computer starts (a runlevel change), not
# when `rc-service` is run by hand, so the test puts the mark there itself,
# as OpenRC does at boot. The VM has no microcode to load (the host's job).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "The VM's own start"
config
b status bunny.toml
refuse "no panic" "panicked at"
expect "the Last start line is there" "Last start    every system service started"
refuse "no microcode line in a VM" "Microcode"
if ls /run/openrc/failed/user.* >/dev/null 2>&1; then
    expect "a per-user service that failed is information, not a problem" "· Your services"
fi

section "A service that failed at start"
# failure case: a service that failed while starting must show, with what to do.
printf '#!/sbin/openrc-run\ndescription="bunny test"\nstart() {\n\treturn 0\n}\n' \
    | doas tee /etc/init.d/bunny-test-fails >/dev/null
doas chmod 755 /etc/init.d/bunny-test-fails
doas mkdir -p /run/openrc/failed
doas ln -sf /etc/init.d/bunny-test-fails /run/openrc/failed/bunny-test-fails
b status bunny.toml
expect "status names it" "bunny-test-fails didn't start, and is not running"
expect "and says how to see why" "doas rc-service bunny-test-fails start"
expect "it asks for a look" "need a look"

section "Started by hand since"
doas rc-service bunny-test-fails start >/dev/null 2>&1
if [ -e /run/openrc/started/bunny-test-fails ]; then
    pass "OpenRC says it's started"
else
    fail "OpenRC says it's started" "$(ls /run/openrc/started | tr '\n' ' ')"
fi
if [ -e /run/openrc/failed/bunny-test-fails ]; then
    look "OpenRC kept the failed mark after a start by hand; bunny ignores it because the service is started"
fi
b status bunny.toml
refuse "the line is gone once it runs" "bunny-test-fails"
doas rc-service bunny-test-fails zap >/dev/null 2>&1
doas rm -f /run/openrc/failed/bunny-test-fails /etc/init.d/bunny-test-fails
finish
