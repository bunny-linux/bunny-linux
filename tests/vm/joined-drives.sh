#!/bin/sh
# needs: spare-disk
# One btrfs can be spread over several drives, and Linux then names only one
# of them as mounted. bunny has to know the others are in use too (roadmap,
# after-alpha items 19 and 20).
# failure case: the installer is told to erase the drive that looks free but belongs to a mounted btrfs, and a backup goes to a drive that holds part of the system's own btrfs: both are refused, and nothing is written
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

SPARE=/dev/vdb
both=/mnt/bunny-joined
drive=/mnt/bunny-test-drive
file=/var/tmp/bunny-joined.img
toml=$HOME/joined.toml
loop=
cleanup() {
    cd / || return
    doas umount -l "$both" 2>/dev/null
    doas umount -l "$drive" 2>/dev/null
    [ -z "$loop" ] || doas losetup -d "$loop"
    doas btrfs device remove "${SPARE}2" / 2>/dev/null
    doas rm -f "$file" "$toml"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
backup() { sleep 1; b backup --config "$toml" --yes "$@"; out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
count_is() {
    n=$(find "$drive/Bunny backups" -mindepth 2 -maxdepth 2 -type d | grep -c .)
    if [ "$n" = "$2" ]; then pass "$1"; else fail "$1" "$n folders in the backups, expected $2"; fi
}
# Without this the test would prove nothing: bunny always saw the named one.
looks_free() {
    if lsblk -nro MOUNTPOINTS "$1" | grep -q .; then
        fail "lsblk shows $1 as free" "$(lsblk "$SPARE" 2>&1)"
    else
        pass "lsblk shows $1 as free"
    fi
}

if [ ! -b "$SPARE" ]; then
    look "No spare disk ($SPARE) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "The installer: a drive that's joined with another one"
truncate -s 2G "$file"
loop=$(doas losetup --find --show "$file")
doas mkdir -p "$both" "$drive"
if doas mkfs.btrfs -q -f "$loop" && doas mount "$loop" "$both" \
    && doas btrfs device add -f "$SPARE" "$both" >/dev/null; then
    pass "one btrfs is on $loop and $SPARE"
else
    fail "one btrfs is on $loop and $SPARE" "$(doas btrfs filesystem show 2>&1)"
    finish
fi
looks_free "$SPARE"
b install --dry-run --yes --user you --hostname vm --no-encrypt --disk vdb
failed_with_error "the installer refuses it"
expect "and says why" "/dev/vdb can't be used: it's in use (one btrfs is on it and on ${loop#/dev/})."
refuse "before any erase preview" "This ERASES everything"
b install --list-disks
status_is "the graphical installer's list works" 0
refuse "no drive in it can be used" '"unusable": null'
doas umount "$both"
b install --list-disks
expect "once it's unmounted, the drive can be used" '"unusable": null'

section "A backup: the drive also holds part of the system"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
doas wipefs -aq "$SPARE"
printf 'label: gpt\n,8G,L\n,8G,L\n' | doas sfdisk --quiet "$SPARE" >/dev/null 2>&1
doas udevadm settle
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F "${SPARE}1" \
    && doas mount "${SPARE}1" "$drive"; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk "$SPARE" 2>&1)"
    finish
fi
doas udevadm trigger --settle "${SPARE}1"
printf 'packages = []\n\n[backup]\ndrive = "%s"\n' "$(doas blkid -s UUID -o value "${SPARE}1")" >"$toml"
backup "$drive"
status_is "on its own, the drive takes a backup" 0
count_is "there's one" 1

if doas btrfs device add -f "${SPARE}2" / >/dev/null; then
    pass "the system's btrfs is on ${SPARE}2 too now"
else
    fail "the system's btrfs is on ${SPARE}2 too now" "$(doas btrfs filesystem show / 2>&1)"
    finish
fi
looks_free "${SPARE}2"
backup "$drive"
failed_with_error "a backup to the same drive is refused"
expect "it says why" "is on the same drive as your system or your files"
look "how it reads: $out"
count_is "nothing was written" 1
doas umount "$drive"
backup
failed_with_error "also when the config names the drive"
expect "it says why" "is the one your system or your files are on"
doas mount "${SPARE}1" "$drive"
count_is "nothing was written" 1

doas btrfs device remove "${SPARE}2" /
backup "$drive"
status_is "once the system has left the drive, it takes a backup again" 0
count_is "there are two" 2

finish
