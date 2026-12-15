#!/bin/sh
# bunny suggests names for typos, and account/virtual packages don't make a
# name ambiguous.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

section "A swapped letter"
b add --config bunny.toml mvp
failed_with_error "nothing is added"
expect "it suggests mpv" "media-video/mpv"

section "A missing letter"
b add --config bunny.toml tmx
expect "it suggests tmux" "app-misc/tmux"

section "Account packages don't count"
b add --config bunny.toml git
refuse "acct-user/git isn't offered" "acct-user/git"
refuse "acct-group/git isn't offered" "acct-group/git"

section "A virtual doesn't count"
b add --config bunny.toml openssh
refuse "virtual/openssh isn't offered" "bunny add virtual/openssh"
grep -q 'virtual/openssh' bunny.toml && fail "bunny.toml has no virtual/openssh" "it does" || pass "bunny.toml has no virtual/openssh"

finish
