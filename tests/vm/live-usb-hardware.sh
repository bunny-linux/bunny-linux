#!/bin/sh
# bunny hardware on the live USB points at the config you install from and
# ends with the install's dry run; on an installed system it still points
# at the host file. (The live USB is faked with a root whose kernel line has
# rd.live.image; the USB's new packages are checked by the ISO workflow.)
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "On the live USB"
rm -rf "$HOME/live-root"
mkdir -p "$HOME/live-root/proc"
echo "BOOT_IMAGE=/boot/vmlinuz root=live:CDLABEL=BUNNY rd.live.image rd.overlay quiet" > "$HOME/live-root/proc/cmdline"
b hardware --root "$HOME/live-root"
status_is "it works" 0
expect "it says to paste into the install's config" "the config you'll install from"
refuse "not the USB's host file" "host file"
refuse "no bunny plan" "bunny plan"
expect "it ends with the install's dry run" "bunny install --dry-run --config"

section "On an installed system (this VM)"
b hardware
status_is "it works" 0
expect "it says to paste into the host file" "host file"
expect "it ends with bunny plan" "bunny plan"
expect "[build] says where to put makeopts" "if the file has a [build] already"
finish
