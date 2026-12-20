#!/bin/sh
# A Guide section only (installing over SSH): bunny is unchanged. The
# section's commands are checked against the live USB by hand (December 15,
# on the G16: passwd, PermitRootLogin, rc-service sshd start, ssh).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
look "Read the section's page: Install from another computer (SSH), under Install Bunny Linux"
finish
