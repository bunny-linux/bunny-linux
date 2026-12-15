#!/bin/sh
# bunny install asks which licences and ready-made or compiled (dry runs only).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
disk=$(lsblk -dno NAME,TYPE | awk '$2 == "disk" {print $1; exit}')

section "Given as options"
b install --dry-run --disk "$disk" --yes --user you --hostname vm --licenses all --compile-all
expect "both answers are shown" "Software: every licence; everything compiled on this computer."
refuse "no panic" "panicked at"

section "--yes takes the recommended answers"
b install --dry-run --disk "$disk" --yes --user you --hostname vm
expect "free software and firmware, ready-made" "Software: free software and firmware; ready-made programs."

section "Asked when not given"
ANSWERS=$(printf '1\n2') b install --dry-run --disk "$disk" --recommended --user you --hostname vm --timezone UTC --keymap us
expect "the licence question is asked" "Which software may be installed?"
expect "the programs question is asked" "How should programs be installed?"
expect "the answers are used" "Software: free software only; everything compiled on this computer."

section "A wrong value"
b install --dry-run --disk "$disk" --yes --user you --hostname vm --licenses nonsense
expect "it lists the choices" "possible values: free, firmware, all"

look "A real install with each answer is the PR's manual step (it erases the VM's disk)"
finish
