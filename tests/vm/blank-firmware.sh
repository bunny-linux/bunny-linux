#!/bin/sh
# failure case: a VM that brought its own firmware, and no firmware set on this computer matches it: blank-settings stops with a plain message, names no file, and never hands back the VM's own used OVMF_VARS.fd; reset-keys then leaves the used settings alone
# needs: file tools/bunny-vm.sh
#
# tools/bunny-vm.sh blank-settings names the firmware's blank settings: what
# a new VM starts with, what reset-keys puts back, and what test-prs.sh gives
# each snapshot's tests. Until December 24, a VM with its own OVMF_CODE.fd
# (the test machine's, sent by send-vm.sh) got its own used OVMF_VARS.fd
# instead, so every test there started with an old install's Boot0007 and
# 9 KB free, and the Secure Boot tests failed at enroll.
#
# This runs the PR's bunny-vm.sh inside the VM against made-up firmware
# files under FIRMWARE_ROOT (nothing on the VM's own /usr is touched).
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

vm_sh="$HOME/bunny-vm.sh"
t=$(mktemp -d)
fw="$t/root/usr/share/edk2/OvmfX64"
mkdir -p "$fw"
# A firmware set as Gentoo's edk2-ovmf package puts it: code and blank
# settings. Random bytes, so no two files are alike by chance.
head -c 4096 /dev/urandom >"$fw/OVMF_CODE.secboot.4m.fd"
head -c 1024 /dev/zero >"$fw/OVMF_VARS.4m.fd"

# A VM's folder: its own firmware (or none) and used settings.
new_vm() {
    mkdir -p "$t/$1"
    head -c 1024 /dev/urandom >"$t/$1/OVMF_VARS.fd"
}
# Runs bunny-vm.sh for the VM in $t/$1, keeping what it printed (both
# streams) in $out, and only what it printed on stdout in $named.
vm() {
    dir="$1"; shift
    named=$(VM_DIR="$t/$dir" FIRMWARE_ROOT="$t/root" sh "$vm_sh" "$@" 2>"$t/stderr")
    code=$?
    out="$named
$(cat "$t/stderr")"
}

section "A VM that uses this computer's firmware"
new_vm plain
vm plain blank-settings
status_is "blank-settings works" 0
if [ "$named" = "$fw/OVMF_VARS.4m.fd" ]; then
    pass "it names the firmware package's blank settings"
else
    fail "it names the firmware package's blank settings" "it named: $named"
fi

section "A VM that brought the same firmware this computer has"
new_vm same
cp "$fw/OVMF_CODE.secboot.4m.fd" "$t/same/OVMF_CODE.fd"
vm same blank-settings
status_is "blank-settings works" 0
if [ "$named" = "$fw/OVMF_VARS.4m.fd" ]; then
    pass "it names the blank settings of the same firmware set"
else
    fail "it names the blank settings of the same firmware set" "it named: $named"
fi
if [ "$named" != "$t/same/OVMF_VARS.fd" ]; then
    pass "not the VM's own used settings"
else
    fail "not the VM's own used settings" "it named the VM's OVMF_VARS.fd"
fi

section "A VM that brought another version of the firmware, the same size"
new_vm other
head -c 4096 /dev/urandom >"$t/other/OVMF_CODE.fd"
vm other blank-settings
status_is "blank-settings works" 0
if [ "$named" = "$fw/OVMF_VARS.4m.fd" ]; then
    pass "it names the blank settings of the set with the same layout"
else
    fail "it names the blank settings of the set with the same layout" "it named: $named"
fi

section "A VM sent with its blank settings (send-vm.sh does that now)"
new_vm sent
head -c 2048 /dev/urandom >"$t/sent/OVMF_CODE.fd"
head -c 1024 /dev/zero >"$t/sent/OVMF_VARS.blank.fd"
vm sent blank-settings
status_is "blank-settings works" 0
if [ "$named" = "$t/sent/OVMF_VARS.blank.fd" ]; then
    pass "it names the blank settings sent with the VM"
else
    fail "it names the blank settings sent with the VM" "it named: $named"
fi

section "Failure case: nothing here matches the VM's own firmware"
new_vm odd
head -c 2048 /dev/urandom >"$t/odd/OVMF_CODE.fd"
cp "$t/odd/OVMF_VARS.fd" "$t/odd-before"
vm odd blank-settings
status_is "blank-settings stops" 1
if [ -z "$named" ]; then
    pass "it names no file (so test-prs.sh can't copy a wrong one)"
else
    fail "it names no file (so test-prs.sh can't copy a wrong one)" "it named: $named"
fi
expect "it says what's wrong, in plain words" "Couldn't find the blank firmware settings"
expect "it says the VM's own settings can't stand in" "is the used copy"
expect "it says how to fix it" "OVMF_VARS.blank.fd"
vm odd reset-keys
status_is "reset-keys stops too" 1
refuse "reset-keys doesn't claim it wiped the keys" "keys wiped"
if cmp -s "$t/odd/OVMF_VARS.fd" "$t/odd-before"; then
    pass "the VM's settings are as they were"
else
    fail "the VM's settings are as they were" "reset-keys changed OVMF_VARS.fd"
fi

section "reset-keys, when the blank settings are found"
vm same reset-keys
status_is "reset-keys works" 0
if cmp -s "$t/same/OVMF_VARS.fd" "$fw/OVMF_VARS.4m.fd"; then
    pass "the VM's settings are the blank ones now"
else
    fail "the VM's settings are the blank ones now" "OVMF_VARS.fd isn't the blank file"
fi

section "This VM's own firmware settings"
# The runner's tests use main's tools, so this VM's settings only come from
# the fixed blank-settings once this PR is merged. Until then this is a
# LOOK, not a check; fix-secure-boot-tests checks it on main.
left=""
for f in /sys/firmware/efi/efivars/Boot[0-9A-F][0-9A-F][0-9A-F][0-9A-F]-*; do
    [ -e "$f" ] || continue
    if doas cat "$f" | tr -d '\000' | grep -q 'Bunny Linux'; then
        left="$left $(basename "$f" | cut -c1-8)"
    fi
done
free_kb=$(df -Pk /sys/firmware/efi/efivars 2>/dev/null | awk 'NR == 2 && $2 > 0 { print $4 }')
look "fresh VM: Bunny Linux boot entries:${left:- none}; ${free_kb:-?} KB free in the firmware's store (after the merge: none, and well over 16)"

rm -rf "$t"
finish
