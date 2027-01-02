#!/bin/sh
# needs: spare-disk
# Backups by themselves ([backup] every): a switch sets up the bunny-backup
# service, which backs up when the last one is old enough and the drive is
# there. What a backup holds is backup-to-a-drive.sh's job.
# failure case: a drive with no backup yet is never written to without you; the drive is unplugged; it's full; the service is stopped halfway, as at a shutdown: nothing looks like a backup that isn't one, status says it, and the drive isn't left mounted
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

SERVICE=bunny-backup
log=/var/log/bunny/backup.log
note=/var/log/bunny/last-backup
by_hand=/mnt/bunny-test-drive
own=/run/bunny-backup/drive
mine=$HOME/backup-test
toml=$HOME/bunny.toml
cleanup() {
    cd / || return
    doas rc-service $SERVICE stop >/dev/null 2>&1
    doas umount -l "$own" 2>/dev/null
    doas umount -l "$by_hand" 2>/dev/null
    rm -rf "$mine"
}
trap cleanup EXIT

# Waits up to $1 seconds until the rest, a command, works.
wait_for() {
    left=$1
    shift
    until "$@"; do
        [ "$left" -gt 0 ] || return 1
        left=$((left - 1))
        sleep 1
    done
}
log_has() { doas grep -qF -- "$1" "$log" 2>/dev/null; }
# bunny breaks its lines to fit the window: checks read them as one line.
backup_line() {
    b status "$toml"
    refuse "no panic" "panicked at"
    out=$(printf '%s\n' "$out" | awk '/^(✓|⚠|✗|·) / { on = /^[^ ]+ Backup / } /^$/ { on = 0 } on' | tr -s '\n ' '  ')
}
# Plays a last backup of 2 hours ago, and has the service look at once.
two_hours_later() {
    date -u -d "2 hours ago" +%Y%m%d-%H%M%S | doas tee "$note" >/dev/null
    doas rc-service $SERVICE restart >/dev/null 2>&1
}
new_backup() { [ "$(cat "$note" 2>/dev/null)" != "$old" ]; }
not_left_mounted() {
    if wait_for 30 sh -c "! findmnt -n --mountpoint $own >/dev/null"; then pass "$1"; else
        fail "$1" "still at $own"
    fi
}
# The backups on the drive, looked at by hand.
count_is() {
    doas mount -o ro LABEL=bunny-ext4 "$by_hand"
    n=$(find "$by_hand" -mindepth 3 -maxdepth 3 -path '*/Bunny backups/*' -name '????????-??????' 2>/dev/null | grep -c .)
    half=$(find "$by_hand" -mindepth 3 -maxdepth 3 -name '*.unfinished' 2>/dev/null | grep -c .)
    doas umount "$by_hand"
    if [ "$n" = "$2" ]; then pass "$1"; else fail "$1" "$n finished backups, expected $2"; fi
}

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was tested: run it with tools/test-prs.sh"
    finish
fi

section "A drive, and this build where the service looks for it"
command -v rsync >/dev/null || doas emerge --quiet --getbinpkg net-misc/rsync >/dev/null 2>&1
printf 'label: gpt\n,8G,L\n' | doas sfdisk --quiet /dev/vdb >/dev/null 2>&1
doas udevadm settle
# -m 0: no room kept for root, or the full drive below wouldn't be full.
if command -v rsync >/dev/null && doas mkfs.ext4 -q -F -m 0 -L bunny-ext4 /dev/vdb1; then
    pass "rsync and the drive are ready"
else
    fail "rsync and the drive are ready" "$(lsblk /dev/vdb 2>&1)"
    finish
fi
doas udevadm trigger --settle /dev/vdb1
uuid=$(doas blkid -s UUID -o value /dev/vdb1)
doas mkdir -p "$by_hand"
mkdir -p "$mine"
echo "the first version" >"$mine/notes.txt"
if [ -x /usr/bin/bunny ]; then
    look "/usr/bin/bunny exists, so the service runs that one, not this build"
fi
doas install -m 755 "$HOME/bunny" /usr/local/bin/bunny
# Made after rsync was installed, so the switch doesn't remove it.
rm -f "$toml"
config

section "Turning it on"
config_add backup 'every = "hour"'
b check "$toml"
expect "without a drive, bunny check says so" "there's no \`drive\` to back up to"
config_add backup "drive = \"$uuid\""
b check "$toml"
status_is "with one, the config is fine" 0
b plan "$toml"
expect "the plan names the service" "+ the $SERVICE service"
b diff "$toml"
expect "bunny diff lists it" "the $SERVICE service"
ANSWERS='y' b switch "$toml"
status_is "bunny switch works" 0
expect "it says how often" "Your files are backed up every hour"
if doas rc-service $SERVICE status 2>&1 | grep -q started; then pass "the service is running"; else
    fail "the service is running" "$(doas rc-service $SERVICE status 2>&1 | tail -n 3)"
fi
if [ -L /etc/runlevels/default/$SERVICE ]; then pass "it starts with the computer"; else
    fail "it starts with the computer" "$(ls /etc/runlevels/default | tr '\n' ' ')"
fi
nice=$(ps -eo ni,args | awk '/bunny backup --keep-going/ && !/awk|supervise/ { print $1; exit }')
if [ "$nice" = 19 ]; then pass "everything else goes first (nice 19)"; else
    fail "everything else goes first (nice 19)" "it's '$nice'"
fi
b plan "$toml"
refuse "the next plan has nothing more to do for it" "$SERVICE"

section "The first backup to a drive is never made without you"
if wait_for 130 log_has "the first one is yours to start"; then pass "the log says so"; else
    fail "the log says so" "$(doas tail -n 5 "$log" 2>&1)"
