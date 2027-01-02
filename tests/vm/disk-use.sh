#!/bin/sh
# needs: spare-disk
# `bunny disk --use`: open a drive that has files on it already, and keep it
# open from then on (roadmap: after-alpha item 20, its second step). The
# spare disk gets one partition of each format bunny says it can open.
# failure case: a "no", a wrong name, the system's own drive, a drive whose files can't be read and a locked one change nothing; a mount that fails leaves no folder behind; the line for fstab never stops the start, also when its drive is gone (the runner really restarts the VM)
# shellcheck disable=SC2154 # $out and $code are lib.sh's
. "$HOME/lib.sh"

SPARE=${SPARE:-/dev/vdb}
P=${PART:-$SPARE}
PHASE="${PHASE:-1}"

# bunny breaks its lines to fit the window: checks read them as one line.
one_line() { out=$(printf '%s' "$out" | tr -s '\n ' '  '); }
use() { b disk --use "$@"; }
is_open() { findmnt -n --mountpoint "$1" >/dev/null 2>&1; }
opened() { if is_open "$2"; then pass "$1"; else fail "$1" "nothing is mounted at $2"; show; fi; }
not_opened() { if is_open "$2"; then fail "$1" "it's mounted at $2"; else pass "$1"; fi; }
no_folder() { if [ -e "$2" ]; then fail "$1" "$2 is there"; else pass "$1"; fi; }
still_there() {
    found=$(cat "$2" 2>&1)
    if [ "$found" = "was here first" ]; then pass "$1"; else fail "$1" "$2: $found"; fi
}

if [ "$PHASE" = 2 ]; then
    section "After a real restart, with the lines in /etc/fstab"
    if [ "$(cat /proc/sys/kernel/random/boot_id)" != "${BOOT_BEFORE:-}" ]; then
        pass "it's a new start, and a drive that's gone didn't stop it"
    else
        fail "it's a new start" "the same start as before"
    fi
    opened "the Linux drive opened by itself" /mnt/my-games
    still_there "with its files" /mnt/my-games/theirs.txt
    opened "the Windows drive too" /mnt/shared
    if echo "after the restart" >/mnt/shared/mine.txt; then
        pass "and you can still write on it"
    else
        fail "and you can still write on it" "$(findmnt -n /mnt/shared)"
    fi
    not_opened "the drive that's gone isn't" /mnt/gone
    b disk
    expect "bunny disk shows the drive's folder" "/mnt/my-games"
    finish
fi

if [ ! -b "$SPARE" ]; then
    fail "the test has its spare drive" "$SPARE isn't there"
    finish
fi

section "A new drive has nothing to open"
use --yes
one_line
failed_with_error "it stops"
expect "it says there's none" "There's no drive to open. Nothing was changed."
expect "and why not this one" "Linux recognises nothing on it. It may be new"
b disk
refuse "bunny disk doesn't offer it" "bunny disk --use"

section "One partition of each format"
# Only to make the formats: opening them needs just the kernel.
need() {
    doas sh -c "command -v $1" >/dev/null 2>&1 \
        || doas emerge --quiet --getbinpkg "$2" >/dev/null 2>&1
}
need mkfs.xfs sys-fs/xfsprogs
need mkfs.exfat sys-fs/exfatprogs
need mkfs.ntfs sys-fs/ntfs3g
printf 'label: gpt\n,5G,L\n,5G,L\n,5G,L\n,5G,L\n,5G,L\n,5G,L\n,1G,U\n,1G,L\n' \
    | doas sfdisk --quiet "$SPARE" >/dev/null 2>&1
doas partprobe "$SPARE" 2>/dev/null
doas udevadm settle
make() {
    format=$1; shift
    if said=$(doas "$@" 2>&1); then pass "the test made its $format partition"; else
        fail "the test made its $format partition" "$(printf '%s' "$said" | tail -n 3)"
    fi
}
make ext4 mkfs.ext4 -q -F -L "My Games" "${P}1"
make btrfs mkfs.btrfs -q -f -L films "${P}2"
make XFS mkfs.xfs -q -f -L music "${P}3"
make exFAT mkfs.exfat -L Shared "${P}4"
make FAT mkfs.vfat -F 32 -n STICK "${P}5"
make NTFS mkfs.ntfs --quick --label Windows "${P}6"
make start-up mkfs.vfat -F 32 -n ESP "${P}7"
doas udevadm settle

