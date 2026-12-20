#!/bin/sh
# shellcheck disable=SC2154
# The real logo's files (branding/logo) and the Guide's Credits page: files
# and pages only, bunny itself is unchanged. This checks it still plans as
# before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "Open branding/logo/full/bunny-full.svg in a browser: is it the hopping bunny?"
look "Read the Guide's Credits page: does it name Nataliia Fedorova for the logo?"

finish
