#!/bin/sh
# shellcheck disable=SC2154
# The runner can test main (tools/test-prs.sh --main, the "VM tests of main"
# workflow): test tools only, bunny itself is unchanged. The new mode runs
# on the test machine, not in this VM; this checks bunny still plans as
# before and lists what to look at after the first run of the workflow.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"
b status bunny.toml
refuse "bunny status doesn't panic" "panicked at"

look "On the desktop: tools/test-prs.sh --main --list names every test in tests/vm but lib and smoke, real installs first"
look "On the desktop: tools/test-prs.sh --main trust-docs review-gates runs both against main, each after the smoke test, report headings '## main: trust-docs'"
look "Actions → 'VM tests of main' → Run workflow with 'trust-docs review-gates': the issue 'Automated VM tests of main' gets a comment with both results"

finish
