#!/bin/sh
# Signed releases change only GitHub's workflows and the Guide: nothing runs
# differently inside the VM. The signature itself is checked against a real
# signed build in the PR (see "How to test"), not here, because the VM has no
# GitHub sign-in for `gh attestation verify`.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"

look "The signature check is done on the PR's test build: see the PR's \"How to test\""
finish
