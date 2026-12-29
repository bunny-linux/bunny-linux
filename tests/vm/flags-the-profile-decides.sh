#!/bin/sh
# A USE flag Gentoo's profile keeps on or off is ignored by emerge without a
# word; bunny check, bunny plan and a switch say so (fixes list, 17).
# failure case: a flag the profile masks gets a warning with its file and line, and the config still counts as good; without Portage's answer bunny claims nothing
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

package=sys-apps/lm-sensors
title="USE flags Gentoo doesn't let you change here:"
cfg="$HOME/profile-flags/bunny.toml"
rm -rf "$HOME/profile-flags"
mkdir -p "$HOME/profile-flags"

# Writes the config again with these flags (one string, as in TOML).
write_config() {
    cat >"$cfg" <<TOML
packages = ["$package"]

[pkg."$package"]
use = [$1]
TOML
}

# abi_s390_64 is for IBM mainframes; abi_x86_64 is how every PC program is built.
section "Two flags the profile decides, and one it doesn't"
write_config '"abi_s390_64", "-abi_x86_64", "static-libs"'
b check "$cfg"
status_is "the config still counts as good" 0
expect "it warns" "$title"
expect "the masked flag stays off" "⚠ $package: abi_s390_64 stays off"
expect "the forced flag stays on" "⚠ $package: abi_x86_64 stays on"
expect "with the file and line" "Where: $cfg, line 4"
refuse "a flag you can change isn't listed" "static-libs stays"
refuse "the package does have these flags" "USE flags that do nothing"

section "The command it suggests finds Gentoo's line"
suggested=$(printf '%s\n' "$out" | sed -n 's/^ *\(grep .*\)/\1/p')
if [ -n "$suggested" ] && sh -c "$suggested" | grep -q abi_s390_64; then
    pass "the grep command finds the flag"
else
    fail "the grep command finds the flag" "it was: ${suggested:-not shown}"
fi

section "bunny plan and a switch say the same"
b plan "$cfg"
expect "the plan warns" "⚠ $package: abi_s390_64 stays off"
ANSWERS='n' b switch "$cfg"
expect "the switch warns before asking" "⚠ $package: abi_s390_64 stays off"
expect "answering n changes nothing" "Nothing was changed."

section "Written the way the profile has it: nothing to say"
write_config '"-abi_s390_64", "abi_x86_64"'
b check "$cfg"
status_is "the config is good" 0
refuse "no warning" "$title"

section "Unmasked by hand in /etc/portage/profile: nothing to say"
write_config '"abi_s390_64"'
if [ -e /etc/portage/profile/use.mask ]; then
    look "/etc/portage/profile/use.mask is there already: not tried"
else
    doas mkdir -p /etc/portage/profile
    echo "-abi_s390_64" | doas tee /etc/portage/profile/use.mask >/dev/null
    b check "$cfg"
    refuse "your own unmask counts" "$title"
    doas rm /etc/portage/profile/use.mask
    b check "$cfg"
    expect "and without it, the warning is back" "$title"
fi

section "Portage can't answer (a python3 that fails)"
mkdir -p "$HOME/profile-flags/bin"
printf '#!/bin/sh\nexit 1\n' >"$HOME/profile-flags/bin/python3"
chmod +x "$HOME/profile-flags/bin/python3"
old_path=$PATH
PATH="$HOME/profile-flags/bin:$PATH"
b check "$cfg"
PATH=$old_path
status_is "bunny check still works" 0
refuse "it claims nothing it can't know" "$title"
refuse "no panic" "panicked at"

finish
