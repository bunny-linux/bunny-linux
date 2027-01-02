#!/bin/sh
# needs: spare-disk
# `bunny backup --restore`: everything in a backup, copied into one new folder
# in your home folder. The drive holds this computer's backup (made by bunny)
# and one from an "old-laptop" (made by hand here), as after a laptop died.
# failure case: the drive goes away halfway, Ctrl+C, a disk without room, a drive with no backup or only one that was cut short, and a drive made to trick root (a device, a program that runs as root, a link to /etc): it never says it worked, never looks whole, and the files you have stay as they are
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

# What this test makes stays in the VM: each test starts from a fresh one.
drive=/mnt/bunny-test-drive
own=/run/bunny-backup/drive
mine=$HOME/restore-test
toml=$HOME/restore-test.toml
old="$drive/Bunny backups/old-laptop"
trap 'cd / && doas umount -l "$own" "$drive" 2>/dev/null' EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
restore() { b backup "$@" --restore; one_line; }
# The new folders, one per line.
folders() { find "$HOME" -mindepth 1 -maxdepth 1 -type d -name "$1" | sort; }
no_folder() {
    left=$(folders "$2")
    if [ -z "$left" ]; then pass "$1"; else fail "$1" "there: $left"; fi
}
mine_untouched() {
    if [ "$(cat "$mine/notes.txt")" = "what I have now" ]; then pass "$1"; else
        fail "$1" "notes.txt says: $(cat "$mine/notes.txt" 2>&1)"
    fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive with two computers' backups"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
printf 'label: gpt\n,,L\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
doas mkdir -p "$drive"
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F -L bunny-ext4 /dev/vdb1 \
    && doas mount /dev/vdb1 "$drive"; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
doas udevadm trigger --settle /dev/vdb1
uuid=$(doas blkid -s UUID -o value /dev/vdb1)
printf 'packages = []\n' >"$toml"
mkdir -p "$mine"
echo "what the backup has" >"$mine/notes.txt"

restore "$drive"
failed_with_error "a drive without backups is refused"
expect "it says so" "there's no backup in $drive"
doas mkdir -p "$old/20261229-120000.unfinished/home/you"
restore "$drive"
failed_with_error "one that was cut short isn't restored"
expect "it says where that one is" "old-laptop/20261229-120000.unfinished"

b backup --config "$toml" --yes "$drive"
status_is "this computer's own backup" 0
echo "what I have now" >"$mine/notes.txt"

# The old laptop: a newer and an older backup, 17:02 UTC.
for day in 27 28; do
    doas mkdir -p "$old/202612$day-170200/home/you/a folder"
    echo "December $day" | doas tee "$old/202612$day-170200/home/you/a folder/diary.txt" >/dev/null
done
there="$old/20261228-170200/home/you"
echo "a system inside" | doas tee "$there/machine.img" >/dev/null
doas truncate -s 1G "$there/machine.img"
doas ln "$there/a folder/diary.txt" "$there/the same diary"
doas ln -s "a folder" "$there/link"
doas chmod 600 "$there/a folder/diary.txt"
doas chown -hR "$(id -u):$(id -g)" "$old/20261227-170200/home/you" "$there"
# Things only someone else's drive would have.
doas cp /bin/id "$there/runs-as-root"
doas chown root "$there/runs-as-root"
doas chmod 4755 "$there/runs-as-root"
doas mknod -m 666 "$there/a-disk" b 1 0

section "It asks whose files, which backup and the folder's name"
restore "$drive"
refuse "no panic" "panicked at"
expect "it asks whose files" "Which computer's files?"
expect "without an answer nothing happens" "Nothing was changed."
no_folder "and there's no new folder" 'old-laptop 20*'
# Which number old-laptop has depends on this computer's name.
number=$(printf '%s' "$out" | grep -o '[12]) old-laptop' | cut -c1)
ANSWERS="$number


n" b backup "$drive" --restore
look "how it reads: $out"
one_line
expect "it says what would happen first" "The files you have now stay as they are"
expect "a no changes nothing" "Nothing was changed."
no_folder "there's still no new folder" 'old-laptop 20*'
ANSWERS="$number


y" restore "$drive"
status_is "Enter for the newest and the usual name works" 0
expect "it says so" "✓ Restored your files to a new folder:"
mine_untouched "the files you have are as they were"
new=$(folders 'old-laptop 2026-12-2?' | head -n 1)
if [ -n "$new" ]; then pass "the folder has the computer's name and the day"; else
    fail "the folder has the computer's name and the day" "$(ls "$HOME")"
fi
new=${new:-/nowhere}
if said=$(doas diff -r --no-dereference -x a-disk "$there" "$new/you" 2>&1); then
    pass "it has the same files"
else
    fail "it has the same files" "$(printf '%s' "$said" | head -n 5)"
fi
if [ "$(cat "$new/you/a folder/diary.txt")" = "December 28" ]; then
    pass "from the newest backup, and you can read them"
else
    fail "from the newest backup, and you can read them" "$(ls -la "$new" "$new/you" 2>&1)"
fi
if [ "$(stat -c '%a %U %h' "$new/you/a folder/diary.txt")" = "600 $(id -un) 2" ]; then
    pass "with their owner, permissions and second name"
else
    fail "with their owner, permissions and second name" "$(stat -c '%a %U %h' "$new/you/a folder/diary.txt" 2>&1)"
fi
size=$(du -k "$new/you/machine.img" | cut -f1)
if [ "${size:-9999}" -le 1024 ]; then pass "a virtual machine's empty disk takes no room"; else
    fail "a virtual machine's empty disk takes no room" "it takes ${size:-?} KB"
fi
if [ -f "$new/you/runs-as-root" ] && [ ! -u "$new/you/runs-as-root" ] && [ ! -e "$new/you/a-disk" ]; then
    pass "nothing on the drive gets root's rights"
else
    fail "nothing on the drive gets root's rights" "$(ls -l "$new/you" 2>&1)"
fi
if [ "$(stat -c '%a %U' "$new")" = "700 $(id -un)" ]; then pass "the folder is yours, and only yours"; else
    fail "the folder is yours, and only yours" "$(stat -c '%a %U' "$new" 2>&1)"
fi

section "Another backup, and your own name for the folder"
ANSWERS="$number
2
../somewhere else
From the laptop
y" restore "$drive"
status_is "it works" 0
expect "a name that leads somewhere else is asked again" "can't have a / in it"
if [ "$(cat "$HOME/From the laptop/you/a folder/diary.txt")" = "December 27" ]; then
    pass "the older backup, in the folder you named"
else
    fail "the older backup, in the folder you named" "$(find "$HOME/From the laptop" 2>&1 | head -n 5)"
fi
ANSWERS="$number

From the laptop
y" restore "$drive"
status_is "the same name again works" 0
if [ "$(cat "$HOME/From the laptop/you/a folder/diary.txt")" = "December 27" ] \
    && [ "$(cat "$HOME/From the laptop 2/you/a folder/diary.txt")" = "December 28" ]; then
    pass "it gets a number, and the two aren't mixed"
else
    fail "it gets a number, and the two aren't mixed" "$(ls "$HOME" 2>&1)"
fi
restore "$drive" --yes
failed_with_error "with --yes it doesn't guess whose files"
expect "it says so" "bunny has to ask which one"

section "A link instead of files"
doas mkdir -p "$old/20261231-170200"
doas ln -s /etc "$old/20261231-170200/home"
ANSWERS="$number
1" restore "$drive"
failed_with_error "it isn't followed"
expect "it says so" "there are no files in that backup"
doas mv "$old/20261231-170200" "$drive/a link"

section "The drive named in the config"
doas mv "$old" "$drive/old-laptop"
doas umount "$drive"
printf '\n[backup]\ndrive = "%s"\n' "$uuid" >>"$toml"
restore --config "$toml" --yes
status_is "it finds the drive and restores" 0
expect "and says you can unplug it" "You can unplug the drive now."
if findmnt -n --mountpoint "$own" >/dev/null; then
    fail "the drive isn't mounted any more" "still at $own"
else
    pass "the drive isn't mounted any more"
fi
new=$(folders "$(hostname) 20*" | head -n 1)
if [ "$(cat "${new:-/nowhere}/${mine#/home/}/notes.txt")" = "what the backup has" ]; then
    pass "the file is there as it was in the backup"
else
    fail "the file is there as it was in the backup" "$(ls "$HOME" 2>&1)"
fi
mine_untouched "and yours is as it was"
printf 'packages = []\n\n[backup]\ndrive = "00000000-0000-4000-8000-000000000000"\n' >"$toml"
restore --config "$toml"
failed_with_error "a drive that isn't plugged in is refused"
expect "it says \"not restored\", not \"not backed up\"" "✗ Not restored: the drive named in your config isn't there."

# From here only the old laptop's: then --yes knows which one.
doas mount /dev/vdb1 "$drive"
doas mv "$drive/Bunny backups" "$drive/this computer's"
doas mkdir "$drive/Bunny backups"
doas mv "$drive/old-laptop" "$old"

section "No room on your disk"
head -c 1500M /dev/zero | tr '\0' x | doas tee "$there/film" >/dev/null
doas chown "$(id -u):$(id -g)" "$there/film"
free=$(df -Pk "$HOME" | awk 'NR == 2 { print $4 }')
# 2 GB stay free: enough for the film, not for the film and the system.
fallocate -l "$((free - 2 * 1024 * 1024))K" "$HOME/restore-fill"
restore "$drive" --yes --name "No room"
failed_with_error "it's refused before it starts"
expect "it says how much is needed" "the backup needs 1.5 GB"
no_folder "there's no new folder" 'No room*'
truncate -s 0 "$HOME/restore-fill"
sync -f "$HOME"

# Starts restoring the big film, and freezes rsync while it's being copied.
# On a fast computer the whole film takes a second, so whatever stops the copy
# would often come too late. `carry_on` lets rsync go on after that.
start_restoring() {
    doas sh -c 'sync; echo 3 >/proc/sys/vm/drop_caches'
    timeout 300 "$BUNNY" backup "$drive" --restore --yes --name "$1" >"$HOME/stopped.txt" 2>&1 </dev/null &
    running=$!
    # One shell that only looks, without a pause or a new program each time.
    # shellcheck disable=SC2016 # the inner shell reads these
    if ! doas sh -c '
        while kill -0 "$2" 2>/dev/null; do
            for film in "$1"/you/.film.*; do
                [ -e "$film" ] && exec pkill -STOP -x rsync
            done
        done
        exit 1' look "$HOME/$1 (not complete)" "$running"; then
        fail "the copying was seen" "it ended before this could look"
    fi
}
carry_on() { doas pkill -CONT -x rsync; }

says_it_stopped() {
    wait "$running"
    # shellcheck disable=SC2034 # failed_with_error reads it
    code=$?
    out=$(cat "$HOME/stopped.txt")
    one_line
    failed_with_error "it's an error"
    refuse "it never says it worked" "✓ Restored"
    refuse "no panic" "panicked at"
    if [ -e "$HOME/$1" ]; then fail "the folder doesn't look whole" "$HOME/$1 is there"; else
        pass "the folder doesn't look whole"
    fi
    expect "it says where the rest is" "$HOME/$1 (not complete)"
}

section "Ctrl+C halfway"
start_restoring "Stopped"
# In a terminal, both get it at once.
doas pkill -INT -f "backup $drive --restore"
doas pkill -INT -x rsync
carry_on
says_it_stopped "Stopped"
expect "it says you stopped it" "you stopped it (Ctrl+C)"

section "The drive goes away halfway"
start_restoring "Pulled"
# ext4's own switch for testing this (EXT4_IOC_SHUTDOWN): from here on nothing
# can be read from the drive, as when a cable is pulled.
if ! doas python3 -c 'import fcntl, os, struct, sys
fcntl.ioctl(os.open(sys.argv[1], os.O_RDONLY), 0x8004587D, struct.pack("I", 2))' "$drive"; then
    fail "the drive can be cut off" "ext4 refused"
fi
carry_on
says_it_stopped "Pulled"
look "what it said: $out"
mine_untouched "the files you have are as they were"
doas umount -l "$drive"
doas mount /dev/vdb1 "$drive"
restore "$drive" --yes --name "Once more"
status_is "plugged in again, the same command works" 0
if doas cmp -s "$there/film" "$HOME/Once more/you/film"; then pass "the film is whole"; else
    fail "the film is whole" "$(ls -l "$HOME/Once more/you" 2>&1)"
fi

finish
