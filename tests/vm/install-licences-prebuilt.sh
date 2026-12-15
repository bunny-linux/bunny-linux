#!/bin/sh
# bunny install asks which licences and ready-made or compiled (dry runs only).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The VM's only disk holds the running system, so bunny rightly refuses it
# ("it's in use"). The dry runs below use a made-up spare disk instead,
# through bunny install's hidden --lsblk option (lsblk --json output read
# from a file). It's a dry run: nothing touches a disk.
disks="$HOME/spare-disk.json"
cat > "$disks" <<'JSON'
{"blockdevices":[{"name":"vdz","path":"/dev/vdz","size":64424509440,"type":"disk","model":"Spare test disk","tran":"virtio","rm":false,"ro":false,"mountpoints":[null],"fstype":null,"label":null}]}
JSON
spare="--lsblk $disks --disk vdz"

section "The running system's disk is refused"
real=$(lsblk -dno NAME,TYPE | awk '$2 == "disk" && $1 !~ /^zram/ {print $1; exit}')
b install --dry-run --disk "$real" --yes --user you --hostname vm
expect "it says why" "can't be used: it's in use"

section "Given as options"
# shellcheck disable=SC2086 # $spare is several words on purpose
b install --dry-run $spare --yes --user you --hostname vm --licenses all --compile-all
expect "both answers are shown" "Software: every licence; everything compiled on this computer."
refuse "no panic" "panicked at"

section "--yes takes the recommended answers"
# shellcheck disable=SC2086
b install --dry-run $spare --yes --user you --hostname vm
expect "free software and firmware, ready-made" "Software: free software and firmware; ready-made programs."
expect "the dry run finishes" "Dry run finished. Nothing was changed."

section "Asked when not given"
# shellcheck disable=SC2086
ANSWERS=$(printf '1\n2') b install --dry-run $spare --recommended --user you --hostname vm --timezone UTC --keymap us
expect "the licence question is asked" "Which software may be installed?"
expect "the programs question is asked" "How should programs be installed?"
expect "the answers are used" "Software: free software only; everything compiled on this computer."

section "A wrong value"
# shellcheck disable=SC2086
b install --dry-run $spare --yes --user you --hostname vm --licenses nonsense
expect "it lists the choices" "possible values: free, firmware, all"

look "A real install with each answer is the PR's manual step (it erases the VM's disk)"
finish
