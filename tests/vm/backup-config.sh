#!/bin/sh
# needs: spare-disk
# `bunny backup` takes your bunny config (/etc/bunny) along, next to /home,
# so a dead computer's programs and settings can come back too.
# failure case: the drive is too full for the config: it says "Not backed up", leaves nothing that looks like a backup, and the one before it is whole. Also: no /etc/bunny on this computer, and a backup from before bunny copied the config
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

drive=/mnt/bunny-test-drive
config=/etc/bunny
mine=$HOME/backup-test
# The test makes its own /etc/bunny; one that's there is put back.
aside=/etc/bunny.before-backup-test
cleanup() {
    cd / || return
    doas umount -l "$drive" 2>/dev/null
    doas rm -rf "$config"
    if doas test -e "$aside"; then doas mv "$aside" "$config"; fi
    rm -rf "$mine" "$HOME/backup-test.toml"
}

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
# A name for the next backup of its own: it's the time, to the second.
backup() {
    sleep 1
    b backup --config "$HOME/backup-test.toml" "$drive"
    one_line
}
folder() { find "$drive/Bunny backups" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | head -n 1; }
finished() { find "$(folder)" -mindepth 1 -maxdepth 1 -name '????????-??????' 2>/dev/null | sort; }
newest() { finished | tail -n 1; }
count_is() {
    n=$(finished | grep -c .)
    if [ "$n" = "$2" ]; then pass "$1"; else fail "$1" "$n finished backups, expected $2"; fi
}
same_config() {
    if said=$(doas diff -r --no-dereference "$config" "$2$config" 2>&1); then pass "$1"; else
        fail "$1" "$(printf '%s' "$said" | head -n 5)"
    fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi
trap cleanup EXIT

section "A small drive, and a config"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
printf 'label: gpt\n,2G,L\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
# -m 0: ext4 keeps no room aside for root, so "full" below is really full.
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F -m 0 -L bunny-ext4 /dev/vdb1; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
doas mkdir -p "$drive"
doas mount /dev/vdb1 "$drive"
mkdir -p "$mine"
echo "my notes" >"$mine/notes.txt"
# Names no drive, so the runs below don't depend on the config they copy.
echo 'packages = []' >"$HOME/backup-test.toml"
if doas test -e "$config"; then doas mv "$config" "$aside"; fi

section "A computer without a config in /etc"
ANSWERS='n' backup
refuse "the question doesn't name a config that isn't there" "your bunny config"
ANSWERS='y' backup
status_is "the backup works" 0
count_is "there's one backup" 1
if doas test -e "$(newest)/etc"; then fail "it has no etc folder" "$(doas ls -R "$(newest)/etc")"; else
    pass "it has no etc folder"
fi

section "The config goes along"
doas mkdir -p "$config/hosts" "$config/files"
printf 'packages = ["app-misc/tmux"]\n\n[files]\n"/etc/bunny-test.conf" = { source = "files/secret.conf", mode = "0600" }\n' \
    | doas tee "$config/bunny.toml" >/dev/null
echo 'packages = []' | doas tee "$config/hosts/laptop.toml" >/dev/null
echo 'only for root' | doas tee "$config/files/secret.conf" >/dev/null
doas chmod 600 "$config/files/secret.conf"
# The backup before this one has no config, like one from an older bunny.
backup
status_is "the backup works" 0
refuse "no panic" "panicked at"
refuse "nothing to warn about" "⚠"
count_is "there are two" 2
second=$(newest)
same_config "it has the whole config" "$second"
if [ "$(doas stat -c '%a %U' "$second$config/files/secret.conf")" = "600 root" ]; then
    pass "a file only root can read stays that way"
else
    fail "a file only root can read stays that way" "$(doas stat -c '%a %U' "$second$config/files/secret.conf" 2>&1)"
fi
if doas grep -q "my notes" "$second$mine/notes.txt"; then pass "and your files"; else
    fail "and your files" "$(doas ls -la "$second$mine" 2>&1)"
fi
b check "$second$config/bunny.toml"
status_is "bunny can read the config on the drive, as an install would" 0

section "Each backup has the config of that day"
echo 'packages = ["app-misc/tmux", "app-text/tree"]' | doas tee "$config/bunny.toml" >/dev/null
backup
status_is "the backup works" 0
third=$(newest)
same_config "the new one has the config as it is now" "$third"
if doas grep -q 'app-text/tree' "$second$config/bunny.toml"; then
    fail "the one before still has the older config" "it has the new line too"
else
    pass "the one before still has the older config"
fi
one=$(doas stat -c %i "$second$config/hosts/laptop.toml" 2>&1)
two=$(doas stat -c %i "$third$config/hosts/laptop.toml" 2>&1)
if [ "$one" = "$two" ]; then pass "a file that didn't change takes no room twice"; else
    fail "a file that didn't change takes no room twice" "inodes $one and $two"
fi

section "The drive is too full for the config"
doas head -c 200M /dev/urandom | doas tee "$config/files/big" >/dev/null
free=$(df --output=avail -m "$drive" | tail -n 1 | tr -d ' ')
doas fallocate -l "$((free - 100))M" "$drive/theirs"
backup
failed_with_error "the backup stops"
expect "it says why" "Not backed up: the drive is full."
refuse "it never says it worked" "✓ Backed up"
count_is "nothing new looks like a backup" 3
if [ -z "$(find "$(folder)" -maxdepth 1 -name '*.unfinished')" ]; then
    pass "what was copied is gone again"
else
    fail "what was copied is gone again" "$(ls "$(folder)")"
fi
if doas grep -q 'app-text/tree' "$third$config/bunny.toml" && doas grep -q "my notes" "$third$mine/notes.txt"; then
    pass "the one before it is whole"
else
    fail "the one before it is whole" "$(doas ls -lR "$third$config" 2>&1 | head -n 20)"
fi
doas rm "$drive/theirs" "$config/files/big"
backup
status_is "with room again, the same command works" 0
count_is "there are four" 4

section "How the first question reads"
doas rm -rf "$drive/Bunny backups"
ANSWERS='n' backup
expect "it names the config" "and /etc/bunny, your bunny config"
look "how it reads: $out"

finish
