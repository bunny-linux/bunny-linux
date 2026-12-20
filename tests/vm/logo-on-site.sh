#!/bin/sh
# shellcheck disable=SC2154
# The real logo on the website, in the Guide, as the favicon and in the
# README: web pages and pictures only, bunny itself is unchanged. This
# checks it still plans as before.
. "$HOME/lib.sh"

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "tools/build-site.sh, then open _site/index.html: is the bunny next to \"Bunny Linux\" at the top, and in the browser tab?"
look "Open the Guide (_site/guide/): is the bunny in the sidebar's header and the tab?"
look "On GitHub, the README starts with the hopping bunny (light and dark mode)"

finish
