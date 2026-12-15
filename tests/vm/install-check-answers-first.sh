#!/bin/sh
# bunny install checks the answers it was given before showing any disk (PR #336).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "A user name like sudo is refused first"
b install --dry-run --user sudo
expect "it explains the name" "is the name of a command"
refuse "no disk list before that" "Which disk"
refuse "no questions either" "[y/N]"
failed_with_error "it exits with an error"

section "--yes without --hostname is refused first"
b install --dry-run --yes --disk vda --user you
expect "it says what's missing" "--yes needs --hostname too."
refuse "no disk list" "Which disk"

look "The interactive part (pick a disk, answer, Ctrl+C at the time zone) isn't scripted; it's the PR's third manual step"
finish