section "A no, and wrong answers, change nothing"
ANSWERS='n' use "my games"
status_is "a no is fine" 0
expect "it shows which drive" "My Games  (5.4 GB, virtual disk"
expect "and where its files will be" "Its files will be in /mnt/my-games"
expect "and that it keeps what's on it" "Nothing on it is erased."
expect "a no changes nothing" "Nothing was changed."
no_folder "no folder was made" /mnt/my-games
use nonsense
failed_with_error "a name that isn't there is refused"
expect "it says how to see the names" "bunny disk --devices"
use "${P}7"
one_line
failed_with_error "a start-up partition is refused"
expect "it says why" "it holds a computer's start-up files, not yours."
own=$(findmnt -nvo SOURCE /)
case "$own" in
    /dev/vda*)
        use "$own"
        one_line
        failed_with_error "the system's own drive is refused"
        expect "it says why" "it's on the drive your system runs from"
        ;;
    *) look "NOT TESTED: the system's own drive, because / is on $own here" ;;
esac
use --yes
failed_with_error "--yes never guesses between several"
expect "it lists them" "${P}1)"
ANSWERS='x
99' use
expect "it asks which one" "Which one? (1–6):"
expect "a wrong answer is asked again" "Type a number from the list."
refuse "no panic" "panicked at"
if findmnt -rno SOURCE | grep -q "^$SPARE"; then
    fail "after all that, nothing is open" "$(findmnt -rno SOURCE,TARGET | grep "^$SPARE")"
else
    pass "after all that, nothing is open"
fi

section "Each format opens, by choosing it from the list"
# The list follows the disk: number 1 is the first partition.
number=0
for folder in my-games films music shared stick windows; do
    number=$((number + 1))
    at=/mnt/$folder
    ANSWERS="$number
y" use
    status_is "$folder: it works" 0
    refuse "$folder: no panic" "panicked at"
    opened "$folder: it's open" "$at"
    [ "$number" = 1 ] && look "how it reads: $(printf '%s' "$out" | tr '\n' '|')"
    options=$(findmnt -no FSTYPE,OPTIONS "$at")
    case "$options" in
        *nosuid*nodev*) pass "$folder: programs on it get no extra rights" ;;
        *) fail "$folder: programs on it get no extra rights" "$options" ;;
    esac
    case "$folder" in
        shared | stick | windows)
            # Letters like é go wrong on these without the right option.
            if echo "was here first" >"$at/été.txt" && mv "$at/été.txt" "$at/theirs.txt"; then
                pass "$folder: you can write on it, without doas"
            else
                fail "$folder: you can write on it, without doas" "$options"
            fi
            echo "was here first" >"$at/né à Noël.txt"
            # The name as the folder lists it, not as it was asked for.
            set -- "$at"/n*.txt
            if [ "$1" = "$at/né à Noël.txt" ] && [ -e "$1" ]; then
                pass "$folder: letters like é stay right in names"
            else
                fail "$folder: letters like é stay right in names" "$(ls "$at")"
            fi
            ;;
        *)
            expect "$folder: it says the top folder isn't yours" "chown $(id -un): $at"
            echo "was here first" | doas tee "$at/theirs.txt" >/dev/null
            ;;
    esac
    doas umount "$at" || fail "$folder: it closes again" "it is still in use"
done

section "Again, by its name, on a folder that's there"
use "my games" --yes
opened "the empty folder from before is used again" /mnt/my-games
still_there "the files are still there" /mnt/my-games/theirs.txt
doas sh -c "chown $(id -un): /mnt/my-games"
if touch /mnt/my-games/yours; then pass "the chown line it showed works"; else
    fail "the chown line it showed works" "$(ls -ld /mnt/my-games)"
fi
use "my games" --yes
one_line
failed_with_error "opening it twice is refused"
expect "it says where it is" "it's open already. Its files are at /mnt/my-games"
doas umount /mnt/my-games
doas touch /mnt/my-games/something
use "my games" --yes
opened "a folder with something in it is left alone" /mnt/my-games-2
doas umount /mnt/my-games-2
doas rm /mnt/my-games/something