fi
not_left_mounted "the drive isn't left mounted"
count_is "there's no backup" 0
if doas mount -o ro LABEL=bunny-ext4 "$by_hand"; then
    if [ -e "$by_hand/Bunny backups" ]; then
        fail "nothing was written to the drive" "there's a Bunny backups folder"
    else
        pass "nothing was written to the drive"
    fi
    doas umount "$by_hand"
fi
backup_line
expect "status says it's not backed up" "⚠ Backup not backed up yet, but the last try didn't work"
expect "and where to look" "tail $log"
b backup --config "$toml" --yes
status_is "by hand, it works" 0
backup_line
expect "then status is fine" "✓ Backup backed up "

section "Then it goes by itself"
old=$(cat "$note")
doas rc-service $SERVICE restart >/dev/null 2>&1
sleep 70
if new_backup; then fail "not before the hour is over" "a backup came already"; else
    pass "not before the hour is over"
fi
echo "the second version" >"$mine/notes.txt"
two_hours_later
old=$(cat "$note")
if wait_for 120 new_backup; then pass "after an hour there's a new one"; else
    fail "after an hour there's a new one" "$(doas tail -n 5 "$log" 2>&1)"
fi
not_left_mounted "the drive isn't left mounted"
count_is "there are two" 2
backup_line
expect "status says so" "✓ Backup backed up "

section "The drive is unplugged, then plugged in"
device=$(readlink -f /sys/block/vdb | sed 's|/virtio[0-9].*||')
if [ -e "$device/remove" ]; then
    lines=$(doas cat "$log" | wc -l)
    echo 1 | doas tee "$device/remove" >/dev/null
    wait_for 10 test ! -e "/dev/disk/by-uuid/$uuid"
    two_hours_later
    old=$(cat "$note")
    sleep 5
    if [ "$(doas cat "$log" | wc -l)" = "$lines" ]; then pass "without it, nothing goes in the log"; else
        fail "without it, nothing goes in the log" "$(doas tail -n 3 "$log")"
    fi
    backup_line
    expect "status shows no problem" "✓ Backup backed up 2 hours ago"
    echo 1 | doas tee /sys/bus/pci/rescan >/dev/null
    if wait_for 150 new_backup; then pass "plugged in again, it backs up by itself"; else
        fail "plugged in again, it backs up by itself" "$(doas tail -n 5 "$log" 2>&1)"
    fi
    not_left_mounted "the drive isn't left mounted"
    count_is "there are three" 3
else
    fail "the disk can be taken out of the VM" "no $device/remove"
    finish
fi

section "The drive is full"
doas mount LABEL=bunny-ext4 "$by_hand"
free=$(df --output=avail -k "$by_hand" | tail -n 1)
# Leave 20 MB, then there's a new file of 100 MB to back up.
doas fallocate -l "$((free - 20480))K" "$by_hand/filler"
doas umount "$by_hand"
head -c 100M /dev/urandom >"$mine/big"
two_hours_later
if wait_for 120 log_has "the drive is full"; then pass "the log says so"; else
    fail "the log says so" "$(doas tail -n 5 "$log" 2>&1)"
fi
not_left_mounted "the drive isn't left mounted"
backup_line
expect "status warns at once" "⚠ Backup backed up 2 hours ago, but the last try didn't work"
look "how it reads: $out"
count_is "there are still three" 3
doas mount LABEL=bunny-ext4 "$by_hand"
doas rm "$by_hand/filler"
doas umount "$by_hand"

section "Stopped halfway, as at a shutdown"
head -c 1500M /dev/zero | tr '\0' x >"$mine/zz-big"
copying() { doas sh -c "ls -A '$own/Bunny backups'/*/*.unfinished'$mine' 2>/dev/null" | grep -q zz-big; }
two_hours_later
n=0
until copying || [ $n -gt 600 ]; do
    n=$((n + 1))
    sleep 0.1
done
if [ $n -le 600 ]; then pass "the copying was seen"; else fail "the copying was seen" "not in a minute"; fi
doas rc-service $SERVICE stop >/dev/null 2>&1
if pgrep -x rsync >/dev/null; then fail "nothing goes on copying" "rsync still runs"; else
    pass "nothing goes on copying"
fi
not_left_mounted "the drive isn't left mounted"
if log_has "stopped halfway"; then pass "the log says so"; else
    fail "the log says so" "$(doas tail -n 5 "$log" 2>&1)"
fi
count_is "it isn't counted as a backup" 3
if [ "$half" = 1 ]; then pass "what was copied is kept to go on from"; else
    fail "what was copied is kept to go on from" "$half unfinished backups"
fi
old=$(cat "$note")
doas rc-service $SERVICE start >/dev/null 2>&1
if wait_for 300 new_backup; then pass "the next start finishes it"; else
    fail "the next start finishes it" "$(doas tail -n 5 "$log" 2>&1)"
fi
not_left_mounted "the drive isn't left mounted"
count_is "there are four" 4
if [ "$half" = 0 ]; then pass "and nothing unfinished"; else
    fail "and nothing unfinished" "$half unfinished backups"
fi
look "the whole log: $(doas cat "$log" | tr '\n' '|')"

section "Turning it off"
sed -i '/^every = "hour"$/d' "$toml"
b plan "$toml"
expect "the plan says the service goes" "- the $SERVICE service"
ANSWERS='y' b switch "$toml"
status_is "bunny switch works" 0
expect "it says the backups stay" "The ones on your drive stay"
if [ -e /etc/init.d/$SERVICE ] || pgrep -f 'bunny backup --keep-going' >/dev/null; then
    fail "the service is gone" "its file or its program is still there"
else
    pass "the service is gone"
fi
count_is "the backups are still there" 4

finish
