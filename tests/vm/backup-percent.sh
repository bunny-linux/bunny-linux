#!/bin/sh
# needs: spare-disk
# The first `bunny backup` to a drive shows how far along it is, as a
# percentage (roadmap 19). The files to copy include one with two names (a
# hard link) and one that's mostly empty, because those are easy to count
# wrong: the percentage would then stop halfway, or be done far too soon.
# failure case: Ctrl+C in the middle of the first backup: it says "Not backed up", nothing looks like a finished backup, and the same command works again
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
mine=$HOME/backup-test
cleanup() {
    cd / || return
    doas umount -l "$drive" 2>/dev/null
    rm -rf "$mine"
}
trap cleanup EXIT

# How many folders in this computer's folder on the drive have a name like $1.
count() { find "$drive/Bunny backups" -mindepth 2 -maxdepth 2 -name "$1" 2>/dev/null | grep -c .; }
count_is() {
    n=$(count "$2")
    if [ "$n" = "$3" ]; then pass "$1"; else fail "$1" "$n, expected $3"; fi
}

# A backup in a terminal, which is where the percentage shows. What the line
# showed goes to $shown, one state per line, in the order it was drawn.
# $1: what to do while it runs, with the terminal's keyboard on stdout.
on_a_terminal() {
    shown=$("$1" | timeout 900 script -qec "$BUNNY backup --yes $drive" /dev/null 2>&1 \
        | tr '\r' '\n' | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g')
    out=$(printf '%s' "$shown" | grep -v '[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏] ' | tr -s '\n ' '  ')
}
percents() { printf '%s\n' "$shown" | sed -n 's/.* ·  \([0-9]*\)%.*/\1/p'; }
# Waits for a backup that's being made, or for 60 seconds.
until_copying() {
    n=0
    while [ "$(count '*.unfinished')" = 0 ] && [ $n -lt 600 ]; do
        n=$((n + 1))
        sleep 0.1
    done
}
only_watch() {
    until_copying
    while [ "$(count '*.unfinished')" != 0 ]; do sleep 0.5; done
}
press_ctrl_c() {
    until_copying
    printf '\003'
    sleep 5
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "An empty ext4 drive, and files that are easy to count wrong"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
if printf 'label: gpt\n,12G,L\n' | doas sfdisk --quiet --wipe always /dev/vdb >/dev/null 2>&1 \
    && doas udevadm settle && doas mkfs.ext4 -q -F -L bunny-percent /dev/vdb1 \
    && doas mkdir -p "$drive" && doas mount /dev/vdb1 "$drive"; then
    pass "the drive is ready"
else
    fail "the drive is ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
mkdir -p "$mine"
head -c 2000M /dev/urandom >"$mine/film"
ln "$mine/film" "$mine/the same film"
truncate -s 20G "$mine/machine.img"
# On the disk, so that measuring them sees their real size.
sync -f "$mine"

section "Ctrl+C in the middle of the first backup"
on_a_terminal press_ctrl_c
expect "it says it's not backed up" "Not backed up:"
refuse "it never says it worked" "✓ Backed up"
refuse "no panic" "panicked at"
count_is "nothing looks like a finished backup" '????????-??????' 0
look "how it reads: $out"
on_a_terminal only_watch
expect "the same command works again" "✓ Backed up your files to:"
if [ -z "$(percents)" ]; then
    pass "no percentage for the rest of it: how much that is isn't known"
else
    fail "no percentage for the rest of it: how much that is isn't known" "$(percents | sort -nu | tr '\n' ' ')"
fi

section "The first backup, from start to end"
doas rm -rf "$drive/Bunny backups"
doas sync -f "$drive"
on_a_terminal only_watch
expect "it works" "✓ Backed up your files to:"
refuse "no panic" "panicked at"
seen=$(percents | uniq | tr '\n' ' ')
lowest=$(percents | sort -n | head -n 1)
highest=$(percents | sort -n | tail -n 1)
if [ "$(percents | sort -nu | grep -c .)" -ge 3 ]; then pass "the percentage moves"; else
    fail "the percentage moves" "it showed: ${seen:-none}"
fi
if [ "${lowest:-100}" -le 30 ]; then pass "it starts low"; else fail "it starts low" "it showed: $seen"; fi
if [ "${highest:-0}" -ge 80 ]; then pass "it gets near the end (not stuck halfway by the file with two names)"; else
    fail "it gets near the end (not stuck halfway by the file with two names)" "it showed: $seen"
fi
if [ "${highest:-100}" -lt 100 ]; then pass "it never says 100% while it's still going"; else
    fail "it never says 100% while it's still going" "it showed: $seen"
fi
look "the percentages it showed: $seen"

section "The next one, and one that isn't on a terminal"
on_a_terminal only_watch
expect "the second backup works" "✓ Backed up your files to:"
if [ -z "$(percents)" ]; then pass "without a percentage"; else fail "without a percentage" "$(percents | tr '\n' ' ')"; fi
doas rm -rf "$drive/Bunny backups"
b backup --yes "$drive"
status_is "a first one without a terminal works" 0
refuse "and prints plain lines, without a percentage" "%"

finish