section "A drive that can't be read"
real_path=$PATH
fake=$(mktemp -d)
cat >"$fake/mount" <<'EOF'
#!/bin/sh
echo "mount: cannot read superblock" >&2
exit 32
EOF
chmod +x "$fake/mount"
doas rmdir /mnt/films
# env: doas starts programs with a PATH of its own.
out=$(doas env PATH="$fake:$PATH" "$BUNNY" disk --use films --yes 2>&1)
code=$?
PATH=$real_path
failed_with_error "it says it failed"
one_line
expect "in plain words" "Couldn't open films. Nothing on it was erased."
expect "with what to do" "Unplug it, plug it back in"
expect "and what mount said" "cannot read superblock"
refuse "it never says it's open" "films is open"
no_folder "the folder it made is gone again" /mnt/films

section "A locked drive"
if doas sh -c 'command -v cryptsetup' >/dev/null 2>&1; then
    printf 'only-a-test' | doas cryptsetup luksFormat -q --label vault --pbkdf pbkdf2 \
        --pbkdf-force-iterations 1000 "${P}8" -
    doas udevadm settle
    use "${P}8" --yes
    one_line
    failed_with_error "it's refused"
    expect "it says it's locked" "it's locked (encrypted)"
else
    look "NOT TESTED: a locked drive (no cryptsetup in this VM; bunny's unit tests cover it)"
fi

section "The line it shows opens the drive at every start"
doas cp /etc/fstab /etc/fstab.before
# The line, as it's shown: the only one that starts with four spaces and UUID=.
keep() {
    use "$1" --yes
    line=$(printf '%s\n' "$out" | sed -n 's/^    \(UUID=.*\)$/\1/p')
    if [ -n "$line" ]; then
        pass "$1: it shows the line"
        printf '%s\n' "$line" | doas tee -a /etc/fstab >/dev/null
    else
        fail "$1: it shows the line" "no line with UUID="
        show
    fi
    doas umount "$2"
}
printf '\n' | doas tee -a /etc/fstab >/dev/null
keep "my games" /mnt/my-games
keep shared /mnt/shared
# A drive that isn't plugged in any more.
doas mkdir -p /mnt/gone
echo "UUID=00000000-1111-2222-3333-444444444444  /mnt/gone  ext4  nosuid,nodev,nofail  0 0" \
    | doas tee -a /etc/fstab >/dev/null
if said=$(doas mount -a 2>&1); then pass "Linux accepts the lines"; else
    fail "Linux accepts the lines" "$said"
fi
opened "and opens the drive" /mnt/my-games
doas umount /mnt/my-games
use "my games" --yes
opened "a drive that has its line opens where that says" /mnt/my-games
expect "and bunny knows it's there already" "It has a line in /etc/fstab already"
doas umount /mnt/my-games
# The same drive, the other ways fstab can name it.
doas cp /etc/fstab /etc/fstab.lines
doas mkdir -p /mnt/other-name
part=$(doas blkid -p -s PART_ENTRY_UUID -o value "${P}1")
for name in 'LABEL=My\040Games' "PARTUUID=$part"; do
    printf '%s  /mnt/other-name  ext4  nosuid,nodev,nofail  0 0\n' "$name" \
        | doas tee /etc/fstab >/dev/null
    use "my games" --yes
    opened "a line with $name is recognised" /mnt/other-name
    refuse "and no second line is shown" "add this line"
    doas umount /mnt/other-name
done
doas cp /etc/fstab.lines /etc/fstab

if [ -e "$HOME/.bunny-runner-cuts-power" ]; then
    sync
    {
        # shellcheck disable=SC2016 # $HOME is for the script, not now
        printf 'BOOT_BEFORE=%s PHASE=2 exec sh "$HOME/disk-use.sh"\n' \
            "$(cat /proc/sys/kernel/random/boot_id)"
    } >"$HOME/after-power-cut.sh"
    sync
    look "The runner restarts the VM now (by cutting its power): the checks after that follow"
else
    look "NOT TESTED: a real restart (this runner can't do one)"
fi
finish
