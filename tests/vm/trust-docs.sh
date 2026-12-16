#!/bin/sh
# shellcheck disable=SC2154
# Docs only (Tested on, ROOT-PATHS.md, GOVERNANCE.md): bunny itself is
# unchanged. This checks that the commands the new pages tell people to run
# exist and say what the pages say.
. "$HOME/lib.sh"

section "\"Tested on\" sends people to bunny report"
b report --help
status_is "bunny report --help works" 0
expect "it has --dry-run, as the page says" "--dry-run"
expect "it says what --dry-run does" "without sending it"
refuse "no panic" "panicked at"

section "bunny wifi, which the page says works on real hardware"
b wifi --help
status_is "bunny wifi --help works" 0

look "Read the new pages: docs/guide 'Tested on', docs/ROOT-PATHS.md, GOVERNANCE.md"

finish
