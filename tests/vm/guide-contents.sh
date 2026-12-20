#!/bin/sh
# shellcheck disable=SC2154
# The Guide's table of contents (roadmap fix 27): pages merged, moved and
# split, and a new page "Back up your files and your config". bunny itself
# only changes one sentence (`bunny hardware` names the Guide page with the
# NVIDIA recipe). This runs the new backup page's commands as written, with
# a file standing in for the USB drive, and the existing-Gentoo steps that
# moved into "What to do first".
. "$HOME/lib.sh"

# ok "what" command...: PASS if the command works, FAIL with the command if not.
ok() {
    what=$1
    shift
    if "$@" >/dev/null 2>&1; then
        pass "$what"
    else
        fail "$what" "this failed: $*"
    fi
}

me=$(id -un)

section "bunny hardware still works and names no missing page"
b hardware
status_is "bunny hardware runs" 0
refuse "no panic" "panicked at"
refuse "it no longer names the old page" "Graphics cards and CPU features\" page"

section "What to do first: handing an existing Gentoo to bunny (steps 1 to 4)"
config
ok "step 1: bunny import wrote a config" test -f bunny.toml
b check bunny.toml
refuse "step 3: bunny check doesn't panic" "panicked at"
look "step 3, bunny check's last lines: $(printf '%s' "$out" | tail -n 3 | tr '\n' '|')"
b plan bunny.toml
status_is "step 4: bunny plan works" 0
look "step 4, the page promises 'already matches' right after import; plan's last lines: $(printf '%s' "$out" | tail -n 3 | tr '\n' '|')"

section "Back up your files and your config: a fake USB drive"
# The page backs up /etc/bunny; this plain-Gentoo VM has none, so put the
# config there.
ok "a config in /etc/bunny" doas mkdir -p /etc/bunny
ok "bunny.toml in /etc/bunny" doas cp "$HOME/bunny.toml" /etc/bunny/bunny.toml
# A file with a known owner, to check owners survive the copy and the restore.
mkdir -p "$HOME/Documents"
echo "a file worth keeping" >"$HOME/Documents/keep-me.txt"
# The "USB drive": a 512 MB file attached as a loop device.
ok "a 512 MB file for the fake drive" doas truncate -s 512M /var/tmp/fake-usb.img
dev=$(doas losetup --find --show /var/tmp/fake-usb.img 2>/dev/null)
if [ -n "$dev" ]; then
    pass "the fake drive is attached ($dev)"
else
    fail "a loop device for the fake drive" "losetup failed"
    finish
fi

section "Step 2: get the drive ready (the page's commands)"
if command -v rsync >/dev/null 2>&1; then
    pass "rsync is there on a fresh system"
else
    look "rsync isn't installed on this VM: the page's 'If rsync isn't there' step applies"
    ANSWERS='y' b add net-misc/rsync
    ok "rsync after bunny add net-misc/rsync" command -v rsync
fi
ok "doas du -sh /home" doas du -sh /home
ok "the page's lsblk command" lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS
ok "doas mkfs.ext4 -L backup" doas mkfs.ext4 -q -L backup "$dev"
# As your user, lsblk reads FSTYPE and LABEL from udev's records. A real
# USB drive gets them when it's plugged in and after mkfs; a loop device
# made here may never be looked at by udev, so the user's lsblk shows them
# empty (seen on the first run). As root, lsblk reads the drive itself,
# which is what this checks; the user's view is a LOOK.
doas udevadm settle >/dev/null 2>&1
look "lsblk as your user, on a loop device: '$(lsblk -no FSTYPE,LABEL "$dev" 2>/dev/null | tr -s ' ')' (empty is udev not having looked at it, not a problem on a real USB drive)"
fstype=$(doas lsblk -no FSTYPE "$dev" 2>/dev/null)
label=$(doas lsblk -no LABEL "$dev" 2>/dev/null)
[ -n "$fstype" ] || fstype=$(doas blkid -o value -s TYPE "$dev" 2>/dev/null)
[ -n "$label" ] || label=$(doas blkid -o value -s LABEL "$dev" 2>/dev/null)
case "$fstype $label" in
*ext4*backup*) pass "lsblk shows ext4 and backup, as the page says" ;;
*) fail "lsblk shows ext4 and backup, as the page says" "got: $fstype $label" ;;
esac

section "Step 3: copy, check, unmount (the page's commands)"
ok "doas mkdir -p /mnt/backup" doas mkdir -p /mnt/backup
ok "doas mount the drive" doas mount "$dev" /mnt/backup
ok "rsync /home to the drive" doas rsync -aH --info=progress2 /home/ /mnt/backup/home/
ok "rsync /etc/bunny to the drive" doas rsync -aH /etc/bunny/ /mnt/backup/etc-bunny/
ok "the copy is the same as the original (diff -r on ~/Documents)" doas diff -r "$HOME/Documents" "/mnt/backup/home/$me/Documents"
ok "bunny.toml is in the backup" test -f /mnt/backup/etc-bunny/bunny.toml
owner=$(stat -c %U "/mnt/backup/home/$me/Documents/keep-me.txt" 2>/dev/null)
if [ "$owner" = "$me" ]; then
    pass "the copy keeps the file's owner"
else
    fail "the copy keeps the file's owner" "owner is '$owner'"
fi
look "the page's size check, doas du -sh /home /mnt/backup/home: $(doas du -sh /home /mnt/backup/home 2>&1 | tr '\n' '|')"
ok "a second rsync (only what changed)" doas rsync -aH /home/ /mnt/backup/home/
ok "doas umount /mnt/backup" doas umount /mnt/backup

section "Step 4: putting it back (the page's commands)"
rm "$HOME/Documents/keep-me.txt"
ok "mount the drive again" doas mount "$dev" /mnt/backup
ok "rsync back to /home" doas rsync -aH --info=progress2 /mnt/backup/home/ /home/
ok "umount again" doas umount /mnt/backup
if [ "$(cat "$HOME/Documents/keep-me.txt" 2>/dev/null)" = "a file worth keeping" ]; then
    pass "the deleted file came back"
else
    fail "the deleted file came back" "it didn't"
fi
owner=$(stat -c %U "$HOME/Documents/keep-me.txt" 2>/dev/null)
if [ "$owner" = "$me" ]; then
    pass "the restored file is still yours"
else
    fail "the restored file is still yours" "owner is '$owner'"
fi

doas losetup -d "$dev"
doas rm -f /var/tmp/fake-usb.img

section "bunny still reads the config"
b status bunny.toml
status_is "bunny status works" 0
refuse "no panic" "panicked at"

finish
