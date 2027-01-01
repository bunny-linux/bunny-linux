#!/bin/sh
# needs: spare-disk
# `bunny backup <folder>`: your files copied to another drive (roadmap 19,
# the first drive step). The spare disk plays a drive that already has files:
# an ext4, a btrfs and a FAT partition. Backups go next to what's there, a
# second one links what didn't change, and everything comes back the same.
# failure case: the drive is pulled out halfway (cut off suddenly, then taken out of the VM while it copies): it says "Not backed up", the backup before it is whole, and the next one goes on without taking over a file that the pull damaged; also a drive that isn't mounted, a Windows format and a full drive
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
mine=$HOME/backup-test
cleanup() {
    cd / || return
    doas umount -l "$drive" 2>/dev/null
    rm -rf "$mine" "$HOME/backup-test-back"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
backup() { b backup "$@"; one_line; }

# This computer's folder on the drive, and what's in it.
folder() { find "$drive/Bunny backups" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | head -n 1; }
named() { find "$(folder)" -mindepth 1 -maxdepth 1 -name "$1" -printf '%f\n' 2>/dev/null | sort; }
finished() { named '????????-??????'; }
unfinished_gone() {
    left=$(named '*.unfinished')
    if [ -z "$left" ]; then pass "$1"; else fail "$1" "still there: $left"; fi
}
newest() { finished | tail -n 1; }
count_is() {
    n=$(finished | grep -c .)
    if [ "$n" = "$2" ]; then pass "$1"; else fail "$1" "$n finished backups, expected $2: $(named '*' | tr '\n' ' ')"; fi
}
# A virtual machine's disk says 1 GB and takes a few KB. Its copy may take
# at most 1 MB.
stays_small() {
    size=$(doas du -k "$2" 2>/dev/null | cut -f1)
    if [ -n "$size" ] && [ "$size" -le 1024 ]; then pass "$1"; else
        fail "$1" "it takes ${size:-?} KB: $(doas ls -ls "$2" 2>&1)"
    fi
}
same_files() {
    if diff_said=$(doas diff -r --no-dereference "$mine" "$(folder)/$2$mine" 2>&1); then
        pass "$1"
    else
        fail "$1" "$(printf '%s' "$diff_said" | head -n 5)"
    fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive with three partitions"
# rsync is part of Gentoo's usual system, but Portage can be built without it.
if ! command -v rsync >/dev/null; then
    doas mkdir -p "$drive"
    backup "$drive"
    expect "without rsync it says how to get it" "bunny add net-misc/rsync"
    doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
fi
if command -v rsync >/dev/null; then pass "rsync is there"; else
    fail "rsync is there" "couldn't install net-misc/rsync"
    finish
fi
printf 'label: gpt\n,8G,L\n,8G,L\n,1G,U\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
# -m 0: ext4 keeps no room aside for root, so "full" below is really full.
if doas mkfs.ext4 -q -m 0 -L bunny-ext4 /dev/vdb1 && doas mkfs.btrfs -q -L bunny-btrfs /dev/vdb2 \
    && doas mkfs.vfat -n BUNNYFAT /dev/vdb3 >/dev/null; then
    pass "ext4, btrfs and FAT partitions"
else
    fail "ext4, btrfs and FAT partitions" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
doas mkdir -p "$drive"
mkdir -p "$mine/a folder"
echo "the first version" >"$mine/notes.txt"
chmod 600 "$mine/notes.txt"
head -c 20M /dev/urandom >"$mine/a folder/film"
ln -s notes.txt "$mine/link"
echo "a system inside" >"$mine/machine.img"
truncate -s 1G "$mine/machine.img"

section "Refused, with nothing changed"
backup /mnt/there-is-no-such-folder
failed_with_error "a folder that isn't there is refused"
expect "it says so" "there's no folder /mnt/there-is-no-such-folder"
backup "$drive"
failed_with_error "a drive that isn't mounted is refused"
expect "it says the folder is on the system's drive" "is on the same drive as your system or your files"
expect "and how to mount one" "mount /dev/<your drive's partition> $drive"
if [ -e "$drive/Bunny backups" ]; then fail "nothing was written to the system's drive" "$(ls "$drive")"; else
    pass "nothing was written to the system's drive"
fi
doas mount /dev/vdb3 "$drive"
backup "$drive"
failed_with_error "a FAT drive is refused"
expect "it says what it is" "is formatted as vfat"
if [ -z "$(ls -A "$drive")" ]; then pass "nothing was written to it"; else fail "nothing was written to it" "$(ls -A "$drive")"; fi
doas umount "$drive"

for format in ext4 btrfs; do
    section "A drive ($format) that already has files"
    doas mount "LABEL=bunny-$format" "$drive"
    echo "was here first" | doas tee "$drive/theirs.txt" >/dev/null
    echo "the first version" >"$mine/notes.txt"
    backup "$drive"
    refuse "no panic" "panicked at"
    expect "the first time it says where the backup goes" "$drive/Bunny backups/"
    expect "and that anyone with the drive can read it" "Anyone who has the drive can read the backup"
    count_is "without an answer nothing is copied" 0
    ANSWERS='y' backup "$drive"
    status_is "the first backup works" 0
    expect "it says so" "✓ Backed up your files to:"
    count_is "there's one backup" 1
    first=$(newest)
    same_files "it has the same files" "$first"
    stays_small "a virtual machine's empty disk takes no room" "$(folder)/$first$mine/machine.img"
    if [ "$(doas stat -c '%a %U' "$(folder)/$first$mine/notes.txt")" = "600 $(id -un)" ]; then
        pass "with their owner and permissions"
    else
        fail "with their owner and permissions" "$(doas stat -c '%a %U' "$(folder)/$first$mine/notes.txt" 2>&1)"
    fi
    sleep 1
    echo "the second version" >"$mine/notes.txt"
    backup "$drive"
    status_is "the second backup works, without a question" 0
    refuse "it doesn't ask again" "Back up now?"
    count_is "there are two backups" 2
    second=$(newest)
    same_files "the second has the files as they are now" "$second"
    if doas grep -q "the first version" "$(folder)/$first$mine/notes.txt"; then
        pass "the first still has the older version"
    else
        fail "the first still has the older version" "$(doas cat "$(folder)/$first$mine/notes.txt" 2>&1)"
    fi
    one=$(doas stat -c %i "$(folder)/$first$mine/a folder/film" 2>&1)
    two=$(doas stat -c %i "$(folder)/$second$mine/a folder/film" 2>&1)
    if [ "$one" = "$two" ]; then pass "a file that didn't change takes no room twice"; else
        fail "a file that didn't change takes no room twice" "inodes $one and $two"
    fi
    if [ "$(cat "$drive/theirs.txt")" = "was here first" ]; then pass "the file that was on the drive is untouched"; else
        fail "the file that was on the drive is untouched" "$(cat "$drive/theirs.txt" 2>&1)"
    fi
    doas umount "$drive"
done

section "The drive gets full"
doas mount LABEL=bunny-ext4 "$drive"
free=$(df -Pk "$drive" | awk 'NR == 2 { print $4 }')
doas fallocate -l "$((free - 10240))K" "$drive/fill"
head -c 60M /dev/urandom >"$mine/bigger than the room left"
backup "$drive"
failed_with_error "a backup that doesn't fit fails"
expect "it says the drive is full" "Not backed up: the drive is full."
expect "and that the ones before are whole" "The 2 backups before it are still whole."
count_is "it isn't counted as a backup" 2
unfinished_gone "its part was removed again"
# A backup cut short earlier still takes room: bunny names it, and leaves it.
left=$(folder)/20260101-000000.unfinished
doas mkdir -p "$left/home"
backup "$drive"
failed_with_error "it fails too with an unfinished backup on the drive"
expect "it names what's left of that one" "a backup that was cut short before: $left"
refuse "and not a whole backup to delete" "The oldest:"
if doas test -d "$left"; then pass "bunny didn't delete it"; else fail "bunny didn't delete it" "$left is gone"; fi
count_is "the whole backups are all there" 2
doas rm -r "$left"
unfinished_gone "after deleting it nothing unfinished is left"
rm "$mine/bigger than the room left"
doas rm "$drive/fill"
# On the drive for good, or the sudden cut below would bring the file back.
doas sync -f "$drive"

# Starts a backup and waits until a new big file, filled with $1, is in the
# unfinished backup: still being copied (.zz-big.<letters>), or copied and on
# its way to the drive. The copying alone can be over between two looks; writing
# it out takes much longer, and the backup stays unfinished until that's done.
start_big_copy() {
    head -c 1500M /dev/zero | tr '\0' "$1" >"$mine/zz-big"
    timeout 300 "$BUNNY" backup "$drive" >"$HOME/pulled.txt" 2>&1 </dev/null &
    running=$!
    seen=yes
    until doas ls -A "$(folder)"/*.unfinished"$mine" 2>/dev/null | grep -q 'zz-big'; do
        if ! kill -0 "$running" 2>/dev/null; then
            seen=no # it ended before this could look
            break
        fi
        sleep 0.1
    done
}
# What that backup says once the drive is gone.
says_it_failed() {
    wait "$running"
    code=$?
    out=$(cat "$HOME/pulled.txt")
    one_line
    if [ $seen = no ]; then
        fail "the drive went while a big file was copied" "the copy wasn't seen; what bunny said:"
        show
    elif [ "$code" = 124 ]; then
        fail "bunny notices that the drive is gone" "it was still waiting after 5 minutes"
    else
        failed_with_error "bunny notices that the drive is gone"
    fi
    refuse "no panic" "panicked at"
    expect "it says it's not backed up" "Not backed up:"
    expect "and what to do" "the same command again"
    refuse "it never says it worked" "✓ Backed up"
}
mount_again() {
    n=0
    until doas mount LABEL=bunny-ext4 "$drive" 2>/dev/null; do
        n=$((n + 1))
        if [ $n -gt 30 ]; then
            fail "the drive is back" "it doesn't mount again: $(lsblk 2>&1)"
            finish
        fi
        sleep 1
    done
    pass "the drive is back"
    sleep 1
}

section "The drive is pulled out halfway"
before=$(newest)
echo "written before the drive went" >"$mine/new.txt"
start_big_copy x
# ext4's own switch for testing this (EXT4_IOC_SHUTDOWN, without writing out
# what's waiting): from here on nothing reaches the drive, as when a cable is
# pulled. Taking the disk out of the VM isn't that sudden, see below.
if ! doas python3 -c 'import fcntl, os, struct, sys
fcntl.ioctl(os.open(sys.argv[1], os.O_RDONLY), 0x8004587D, struct.pack("I", 2))' "$drive"; then
    fail "the drive can be cut off" "ext4 refused"
fi
says_it_failed
doas umount -l "$drive"
mount_again
count_is "the unfinished one isn't counted as a backup" 2
if doas grep -q "the second version" "$(folder)/$before$mine/notes.txt"; then
    pass "the backup before it is whole"
else
    fail "the backup before it is whole" "$(doas ls -l "$(folder)/$before$mine" 2>&1)"
fi
# What a pulled drive can leave in the unfinished one: a file with the right
# size and date, and nothing in it. Next to it a file that did arrive.
half=$(named '*.unfinished' | tail -n 1)
half=$(folder)/${half:-20260101-000000.unfinished}$mine
echo "this one arrived" >"$mine/arrived.txt"
doas mkdir -p "$half"
doas rm -f "$half/new.txt" "$half/arrived.txt"
doas cp -p "$mine/new.txt" "$mine/arrived.txt" "$half/"
head -c "$(stat -c %s "$mine/new.txt")" /dev/zero | doas tee "$half/new.txt" >/dev/null
doas touch -r "$mine/new.txt" "$half/new.txt"
arrived=$(doas stat -c %i "$half/arrived.txt")
backup "$drive"
status_is "the same command works again" 0
count_is "there are three backups" 3
same_files "the new one has everything, also what the pull damaged" "$(newest)"
if [ "$(doas stat -c %i "$(folder)/$(newest)$mine/arrived.txt" 2>&1)" = "$arrived" ]; then
    pass "a file that did arrive isn't copied twice"
else
    fail "a file that did arrive isn't copied twice" "it's a new copy"
fi
unfinished_gone "the unfinished one is gone"
look "how it reads: $out"

section "The disk is taken out of the VM halfway"
# Here Linux first writes out what's waiting, and only then lets the disk
# go. So the copy may just get finished, although bunny can't be sure and says
# it's not backed up. What counts: a backup with a finished name is whole.
device=$(readlink -f /sys/block/vdb | sed 's|/virtio[0-9].*||')
if [ ! -e "$device/remove" ]; then
    fail "the disk can be taken out of the VM" "no $device/remove"
    finish
fi
before=$(newest)
start_big_copy y
echo 1 | doas tee "$device/remove" >/dev/null
says_it_failed
look "what it said: $out"
doas umount -l "$drive"
echo 1 | doas tee /sys/bus/pci/rescan >/dev/null
mount_again
if [ "$(newest)" = "$before" ]; then
    pass "it has no finished name, so it doesn't look like a backup"
else
    same_files "it got its finished name, and is whole" "$(newest)"
fi
backup "$drive"
status_is "the same command works again" 0
same_files "the new one has everything" "$(newest)"
unfinished_gone "nothing unfinished is left"

section "Getting everything back (the Guide's command)"
back=$HOME/backup-test-back
mkdir -p "$back"
if said=$(doas rsync -aHS "$(folder)/$(newest)$mine/" "$back/" 2>&1 \
    && diff -r --no-dereference "$mine" "$back" 2>&1); then
    pass "the files are the same"
else
    fail "the files are the same" "$(printf '%s' "$said" | head -n 5)"
fi
stays_small "the virtual machine's disk is still small" "$back/machine.img"

finish
