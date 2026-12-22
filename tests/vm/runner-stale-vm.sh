#!/bin/sh
# The runner: every test runs in a fresh VM. A VM that didn't power off
# after its test is ended (its QEMU), so the next one can start on the lane's
# port; one an earlier test left running is never used for the next test;
# and "VM didn't start" counts as a failure, with why. The runner's part
# runs on the test machine (tools/test-prs.sh), so this checks, from inside,
# that the VM it was given is a fresh one.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "This VM is fresh"
# Every test copies its script into the home folder; a VM that ran an
# earlier test still has that test's script. (bunny-test-setup.sh is from
# making the snapshot, tools/test-prs.sh --setup.)
others=""
for f in "$HOME"/*.sh; do
    [ -e "$f" ] || continue
    case "${f##*/}" in
        lib.sh|smoke.sh|runner-stale-vm.sh|bunny-test-setup.sh) ;;
        *) others="$others${f##*/} " ;;
    esac
done
if [ -z "$others" ]; then
    pass "no other test's script in the home folder"
else
    fail "no other test's script in the home folder" "found: $others(SSH reached a VM an earlier test used)"
fi
if [ -e "$HOME/boot-check.sh" ]; then
    fail "no boot-check.sh from an earlier install test" "$HOME/boot-check.sh is there"
else
    pass "no boot-check.sh from an earlier install test"
fi
up=$(cut -d. -f1 /proc/uptime)
if [ "$up" -lt 1800 ]; then
    pass "it started less than 30 minutes ago ($((up / 60)) minutes)"
else
    fail "it started less than 30 minutes ago" "up for $((up / 60)) minutes: an older VM"
fi

section "The runner's mark"
# Made by tools/test-prs.sh when a fresh VM first answers; the runner uses
# main's copy, so until this PR is merged it isn't made.
if [ -e "$HOME/.bunny-runner-started" ]; then
    pass "the runner marked this VM when it first answered"
else
    look "No ~/.bunny-runner-started: expected until this PR is merged (the runner uses main's tools/test-prs.sh)"
fi

look "After the merge, the next nightly run: no PR says \"VM didn't start\" without a reason, and the run's log ends with no orphan qemu-system-x86_64 (\"Terminate orphan process\")"
finish
