#!/bin/sh
# needs: spare-disk
# `bunny backup` on a full drive: it names what to delete, first what a backup
# that was cut short left behind, then the oldest whole backup. The rest of
# `bunny backup` is in backup-to-a-drive.sh.
# failure case: the drive is full, with only an unfinished backup on it, with a whole one next to it, and with only whole ones: it says "Not backed up", names the right folder, and deletes none of them
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
big=$HOME/backup-test-big
cleanup() {
    cd / || return
    doas umount -l "$drive" 2>/dev/null
    rm -f "$big"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
backup() {
    b backup "$drive"
    out=$(printf '%s' "$out" | tr -s '\n ' '  ')
}
still_there() {
    if doas test -d "$2"; then pass "$1"; else fail "$1" "$2 is gone"; fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive with one backup, then no room"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
printf 'label: gpt\n,8G,L\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
doas mkdir -p "$drive"
# -m 0: ext4 keeps no room aside for root, so full is really full.
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F -m 0 /dev/vdb1 && doas mount /dev/vdb1 "$drive"; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
ANSWERS='y' backup
status_is "the first backup works" 0
whole=$(doas find "$drive/Bunny backups" -mindepth 2 -maxdepth 2 -type d)
if [ -z "$whole" ]; then
    fail "the first backup is on the drive" "$(doas find "$drive" -maxdepth 3 2>&1)"
    finish
fi
folder=$(dirname "$whole")
unfinished=$folder/20260101-000000.unfinished
head -c 60M /dev/urandom >"$big"
free=$(df -Pk "$drive" | awk 'NR == 2 { print $4 }')
doas fallocate -l "$((free - 10240))K" "$drive/fill"

section "Only an unfinished backup on it"
doas mv "$whole" "$unfinished"
backup
failed_with_error "the backup fails"
expect "it says the drive is full" "Not backed up: the drive is full."
expect "it names what's left of the unfinished one" "a backup that was cut short before: $unfinished"
still_there "bunny didn't delete it" "$unfinished"
look "how it reads: $out"

section "A whole backup next to it"
doas mkdir -p "$whole/home"
backup
failed_with_error "the backup fails"
expect "it still names the unfinished one" "a backup that was cut short before: $unfinished"
refuse "and not the whole one" "The oldest:"
still_there "the whole one is still there" "$whole"

section "Only a whole one"
doas rm -r "$whole"
doas mv "$unfinished" "$whole"
backup
failed_with_error "the backup fails"
expect "now it names the oldest whole one" "The oldest: $whole"
left=$(doas find "$folder" -mindepth 1 -maxdepth 1 -type d)
if [ "$left" = "$whole" ]; then
    pass "it's still there, and what was copied each time was removed again"
else
    fail "it's still there, and what was copied each time was removed again" "on the drive: $left"
fi

section "With room again"
doas rm "$drive/fill"
backup
status_is "the same command works" 0
expect "it says so" "✓ Backed up your files to:"

finish
