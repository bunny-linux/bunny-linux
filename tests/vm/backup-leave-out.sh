#!/bin/sh
# needs: spare-disk
# `[backup] leave_out`: folders `bunny backup` doesn't copy (roadmap 19).
# The drive is too small for everything, so the first backup only fits
# because one big folder is left out. What's on the drive is looked at by
# hand, file by file, not read from what bunny says.
# failure case: a pattern, `..` or a path outside /home in the list stops the backup before anything is written; a misspelled folder is named, and everything that's really there is copied
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
toml=$HOME/backup-test.toml
other=/home/bunny-test-other
cleanup() {
    cd / || return
    doas umount -l "$drive" 2>/dev/null
    doas rm -rf "$other"
    rm -rf "$HOME/bt-big" "$HOME/bt-keep" "$HOME/bt one" "$toml"
}
trap cleanup EXIT

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
# $1: the list, as it's written in the config. The rest goes to bunny.
backup_without() {
    printf 'packages = []\n\n[backup]\ndrive = "%s"\nleave_out = [%s]\n' "$uuid" "$1" >"$toml"
    shift
    b backup --config "$toml" --yes "$@"
    one_line
}
# The newest backup's folder. Without one it's a path that isn't there, so the
# checks don't look at the files in /home instead.
newest() {
    found=$(find "$drive/Bunny backups" -mindepth 2 -maxdepth 2 -name '????????-??????' 2>/dev/null | sort | tail -n 1)
    echo "${found:-$drive/no backup}"
}
has() {
    if doas test -s "$2"; then pass "$1"; else fail "$1" "not there: $2"; fi
}
hasnt() {
    if doas test -e "$2"; then fail "$1" "it's there: $2"; else pass "$1"; fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A 1 GB drive, and 1.5 GB in one folder"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
if command -v rsync >/dev/null \
    && printf 'label: gpt\n,1G,L\n' | doas sfdisk --quiet --wipe always /dev/vdb >/dev/null 2>&1 \
    && doas udevadm settle && doas mkfs.ext4 -q -F -L bunny-small /dev/vdb1 \
    && doas udevadm trigger --settle /dev/vdb1 \
    && doas mkdir -p "$drive" && doas mount /dev/vdb1 "$drive"; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
uuid=$(doas blkid -s UUID -o value /dev/vdb1)
mkdir -p "$HOME/bt-big" "$HOME/bt-keep/bt-big" "$HOME/bt one"
head -c 1500M /dev/urandom >"$HOME/bt-big/film"
echo "the same name, deeper" >"$HOME/bt-keep/bt-big/notes.txt"
echo "a name with a space" >"$HOME/bt one/notes.txt"
# Somebody else's home folder, with folders of the same names.
doas mkdir -p "$other/bt-big" "$other/bt one"
echo "theirs" | doas tee "$other/bt-big/film" "$other/bt one/notes.txt" >/dev/null
# On the disk, so that measuring them sees their real size.
sync -f "$HOME"

section "failure case: a list that could mean something else"
# shellcheck disable=SC2088 # the config gets the ~ as it is
for wrong in '~/bt-*' '~/../bt-big' 'bt-big' '/etc' '~/'; do
    backup_without "\"$wrong\"" "$drive"
    failed_with_error "$wrong is refused"
    expect "it says which one" "\`leave_out\` in [backup] has \"$wrong\""
done
b check "$toml"
expect "bunny check says it too" "leave_out"
hasnt "nothing was written to the drive" "$drive/Bunny backups"

section "Without a list, it doesn't fit"
backup_without '' "$drive"
failed_with_error "1.5 GB don't fit on 1 GB"
expect "it says you can leave folders out" "leave_out"
hasnt "nothing was written to the drive" "$drive/Bunny backups"

section "With the big folder left out, it does"
backup_without "\"~/bt-big\", \"$HOME/bt one/\"" "$drive"
status_is "the backup works" 0
expect "it says what's left out" "Left out, as your config says: ~/bt-big, $HOME/bt one/"
refuse "nothing is misspelled" "check the spelling"
look "how it reads: $out"
first=$(newest)
has "there's a backup" "$first"
has "the rest is in the backup" "$first$HOME/bt-keep/bt-big/notes.txt"
hasnt "the big folder isn't" "$first$HOME/bt-big"
hasnt "~ is everybody's home folder: theirs isn't either" "$first$other/bt-big"
hasnt "the one named by its full path isn't" "$first$HOME/bt one"
has "but the same one in somebody else's home folder is" "$first$other/bt one/notes.txt"

section "failure case: a misspelled folder, and bunny mounts the drive"
doas umount "$drive"
sleep 1 # a backup's name is its time, to the second
backup_without '"~/bt-big", "~/bt-kepe"'
status_is "the backup works" 0
expect "it names the one that isn't there" "not on this computer (check the spelling): ~/bt-kepe"
expect "and still says what's left out" "Left out, as your config says: ~/bt-big "
doas mount /dev/vdb1 "$drive"
second=$(newest)
if [ "$second" = "$first" ]; then fail "there's a new backup" "only $first"; else pass "there's a new backup"; fi
has "what was meant is in the backup" "$second$HOME/bt-keep/bt-big/notes.txt"
has "what's off the list again is, too" "$second$HOME/bt one/notes.txt"
hasnt "the big folder still isn't" "$second$HOME/bt-big"

section "Left out from now on: the backups before it keep theirs"
sleep 1
backup_without '"~/bt-big", "~/bt-keep"' "$drive"
status_is "the backup works" 0
hasnt "the newest doesn't have it" "$(newest)$HOME/bt-keep"
has "the one before still does" "$second$HOME/bt-keep/bt-big/notes.txt"

section "Your files"
has "nothing was taken from /home" "$HOME/bt-big/film"
has "nor from what's left out now" "$HOME/bt-keep/bt-big/notes.txt"

finish
