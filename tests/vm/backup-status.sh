#!/bin/sh
# needs: spare-disk
# `bunny status` says how long ago the last backup to another drive was
# (the "Backup" line), and warns when a drive is named in the config and it's
# been over 7 days.
# failure case: a backup that fails (the drive isn't there, or is full) never counts: status keeps saying how old the last finished one is
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

by_hand=/mnt/bunny-test-drive
note=/var/log/bunny/last-backup
toml=$HOME/backup-status.toml
big=$HOME/backup-status-big
cleanup() {
    cd / || return
    doas umount -l "$by_hand" 2>/dev/null
    rm -f "$toml" "$big"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
backup() {
    sleep 1 # a backup's name is its time, to the second
    b backup --config "$toml" "$@"
    out=$(printf '%s' "$out" | tr -s '\n ' '  ')
}
name_drive() { printf 'packages = []\n\n[backup]\ndrive = "%s"\n' "$1" >"$toml"; }
no_drive() { printf 'packages = []\n' >"$toml"; }
# Only the Backup line and what's under it, without doas: as you'd run it.
backup_line() {
    b status "$toml"
    refuse "no panic" "panicked at"
    out=$(printf '%s\n' "$out" | awk '/^(✓|⚠|✗|·) / { on = /^[^ ]+ Backup / } /^$/ { on = 0 } on')
}
# Plays a last backup of $1 days ago.
days_ago() { date -u -d "$1 days ago" +%Y%m%d-%H%M%S | doas tee "$note" >/dev/null; }

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive"
# -m 0: no room kept for root, or the full drive below wouldn't be full.
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
printf 'label: gpt\n,8G,L\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F -m 0 /dev/vdb1; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
doas udevadm trigger --settle /dev/vdb1
uuid=$(doas blkid -s UUID -o value /dev/vdb1)
doas mkdir -p "$by_hand"

section "Before the first backup"
no_drive
backup_line
if [ -z "$out" ]; then pass "no drive named: no Backup line"; else
    fail "no drive named: no Backup line" "$out"
fi
name_drive "$uuid"
backup_line
expect "a drive named: it says there's none yet" "⚠ Backup        not backed up yet"
expect "and what to run" "bunny backup"

section "After a backup"
backup --yes
status_is "the backup works" 0
refuse "it was written down" "Couldn't write down"
backup_line
expect "status knows, with the drive unmounted" "✓ Backup        backed up "
refuse "it's no warning" "Plug the drive in"
no_drive
backup_line
expect "without a named drive it only says so" "· Backup        backed up "

section "More than 7 days ago"
name_drive "$uuid"
days_ago 6
backup_line
expect "6 days is fine" "✓ Backup        backed up 6 days ago"
days_ago 9
backup_line
expect "9 days is a warning" "⚠ Backup        last backed up 9 days ago"
expect "it says what to do" "Plug the drive in, then run:"
look "how it reads: $out"
no_drive
backup_line
expect "without a named drive it never warns" "· Backup        backed up 9 days ago"

section "A backup that fails doesn't count"
name_drive 00000000-0000-4000-8000-000000000000
backup
failed_with_error "a drive that isn't there is an error"
backup_line
expect "status still says 9 days" "⚠ Backup        last backed up 9 days ago"
name_drive "$uuid"
doas mount /dev/vdb1 "$by_hand"
free=$(df --output=avail -k "$by_hand" | tail -n 1)
# Leave 20 MB, then back up a new file of 100 MB.
doas fallocate -l "$((free - 20480))K" "$by_hand/filler"
doas umount "$by_hand"
head -c 100M /dev/urandom >"$big"
backup
failed_with_error "a full drive is an error"
expect "it says the drive is full" "the drive is full"
backup_line
expect "status still says 9 days" "⚠ Backup        last backed up 9 days ago"

section "The next one that works does"
rm -f "$big"
doas mount /dev/vdb1 "$by_hand"
doas rm "$by_hand/filler"
doas umount "$by_hand"
backup
status_is "the backup works" 0
backup_line
expect "status is fine again" "✓ Backup        backed up "

section "An undo leaves it alone"
if [ "$(findmnt -nvo FSROOT --target /var/log)" != "$(findmnt -nvo FSROOT --target /)" ]; then
    pass "/var/log isn't in the system's snapshots"
else
    look "/var/log is part of the system here (a Bunny install keeps it apart), so an undo would bring back an older answer"
fi

finish
