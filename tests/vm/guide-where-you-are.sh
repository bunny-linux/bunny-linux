#!/bin/sh
# Guide only (a "where you are" line on every page in Start here, Desktops and
# Everyday tasks) and a check on GitHub's machines (tools/guide-where-you-are.sh
# in the Guide's workflow): bunny is unchanged.
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
look "On this PR, the 'Build the guide' check is green, with the step 'Every page says where you are'"
finish
