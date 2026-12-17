#!/bin/sh
# needs: spare-disk
# Ctrl+C in the middle of `bunny install` (the G16, December 15: the new
# system stayed mounted and the disk unlocked, so the next install said the
# disk was in use). A real, encrypted install onto the runner's spare disk
# (/dev/vdb) is stopped once it's working inside the new system; bunny must
# stop what runs there, unmount it and lock the disk, and then the same
# install must run again, to the end, without any help.
# failure case: Ctrl+C in the middle of the install: the new system is unmounted, the disk locked again, and the same install then finishes
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# Like b, as root: a real install needs it. Sets out and code.
broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

# What's mounted under /mnt/bunny, the unlocked disk, and what still runs
# inside the new system: all three must be empty afterwards.
mounted() { grep -c ' /mnt/bunny' /proc/mounts; }
inside() {
    doas sh -c 'for p in /proc/[0-9]*; do
        case "$(readlink "$p/root" 2>/dev/null)" in /mnt/bunny*) echo "${p#/proc/}" ;; esac
    done' | tr '\n' ' '
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi

# The G16's case was an encrypted disk, so the test wants cryptsetup, which
# the test VM (an installed system, not the live USB) doesn't have. It's a
# small ready-made package; without it the test still runs, unencrypted.
if ! doas sh -c 'command -v cryptsetup' >/dev/null 2>&1; then
    doas emerge --quiet --oneshot --getbinpkg sys-fs/cryptsetup >"$HOME/cryptsetup.out" 2>&1
fi
if doas sh -c 'command -v cryptsetup' >/dev/null 2>&1; then
    encrypted=1
    how=""
else
    encrypted=""
    how="--no-encrypt"
    look "cryptsetup couldn't be installed in the test VM ($(tail -n 2 "$HOME/cryptsetup.out" | tr '\n' ' ')), so this ran without encryption: locking the disk again wasn't tested"
fi

install_args="install --disk /dev/vdb --yes $how --user tester --hostname stopped --timezone UTC --keymap us --licenses free --ssh --password-stdin"

section "An install, stopped with Ctrl+C while it works inside the new system"
# As in a terminal, Ctrl+C goes to bunny's whole group (bunny, chroot,
# emerge): setsid gives the install a group of its own to send it to.
# shellcheck disable=SC2086 # the arguments are meant to split
printf 'bunny-test-pw-1\n' | doas setsid "$BUNNY" $install_args >"$HOME/ctrlc.out" 2>&1 &
started=""
i=0
while [ $i -lt 1500 ]; do
    if pgrep -f bunny-inside.sh >/dev/null 2>&1; then
        started=1
        break
    fi
    pgrep -f "install --disk /dev/vdb" >/dev/null 2>&1 || break
    sleep 2
    i=$((i + 2))
done
if [ -n "$started" ]; then
    pass "the install reached the work inside the new system"
else
    fail "the install reached the work inside the new system" "$(tail -n 15 "$HOME/ctrlc.out")"
    finish
fi
# Let it get properly busy (syncing the repository, installing the tools).
sleep 30
if [ "$(mounted)" -gt 0 ]; then
    pass "the new system is mounted while it works"
else
    fail "the new system is mounted while it works" "nothing under /mnt/bunny"
fi
if [ -n "$encrypted" ]; then
    if doas test -e /dev/mapper/bunny-root; then
        pass "the disk is unlocked while it works"
    else
        fail "the disk is unlocked while it works" "no /dev/mapper/bunny-root"
    fi
fi
# bunny itself, not the doas in front of it: the one that leads its own
# group (setsid), which is where a terminal would send Ctrl+C.
pgid=$(ps -eo pid=,pgid=,args= | awk '$1 == $2 && /install --disk \/dev\/vdb/ { print $1; exit }')
if [ -n "$pgid" ]; then
    doas kill -INT -- "-$pgid"
    pass "Ctrl+C was sent to the install's own group"
else
    fail "Ctrl+C was sent to the install's own group" "no group led by bunny install: $(ps -eo pid=,pgid=,args= | grep 'install --disk' | grep -v grep | tr '\n' ';')"
fi
i=0
while pgrep -f "install --disk /dev/vdb" >/dev/null 2>&1 && [ $i -lt 180 ]; do
    sleep 1
    i=$((i + 1))
done
if pgrep -f "install --disk /dev/vdb" >/dev/null 2>&1; then
    fail "bunny stops within three minutes of Ctrl+C" "it's still running"
else
    pass "bunny stops within three minutes of Ctrl+C (after ${i}s)"
fi
# shellcheck disable=SC2034 # read by expect and refuse
out=$(cat "$HOME/ctrlc.out")

section "What bunny said"
expect "it says it was stopped, and that the system isn't finished" "Stopped with Ctrl+C. The install isn't finished"
if [ -n "$encrypted" ]; then
    expect "it says the disk is put away" "locked the disk again"
else
    expect "it says the new system is put away" "bunny unmounted it, so nothing is left in use"
fi
expect "it says what to do next" "bunny install command again"
refuse "it doesn't claim it installed" "✓ Bunny Linux is installed"
refuse "it doesn't blame a tool for failing" "failed. What it said:"
refuse "no panic" "panicked at"

section "Nothing is left in use"
if [ "$(mounted)" = 0 ]; then
    pass "nothing is mounted under /mnt/bunny"
else
    fail "nothing is mounted under /mnt/bunny" "$(grep ' /mnt/bunny' /proc/mounts)"
fi
if doas test -e /dev/mapper/bunny-root; then
    fail "the disk is locked again" "/dev/mapper/bunny-root is still there"
else
    pass "the disk is locked again"
fi
left=$(inside)
if [ -z "$left" ]; then
    pass "nothing still runs inside the new system"
else
    fail "nothing still runs inside the new system" "processes: $left"
fi

section "The same install, again, without any help"
# shellcheck disable=SC2086
ANSWERS='bunny-test-pw-1' broot $install_args
refuse "it doesn't say the disk is in use" "can't be erased"
status_is "the second install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
if [ "$(mounted)" = 0 ] && ! doas test -e /dev/mapper/bunny-root; then
    pass "and it put everything away too"
else
    fail "and it put everything away too" "$(grep ' /mnt/bunny' /proc/mounts; doas ls /dev/mapper)"
fi
finish
