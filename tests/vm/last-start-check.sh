#!/bin/sh
# bunny status says what went wrong at the last start: a service that
# failed to start (OpenRC's /run/openrc/failed), with what to do. The VM has
# no Intel microcode to load (it's the host's job), so no Microcode line.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "A clean start"
config
b status bunny.toml
refuse "no panic" "panicked at"
expect "it says every service started" "Last start    every service started"
refuse "no microcode line in a VM" "Microcode"

section "A service that fails"
# failure case: a service that can't start must show, with what to do.
printf '#!/sbin/openrc-run\ndescription="bunny test: always fails"\nstart() {\n\teerror "failing on purpose"\n\treturn 1\n}\n' \
    | doas tee /etc/init.d/bunny-test-fails >/dev/null
doas chmod 755 /etc/init.d/bunny-test-fails
doas rc-service bunny-test-fails start >/dev/null 2>&1
if [ -e /run/openrc/failed/bunny-test-fails ]; then
    pass "OpenRC marks it failed"
else
    fail "OpenRC marks it failed" "$(ls -la /run/openrc/ 2>&1 | head -n 20)"
fi
b status bunny.toml
expect "status names it" "bunny-test-fails didn't start, and is not running"
expect "and says how to see why" "doas rc-service bunny-test-fails start"
expect "it asks for a look" "need a look"
b status bunny.toml --check
failed_with_error "status --check counts it as a problem"

section "Started again (here: taken away)"
doas rc-service bunny-test-fails zap >/dev/null 2>&1
doas rm -f /etc/init.d/bunny-test-fails
b status bunny.toml
refuse "the line is gone" "bunny-test-fails"
expect "back to every service started" "Last start    every service started"
finish
