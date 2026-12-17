#!/bin/sh
# bunny status mustn't warn about firmware when the driver loaded another
# version (the G16, December 17: Intel's Wi-Fi asked for "…-c99.ucode",
# didn't find it, then loaded "…-101.ucode"). The test writes the kernel's
# messages itself through /dev/kmsg, as last-start-crash.sh does, with the
# G16's own lines.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# bunny status as root, on one line (long lines wrap at word breaks).
root_status() {
    raw=$(doas "$HOME/bunny" status bunny.toml 2>&1)
    code=$?
    out=$(printf '%s\n' "$raw" | tr -s ' \n' '  ')
}
say_kernel() { echo "$1" | doas tee /dev/kmsg >/dev/null; }

config
section "A driver that asked for a newer file, then loaded the one it has"
say_kernel "bunnywifi 0000:00:14.3: Direct firmware load for bunnywifi-bz-b0-fm-c0-c99.ucode failed with error -2"
say_kernel "bunnywifi 0000:00:14.3: loaded firmware version 101.6ef20b19.0 bz-b0-fm-c0-101.ucode op_mode iwlmld"
root_status
refuse "no panic" "panicked at"
refuse "the file that 'failed' isn't shown" "bunnywifi-bz-b0-fm-c0-c99.ucode"

section "A driver that really got nothing still shows"
# failure case: without a later "loaded firmware" from the same device, the missing file is still a problem.
say_kernel "bunnysound 0000:00:1f.3: Direct firmware load for bunny-test/sound-7.bin failed with error -2"
say_kernel "bunnywifi 0000:00:14.3: loaded firmware version 101.6ef20b19.0 bz-b0-fm-c0-101.ucode op_mode iwlmld"
root_status
expect "it names the file that's really missing" "bunny-test/sound-7.bin (for bunnysound)"
refuse "and still not the Wi-Fi one" "bunnywifi-bz-b0-fm-c0-c99.ucode"
expect "it asks for a look" "need a look"

section "The Secure Boot note fits the window"
# Only that note: other lines of the status can still be wider than 80
# columns when they end in a command to copy (the roadmap has the rest).
wide=$(printf '%s\n' "$raw" | grep -A3 'Secure Boot' | awk 'length($0) > 80 { print; exit }')
if [ -z "$wide" ]; then
    pass "the Secure Boot lines are 80 columns or less"
else
    fail "the Secure Boot lines are 80 columns or less" "$wide"
fi
finish
