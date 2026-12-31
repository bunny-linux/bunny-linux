#!/bin/sh
# needs: spare-disk
# `bunny disk` shows the drives in this computer (roadmap: after-alpha item
# 20, first step), read by the same code as the installer's list of disks.
# failure case: a drive that's in use is still refused by the installer, a locked or unreadable drive is never called new, and a failing lsblk stops both in plain words
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

SPARE=/dev/vdb
MNT=/mnt/bunny-disk-test
fake=$(mktemp -d)
cleanup() {
    doas umount "$MNT" 2>/dev/null
    rm -rf "$fake"
}
trap cleanup EXIT

# What bunny says about the spare drive: from its heading to the next one.
# (The heading has the device name because these runs use --devices.)
spare_drive() {
    b disk --devices
    status_is "bunny disk works ($1)" 0
    refuse "no panic ($1)" "panicked at"
    out=$(printf '%s\n' "$out" | awk -v dev="$SPARE)" '
        /^[^ ]/ { on = index($0, dev) > 0 }
        on { print }')
}

# The drive's first 64 MB, to see that looking doesn't write.
fingerprint() { doas head -c 64M "$SPARE" | sha256sum; }

# After the drive changed, wait until lsblk can see it.
settle() {
    doas partprobe "$SPARE" 2>/dev/null || doas blockdev --rereadpt "$SPARE" 2>/dev/null
    doas udevadm settle
}

if [ ! -b "$SPARE" ]; then
    fail "the test has its spare drive" "$SPARE isn't there"
    finish
fi

section "The computer's own drive, and a new one"
b disk
status_is "bunny disk works" 0
refuse "no panic" "panicked at"
expect "it counts the drives" "2 drives in this computer:"
expect "the system's drive has a plain name" "This computer  ("
expect "and says what it is" "runs from it."
expect "it says what's free" "░ Free"
expect "the new drive isn't called empty for sure" "Nothing on it that Linux recognises. It may be new."
expect "it says how to let it look closer" "doas bunny disk"
expect "it says nothing was changed" "This only looks: nothing was changed."
refuse "no device names unless asked" "/dev/"
look "how it reads: $(printf '%s' "$out" | tr '\n' '|')"
too_long=$(printf '%s\n' "$out" | LC_ALL=C.UTF-8 grep -E '^.{81,}$')
if [ -z "$too_long" ]; then
    pass "every line fits 80 columns"
else
    fail "every line fits 80 columns" "$too_long"
fi

section "A drive with files on it"
printf 'label: gpt\nsize=20G\n' | doas sfdisk --quiet "$SPARE" >/dev/null 2>&1
settle
doas mkfs.ext4 -q -F -L Games "${SPARE}1"
settle
# lsblk only repeats what udev noted, and on the test machine udev didn't
# note the new format (the first run, December 31). So first: whatever udev
# knows, bunny as root looks at the drive itself.
look "lsblk as your user, right after formatting: '$(lsblk -nro FSTYPE,LABEL "${SPARE}1")'; udev: '$(udevadm info -q property -n "${SPARE}1" 2>&1 | grep -E '^(ID_FS_TYPE|ID_FS_LABEL|USEC_INITIALIZED)=|not' | tr '\n' ' ')'; $(udevadm --version 2>&1 | head -n 1)"
before=$(fingerprint)
out=$(doas "$BUNNY" disk 2>&1)
code=$?
status_is "bunny disk works as root" 0
expect "as root it sees the format and the name, whatever udev noted" "Games  (virtual disk, 43 GB)"
if [ "$(fingerprint)" = "$before" ]; then
    pass "looking closer wrote nothing to the drive"
else
    fail "looking closer wrote nothing to the drive" "its first 64 MB changed"
fi

# Then what your user sees once udev has noted it, as on a drive that's
# plugged in with files on it.
doas udevadm trigger --settle --action=add "$SPARE" "${SPARE}1"
look "lsblk as your user, after asking udev to look: '$(lsblk -nro FSTYPE,LABEL "${SPARE}1")'"
spare_drive "not mounted"
expect "its name is the one on the drive" "Games  (virtual disk, 43 GB, $SPARE)"
expect "it says it can't tell how full it is" "Not mounted (opened) now, so bunny can't see how full it is."
expect "it shows the space nothing uses yet" "· Not set up yet"
expect "the device name when asked" "${SPARE}1, ext4"
if [ "$(fingerprint)" = "$before" ]; then
    pass "looking wrote nothing to the drive"
else
    fail "looking wrote nothing to the drive" "its first 64 MB changed"
fi

doas mkdir -p "$MNT"
doas mount "${SPARE}1" "$MNT"
doas dd if=/dev/zero of="$MNT/a-game" bs=1M count=2000 status=none
sync
spare_drive "mounted"
expect "it says where the files are" "In use: its files are at $MNT."
expect "and how much is used" "█ Games           2.1 GB used"

section "The installer reads the same drives, and refuses one in use"
b install --dry-run --yes --user you --hostname vm --no-encrypt --disk vdb
failed_with_error "it stops"
expect "and says why" "/dev/vdb can't be used: it's in use (mounted at $MNT)."
refuse "it never got to the erase preview" "This ERASES everything"
b install --dry-run --yes --user you --hostname vm --no-encrypt --disk vda
failed_with_error "it stops for the system's own drive too"
expect "because it's in use" "/dev/vda can't be used: it's in use"
doas umount "$MNT"
b install --list-disks
status_is "the installer's own list works" 0
expect "once it isn't mounted, the preview's list has what would be erased" "/dev/vdb1  21 GB  ext4 \\\"Games\\\""

section "A drive bunny can't read is never called new"
doas wipefs -aq "${SPARE}1" "$SPARE"
settle
if command -v cryptsetup >/dev/null 2>&1 || doas sh -c 'command -v cryptsetup' >/dev/null 2>&1; then
    printf 'only-a-test' | doas cryptsetup luksFormat -q --pbkdf pbkdf2 --pbkdf-force-iterations 1000 "$SPARE" -
    settle
    spare_drive "locked"
    expect "it says it's locked" "Locked: it opens with its password."
    refuse "and not that it may be new" "It may be new"
else
    look "NOT TESTED: a locked drive (no cryptsetup in this VM; bunny's unit tests cover it)"
fi

section "lsblk doesn't work"
printf '#!/bin/sh\necho "lsblk: broken on purpose" >&2\nexit 1\n' >"$fake/lsblk"
chmod +x "$fake/lsblk"
real_path=$PATH
PATH="$fake:$PATH"
b disk
failed_with_error "bunny disk says it failed"
expect "in plain words" "Couldn't see this computer's drives. Nothing was changed."
expect "with what to run" "run: lsblk"
b install --dry-run --yes --user you --hostname vm --no-encrypt --disk vdb
failed_with_error "the installer stops as well"
refuse "before any erase preview" "This ERASES everything"
PATH=$real_path

finish
