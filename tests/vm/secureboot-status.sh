#!/bin/sh
# bunny status shows the firmware's Secure Boot state, as information.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

section "bunny status"
b status bunny.toml
expect "there's a Secure Boot line" "Secure Boot"
refuse "it's never a problem mark" "✗ Secure Boot"
# The test VM starts with OVMF (UEFI, Secure Boot firmware). What it says
# depends on the VM's key state; show it.
look "$(printf '%s' "$out" | grep -A1 'Secure Boot' | tr -s ' ' | tr '\n' ' ')"
if [ -d /sys/firmware/efi ]; then
    refuse "UEFI isn't called legacy BIOS" "legacy BIOS"
fi
b status --check bunny.toml
sb=$(od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | tr -d ' ')
[ "${sb:-0}" = 1 ] && expect "on is shown as on" "✓ Secure Boot   on" || expect "off is shown as off" "Secure Boot   off"
finish
