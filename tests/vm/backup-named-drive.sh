#!/bin/sh
# needs: spare-disk
# `bunny backup` without a folder: bunny finds the drive named in the config
# (`[backup] drive`), mounts it, backs up and unmounts it. What a backup holds
# is backup-to-a-drive.sh's job.
# failure case: the config names the system's own drive, a FAT drive, or one that isn't plugged in; the drive is open read-only elsewhere, in use, left mounted by a bunny that was killed, or pulled out halfway; and Ctrl+C: it says "Not backed up", writes nothing where it shouldn't, and doesn't leave the drive mounted
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

by_hand=/mnt/bunny-test-drive
own=/run/bunny-backup/drive
mine=$HOME/backup-test
toml=$HOME/backup-test.toml
user=
cleanup() {
    cd / || return
    [ -z "$user" ] || doas kill "$user" 2>/dev/null
    doas umount -l "$own" 2>/dev/null
    doas umount -l "$by_hand" 2>/dev/null
    rm -rf "$mine" "$toml" "$HOME/stopped.txt"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
backup() { b backup --config "$toml" "$@"; one_line; }
name_drive() { printf 'packages = []\n\n[backup]\ndrive = "%s"\n' "$1" >"$toml"; }

not_left_mounted() {
    if findmnt -n --mountpoint "$own" >/dev/null; then
        fail "$1" "still at $own"
    else
        pass "$1"
    fi
}
# The finished backups on the drive, looked at by hand.
count_is() {
    doas mount -o ro LABEL=bunny-ext4 "$by_hand"
    n=$(find "$by_hand/Bunny backups" -mindepth 2 -maxdepth 2 -name '????????-??????' | grep -c .)
    half=$(find "$by_hand/Bunny backups" -mindepth 2 -maxdepth 2 -name '*.unfinished' | grep -c .)
    doas umount "$by_hand"
    if [ "$n" = "$2" ]; then pass "$1"; else fail "$1" "$n finished backups, expected $2"; fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive with an ext4 and a FAT partition"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
printf 'label: gpt\n,8G,L\n,1G,U\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F -L bunny-ext4 /dev/vdb1 \
    && doas mkfs.vfat -n BUNNYFAT /dev/vdb2 >/dev/null; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
doas udevadm trigger --settle /dev/vdb1 /dev/vdb2
uuid=$(doas blkid -s UUID -o value /dev/vdb1)
fat=$(doas blkid -s UUID -o value /dev/vdb2)
doas mkdir -p "$by_hand"
mkdir -p "$mine"
echo "the first version" >"$mine/notes.txt"

section "No drive named yet"
printf 'packages = []\n' >"$toml"
backup
failed_with_error "without a folder it can't go on"
expect "it says how to start" "bunny backup /mnt/backup"
name_drive sdb1
backup
failed_with_error "a device name is refused"
expect "it says why" "isn't a drive's UUID"
b check "$toml"
expect "bunny check says it too" "isn't a drive's UUID"
name_drive 00000000-0000-4000-8000-000000000000
backup
failed_with_error "a drive that isn't plugged in is refused"
expect "it says so" "the drive named in your config isn't there."

section "Never the system's own drive, nor a format that can't hold them"
name_drive "$(doas blkid -s UUID -o value "$(findmnt -nvo SOURCE /)")"
backup --yes
failed_with_error "the system's drive is refused"
expect "it says why" "is the one your system or your files are on"
not_left_mounted "it wasn't mounted"
if [ -e "/Bunny backups" ] || [ -e "/home/Bunny backups" ]; then
    fail "nothing was written to it" "there's a Bunny backups folder"
else
    pass "nothing was written to it"
fi
name_drive "$fat"
backup --yes
failed_with_error "a FAT drive is refused"
expect "it says what it is" "is formatted as vfat"
not_left_mounted "it wasn't mounted"

section "The first backup shows how to name the drive"
printf 'packages = []\n' >"$toml"
doas mount /dev/vdb1 "$by_hand"
b backup --config "$toml" --yes "$by_hand"
status_is "a backup to a folder works" 0
lines=$(printf '%s\n' "$out" | grep -A 1 '^    \[backup\]')
if [ "$lines" = "    [backup]
    drive = \"$uuid\"" ]; then pass "it shows the lines to add"; else
    fail "it shows the lines to add" "got: $lines"
    show
fi
printf '%s\n' "$lines" >>"$toml"
sleep 1
backup "$by_hand"
refuse "with the drive named, it doesn't show them again" "Next time, bunny can"
doas umount "$by_hand"
b check "$toml"
status_is "the config with those lines is fine" 0

section "Without a folder"
sleep 1 # a backup's name is its time, to the second
echo "the second version" >"$mine/notes.txt"
b backup --config "$toml"
status_is "the backup works" 0
expect "it says where, from the drive's top" "  Bunny backups/"
refuse "not bunny's own folder" "$own"
expect "and that you can unplug the drive" "You can unplug the drive now."
look "how it reads: $out"
not_left_mounted "the drive isn't mounted any more"
count_is "it's next to the two made by hand" 3

section "The drive is open somewhere else too"
doas mount /dev/vdb1 "$by_hand"
sleep 1
backup
status_is "the backup works" 0
expect "it says where it's still open" "The drive is still open at $by_hand"
refuse "it doesn't say to unplug it" "You can unplug"
if findmnt -n --mountpoint "$by_hand" >/dev/null; then pass "bunny left that alone"; else
    fail "bunny left that alone" "$by_hand isn't mounted any more"
fi
doas umount "$by_hand"
count_is "there are four" 4
sleep 1
doas mount -o ro /dev/vdb1 "$by_hand"
backup
failed_with_error "open read-only there, it can't back up"
expect "it says so" "couldn't mount"
not_left_mounted "it isn't mounted"
doas umount "$by_hand"

section "Left mounted by a bunny that was killed"
doas mkdir -p "$own"
doas mount /dev/vdb1 "$own"
doas sh -c "cd $own && exec sleep 299" &
sleep 2
user=$(pgrep -f '^sleep 299$')
backup
failed_with_error "in use by something, it stops"
expect "it says what to do" "Restart the computer"
doas kill "$user"
user=
sleep 1
backup
status_is "not in use, it just works" 0
not_left_mounted "the drive isn't mounted any more"
count_is "there are five" 5

# Starts a backup and waits until a big new file is being copied.
start_big_copy() {
    head -c 1500M /dev/zero | tr '\0' "$1" >"$mine/zz-big"
    timeout 300 "$BUNNY" backup --config "$toml" >"$HOME/stopped.txt" 2>&1 </dev/null &
    running=$!
    until doas sh -c "ls -A '$own/Bunny backups'/*/*.unfinished'$mine' 2>/dev/null" | grep -q zz-big; do
        if ! kill -0 "$running" 2>/dev/null; then
            fail "the copying was seen" "it ended before this could look"
            break
        fi
        sleep 0.1
    done
}
says_it_stopped() {
    wait "$running"
    # shellcheck disable=SC2034 # failed_with_error reads it
    code=$?
    out=$(cat "$HOME/stopped.txt")
    one_line
    failed_with_error "it's an error"
    refuse "it never says it worked" "✓ Backed up"
    refuse "no panic" "panicked at"
}

section "Ctrl+C halfway"
start_big_copy x
# In a terminal, both get it at once.
doas pkill -INT -f "backup --config $toml"
doas pkill -INT -x rsync
says_it_stopped
expect "it says you stopped it" "Not backed up: you stopped it (Ctrl+C)"
not_left_mounted "the drive isn't mounted any more"
count_is "it isn't counted as a backup" 5
if [ "$half" = 1 ]; then pass "what was copied is kept to go on from"; else
    fail "what was copied is kept to go on from" "$half unfinished backups"
fi

section "The disk is taken out of the VM halfway"
device=$(readlink -f /sys/block/vdb | sed 's|/virtio[0-9].*||')
if [ ! -e "$device/remove" ]; then
    fail "the disk can be taken out of the VM" "no $device/remove"
    finish
fi
start_big_copy y
echo 1 | doas tee "$device/remove" >/dev/null
says_it_stopped
expect "it says it's not backed up" "Not backed up:"
look "what it said: $out"
if findmnt -n --mountpoint "$own" >/dev/null; then
    look "the drive that's gone is still listed at $own: the next backup has to clear it"
fi
backup
failed_with_error "without the drive, it stops"
expect "it says the drive isn't there" "isn't there"
echo 1 | doas tee /sys/bus/pci/rescan >/dev/null
n=0
until [ -e "/dev/disk/by-uuid/$uuid" ] || [ $n -gt 30 ]; do
    n=$((n + 1))
    sleep 1
done
doas udevadm settle
backup
status_is "plugged in again, the same command works" 0
not_left_mounted "the drive isn't mounted any more"
doas mount -o ro "UUID=$uuid" "$by_hand"
newest=$(find "$by_hand/Bunny backups" -mindepth 2 -maxdepth 2 -type d | sort | tail -n 1)
if said=$(doas diff -r "$mine" "$newest$mine" 2>&1); then
    pass "the new one has everything"
else
    fail "the new one has everything" "$(printf '%s' "$said" | head -n 5)"
fi
doas umount "$by_hand"

finish
