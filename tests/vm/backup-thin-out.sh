#!/bin/sh
# needs: spare-disk
# `bunny backup` removes old backups: after a day it keeps one a day, after a
# month one a week (roadmap 19). The rest of `bunny backup` is in
# backup-to-a-drive.sh.
# failure case: an old backup can't be removed completely: the new one still counts, what's left never looks like a whole backup, and the next time it goes; and when a backup fails (a full drive), no old one is removed
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
mine=$HOME/backup-test
stuck=
cleanup() {
    cd / || return
    [ -z "$stuck" ] || doas chattr -i "$stuck" 2>/dev/null
    doas umount -l "$drive" 2>/dev/null
    rm -rf "$mine"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
# A backup's name is its time, to the second.
backup() { sleep 1; b backup "$drive"; one_line; }
# An old backup, made like bunny's: the files that are the same are hard links.
# $1: its name, $2: the folder (this computer's when left out).
old_backup() {
    doas cp -al "$whole" "${2:-$folder}/$1"
    echo "$1" | doas tee "${2:-$folder}/$1/home/made-at" >/dev/null
}
stamp() { date -u -d "$1" +%Y%m%d-%H%M%S; }
there() {
    if doas test -d "$folder/$2"; then pass "$1"; else fail "$1" "$2 is gone"; show; fi
}
gone() {
    if doas test -e "$folder/$2"; then fail "$1" "$2 is still there"; show; else pass "$1"; fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive with one backup"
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
mkdir -p "$mine"
echo "the same in every backup" >"$mine/note.txt"
ANSWERS='y' backup
status_is "the first backup works" 0
expect "the question says that old ones go" "Old backups are removed: bunny keeps one a day for a month, then one a week."
refuse "none went" "Removed"
whole=$(doas find "$drive/Bunny backups" -mindepth 2 -maxdepth 2 -type d)
if [ -z "$whole" ]; then
    fail "the first backup is on the drive" "$(doas find "$drive" -maxdepth 3 2>&1)"
    finish
fi
folder=$(dirname "$whole")

section "Backups from the last weeks"
recent=$(stamp '5 hours ago')
morning=$(date -u -d '3 days ago' +%Y%m%d)-080000
evening=$(date -u -d '3 days ago' +%Y%m%d)-200000
# bunny counts weeks from January 1, 1970: two days in the middle of one.
week=$((($(date +%s) / 604800 - 8) * 604800))
early=$(stamp "@$((week + 2 * 86400))")
late=$(stamp "@$((week + 4 * 86400))")
renamed="$morning before the move"
other="$drive/Bunny backups/another-computer"
doas mkdir -p "$other"
echo "11111111-2222-3333-4444-555555555555" | doas tee "$other/which-home.txt" >/dev/null
for name in "$recent" "$morning" "$evening" "$early" "$late" "$renamed"; do
    old_backup "$name"
done
old_backup "$morning" "$other"
old_backup "$evening" "$other"

section "A full drive: the backup fails, and no old one goes"
head -c 60M /dev/urandom >"$mine/big"
free=$(df -Pk "$drive" | awk 'NR == 2 { print $4 }')
doas fallocate -l "$((free - 10240))K" "$drive/fill"
backup
failed_with_error "the backup fails"
expect "it says the drive is full" "Not backed up: the drive is full."
there "the one that's too many is still there" "$morning"
there "and the one from two months ago" "$early"
doas rm "$drive/fill"
rm "$mine/big"

section "One that can't be removed completely"
stuck="$folder/$morning/home/made-at"
doas chattr +i "$stuck"
backup
status_is "the new backup works" 0
expect "it says so" "✓ Backed up your files to:"
expect "it says that one couldn't be removed" "Couldn't remove every old backup (bunny tries again next time): $folder/$morning.removing"
expect "and that the other one went" "Removed 1 old backup. bunny keeps one a day for a month, then one a week."
look "how it reads: $out"
gone "what's left doesn't look like a whole backup" "$morning"
there "it says that it's going" "$morning.removing"
gone "the older one of the two in one week went" "$early"
there "the newer one stays" "$late"
there "the newer one of the two on one day stays" "$evening"
there "everything from the last day stays" "$recent"
there "one that was renamed stays" "$renamed"
if doas test -d "$other/$morning" && doas test -d "$other/$evening"; then
    pass "the other computer's are all still there"
else
    fail "the other computer's are all still there" "$(doas ls "$other")"
fi

section "The next backup goes on with it"
doas chattr -i "$folder/$morning.removing/home/made-at"
stuck=
backup
status_is "the backup works" 0
expect "it says that it went" "Removed 1 old backup"
refuse "nothing was in the way" "Couldn't remove"
gone "nothing is left of it" "$morning.removing"
backup
refuse "then there's nothing more to remove" "Removed"

section "The ones that stay are still whole"
broken=
for name in "$recent" "$evening" "$late" "$renamed" "$(basename "$whole")"; do
    note="$folder/$name/home/${mine#/home/}/note.txt"
    [ "$(doas cat "$note" 2>&1)" = "the same in every backup" ] || broken="$broken $name"
done
if [ -z "$broken" ]; then
    pass "a file they shared with the ones that went is in all of them"
else
    fail "a file they shared with the ones that went is in all of them" "not in:$broken"
fi
b status
refuse "bunny status has no panic" "panicked at"
finish
