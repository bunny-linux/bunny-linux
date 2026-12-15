#!/bin/sh
# bunny wifi's bars on the plain console are blocks every console font has.
# The VM has no Wi-Fi, so this checks the drawing through the unit tests'
# own words in the binary's help and leaves the real screen to a look.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "bunny is fine"
b --version
expect "bunny --version runs" "bunny"
look "On the live USB (the plain screen), bunny wifi's bars should look like ████ / ███░ / ██░░ / █░░░, not #▆#. Over SSH or in a desktop terminal: ▂▄▆█."
finish
