#!/bin/sh
# A Guide section only (installing over SSH): bunny is unchanged. The
# section's commands are checked against the live USB by hand (December 15,
# on the G16: passwd, PermitRootLogin, rc-service sshd start, ssh).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
look "Read the new section: Install Bunny Linux, step 4, \"Optional: carry on from another computer (SSH)\""
finish
