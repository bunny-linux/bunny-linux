#!/bin/sh
# needs: spare-disk
# Two computers with the same name back up to one drive, and each keeps a
# folder of its own (roadmap 19). The second and third computer are this VM
# with another disk mounted as /home, seen only by the commands run there.
# failure case: both have the same name, one has a backup that was cut short, and the first one's folder gets deleted: the files are never mixed, nothing of the other computer is removed, and "no" to the question makes no folder
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
all="$drive/Bunny backups"
mine=$HOME/backup-test
# Outside /home, which is another one on the other computers.
outside=/var/tmp/backup-same-name
second=
third=
cleanup() {
    cd / || return
    doas umount -l "$drive" 2>/dev/null
    [ -z "$second" ] || doas losetup -d "$second"
    [ -z "$third" ] || doas losetup -d "$third"
    doas rm -rf "$mine" "$outside"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
here() { sleep 1; b backup --yes "$drive"; one_line; }
# Runs `bunny backup` on another computer. $1: the disk that's its /home,
# $2: its name, the rest: options. $ANSWERS works as with b.
there() {
    sleep 1 # a backup's name is its time, to the second
    disk=$1
    printf 'hostname="%s"\n' "$2" | doas tee "$outside/hostname" >/dev/null
    shift 2
    out=$(printf '%s\n' "${ANSWERS:-}" | doas unshare --mount sh -c "
        mount $disk /home &&
        mount --bind $outside/hostname /etc/conf.d/hostname &&
        cd / && exec $outside/bunny backup $* $drive" 2>&1)
    # shellcheck disable=SC2034 # status_is reads it
    code=$?
    ANSWERS=""
    one_line
}
folders() { find "$all" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort | tr '\n' ','; }
folders_are() {
    got=$(folders)
    if [ "$got" = "$2" ]; then pass "$1"; else fail "$1" "got $got expected $2"; show; fi
}
count_is() {
    n=$(find "$all/$2" -mindepth 1 -maxdepth 1 -name '????????-??????' | grep -c .)
    if [ "$n" = "$3" ]; then pass "$1"; else fail "$1" "$n finished backups, expected $3"; fi
}
# Whose files are in every finished backup of a folder.
only_has() {
    got=$(doas find "$all/$2" -path '*/home/*' -name 'from-*' -printf '%f\n' | sort -u | tr '\n' ',')
    if [ "$got" = "$3," ]; then pass "$1"; else fail "$1" "it has: $got"; fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive, and two more computers with files of their own"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
doas mkdir -p "$drive" "$outside/fill"
doas cp "$BUNNY" "$outside/bunny"
# One loop device each, kept until the end: one that's used again for another
# disk can keep the UUID of the disk before it.
other_home() {
    disk=$outside/$1
    doas truncate -s 64M "$disk" && doas mkfs.ext4 -q "$disk" \
        && doas mount -o loop "$disk" "$outside/fill" \
        && echo "$1" | doas tee "$outside/fill/from-$1" >/dev/null \
        && doas umount "$outside/fill" && doas losetup -f --show "$disk"
}
second=$(other_home second)
third=$(other_home third)
doas udevadm settle
doas wipefs -qa /dev/vdb
if [ -n "$second" ] && [ -n "$third" ] && command -v rsync >/dev/null && doas mkfs.ext4 -q -F /dev/vdb \
    && doas mount /dev/vdb "$drive"; then
    pass "everything is ready"
else
    fail "everything is ready" "$(lsblk 2>&1)"
    finish
fi
mkdir -p "$mine"
echo first >"$mine/from-first"
name=$(sed -n 's/^hostname=//p' /etc/conf.d/hostname | tail -n 1 | tr -d "\"'")
[ -n "$name" ] || name=$(cat /proc/sys/kernel/hostname)

section "The first computer"
here
status_is "the backup works" 0
folders_are "its folder has the computer's name" "$name,"
refuse "nothing about another computer" "already has backups"
# As if its next backup was cut short.
doas mkdir -p "$all/$name/20260101-000000.unfinished/home"

section "A second one with the same name"
ANSWERS=n there "$second" "$name"
expect "it says the name is there already" "This drive already has backups for a computer called \"$name\""
expect "and which folder the new ones go in" "The new ones go in \"$name 2\"."
expect "and where its own goes" "$all/$name 2"
look "how it reads: $out"
folders_are "\"no\" makes no folder" "$name,"
there "$second" "$name" --yes
status_is "the backup works" 0
refuse "no panic" "panicked at"
folders_are "it got its own folder" "$name,$name 2,"
only_has "with only its own files" "$name 2" from-second
only_has "the first one's has only the first one's" "$name" from-first
count_is "the first one's backup is still there" "$name" 1
if [ -d "$all/$name/20260101-000000.unfinished" ]; then
    pass "the first one's cut-short backup too"
else
    fail "the first one's cut-short backup too" "the second computer removed it"
fi

section "Each goes on in its own"
there "$second" "$name"
status_is "the second one doesn't ask again" 0
count_is "it has two now" "$name 2" 2
here
status_is "the first one works" 0
count_is "it has two now" "$name" 2
folders_are "there's no other folder" "$name,$name 2,"
only_has "still only the first one's files" "$name" from-first

section "A new name for the computer"
there "$second" "new-name"
status_is "the backup works" 0
count_is "it goes on in the folder it had" "$name 2" 3
folders_are "there's no other folder" "$name,$name 2,"

section "The first one's folder is deleted"
doas rm -rf "${all:?}/$name"
there "$second" "$name"
status_is "the backup works" 0
count_is "the second one stays where it was" "$name 2" 4
there "$third" "$name" --yes
status_is "a third computer can back up" 0
only_has "it gets the free name" "$name" from-third

section "A folder that doesn't say whose it is"
doas rm "$all/$name 2/which-home.txt"
doas mv "$all/$name 2" "$all/new-name"
there "$second" "new-name"
status_is "the backup works" 0
count_is "the computer with that name goes on in it" "new-name" 5
if [ -s "$all/new-name/which-home.txt" ]; then pass "now it says so"; else
    fail "now it says so" "there's no which-home.txt"
fi

finish
