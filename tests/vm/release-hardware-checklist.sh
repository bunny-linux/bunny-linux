#!/bin/sh
# Docs only (the real-hardware walk in RELEASING.md, the roadmap after the
# outside review): bunny is unchanged. The walk's collector is `doas bunny
# status`, so check that it runs as root and has its Last start line.
# shellcheck disable=SC2154 # $out comes from lib.sh
. "$HOME/lib.sh"

section "The collector the walk uses"
out=$(doas "$BUNNY" status 2>&1)
expect "doas bunny status has the Last start line" "Last start"
refuse "no panic" "panicked at"
finish
