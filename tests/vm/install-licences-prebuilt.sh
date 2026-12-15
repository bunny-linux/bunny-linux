#!/bin/sh
# needs: spare-disk
# bunny install asks which licences and ready-made or compiled: dry runs,
# then one real install onto the runner's spare disk (/dev/vdb).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The VM's only disk holds the running system, so bunny rightly refuses it
# ("it's in use"). The dry runs below use a made-up spare disk instead,
# through bunny install's hidden --lsblk option (lsblk --json output read
# from a file). It's a dry run: nothing touches a disk.
disks="$HOME/spare-disk.json"
cat > "$disks" <<'JSON'
{"blockdevices":[{"name":"vdz","path":"/dev/vdz","size":64424509440,"type":"disk","model":"Spare test disk","tran":"virtio","rm":false,"ro":false,"mountpoints":[null],"fstype":null,"label":null}]}
JSON
spare="--lsblk $disks --disk vdz"

section "The running system's disk is refused"
real=$(lsblk -dno NAME,TYPE | awk '$2 == "disk" && $1 !~ /^zram/ {print $1; exit}')
b install --dry-run --disk "$real" --yes --user you --hostname vm
expect "it says why" "can't be used: it's in use"

section "Given as options"
# shellcheck disable=SC2086 # $spare is several words on purpose
b install --dry-run $spare --yes --user you --hostname vm --licenses all --compile-all
expect "both answers are shown" "Software: every licence; everything compiled on this computer."
refuse "no panic" "panicked at"

section "--yes takes the recommended answers"
# shellcheck disable=SC2086
b install --dry-run $spare --yes --user you --hostname vm
expect "free software and firmware, ready-made" "Software: free software and firmware; ready-made programs."
expect "the dry run finishes" "Dry run finished. Nothing was changed."

section "Asked when not given"
# shellcheck disable=SC2086
ANSWERS=$(printf '1\n2') b install --dry-run $spare --recommended --user you --hostname vm --timezone UTC --keymap us
expect "the licence question is asked" "Which software may be installed?"
expect "the programs question is asked" "How should programs be installed?"
expect "the answers are used" "Software: free software only; everything compiled on this computer."

section "A wrong value"
# shellcheck disable=SC2086
b install --dry-run $spare --yes --user you --hostname vm --licenses nonsense
expect "it lists the choices" "possible values: free, firmware, all"

section "A real install onto the spare disk: free software only"
# The runner gives this test an empty second disk (# needs: spare-disk).
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
else
    missing=""
    for t in btrfs mkfs.btrfs mkfs.vfat sfdisk wipefs wget tar chroot udevadm; do
        command -v "$t" >/dev/null 2>&1 || missing="$missing $t"
    done
    if [ -n "$missing" ]; then
        fail "the VM has what an install needs" "missing:$missing"
    else
        ANSWERS='bunny-test-pw-1' b install --disk /dev/vdb --yes --no-encrypt \
            --user tester --hostname installed --timezone UTC --keymap us \
            --licenses free --password-stdin
        status_is "the install finishes" 0
        expect "the answers are shown" "Software: free software only; ready-made programs."
        expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
        root=$(lsblk -lnpo NAME,FSTYPE /dev/vdb | awk '$2 == "btrfs" {print $1; exit}')
        doas mkdir -p /mnt/installed
        if [ -n "$root" ] && doas mount -o ro,subvol=@ "$root" /mnt/installed; then
            pass "the new system mounts ($root)"
            mc=$(doas cat /mnt/installed/etc/portage/make.conf)
            case "$mc" in *'ACCEPT_LICENSE="-* @FREE"'*) pass "make.conf accepts free software only" ;;
                *) fail "make.conf accepts free software only" "$(printf '%s' "$mc" | grep ACCEPT_LICENSE)" ;; esac
            case "$mc" in *getbinpkg*) pass "make.conf downloads ready-made packages" ;;
                *) fail "make.conf downloads ready-made packages" "no getbinpkg" ;; esac
            cfg=$(doas cat /mnt/installed/etc/bunny/bunny.toml)
            case "$cfg" in *'licenses = ["@FREE"]'*) pass "bunny.toml records the licences" ;;
                *) fail "bunny.toml records the licences" "$(printf '%s' "$cfg" | grep -n licen)" ;; esac
            if doas sh -c 'ls -d /mnt/installed/var/db/pkg/sys-kernel/gentoo-kernel-bin-*' >/dev/null 2>&1; then
                pass "the ready-made kernel is installed"
            else
                fail "the ready-made kernel is installed" "$(doas ls /mnt/installed/var/db/pkg/sys-kernel/ 2>&1)"
            fi
            if doas sh -c 'ls -d /mnt/installed/var/db/pkg/sys-kernel/linux-firmware-*' >/dev/null 2>&1; then
                fail "linux-firmware is left out (not free software)" "it's installed"
            else
                pass "linux-firmware is left out (not free software)"
            fi
            doas umount /mnt/installed
        else
            fail "the new system mounts" "no btrfs partition on /dev/vdb, or it didn't mount: $(lsblk -lnpo NAME,FSTYPE /dev/vdb | tr '\n' ' ')"
        fi
    fi
fi
look "Starting the installed system is still a manual step (the PR's manual steps)"
finish
