#!/bin/sh
# shellcheck disable=SC2154
# Review gates (docs/ROOT-PATHS.md, CONTRIBUTING.md, the "Root paths" check):
# docs and a GitHub check only, bunny itself is unchanged. The gate's own
# tests run on GitHub (tools/root-path-check.sh --self-test); this checks
# that bunny still plans as before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "Read docs/ROOT-PATHS.md 'Review gates: the hotspots' and CONTRIBUTING.md 'Changing the risky parts'"
look "On a PR that touches a hotspot, the 'Root paths' check lists what's missing in plain words"

finish
