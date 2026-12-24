#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/grub-start.sh
# bunny install asks which licences and ready-made or compiled: dry runs,
# then one real install onto the runner's spare disk (/dev/vdb).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
# Shows how far a start that stops got (tests/vm/helpers/grub-start.sh).
. "$HOME/grub-start.sh"

# Like b, as root: a real install needs it (bunny install doesn't ask for
# doas itself). Sets out and code, which lib.sh's checks read.
broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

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
        ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt \
            --user tester --hostname installed --timezone UTC --keymap us \
            --licenses free --ssh --password-stdin
        status_is "the install finishes" 0
        expect "the answers are shown" "Software: free software only; ready-made programs."
        expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
        # lsblk as a normal user can't see filesystem types here: ask blkid as root
        doas udevadm settle 2>/dev/null || true
        root=$(for p in /dev/vdb?*; do [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = btrfs ] && { echo "$p"; break; }; done)
        doas mkdir -p /mnt/installed /mnt/installed-root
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
            # Let the runner log in to the installed system and check it
            # there: the test key goes into tester's home (on @home).
            if doas mount -o subvol=@home "$root" /mnt/installed; then
                uid=$(doas sh -c "mount -o ro,subvol=@ '$root' /mnt/installed-root 2>/dev/null; grep '^tester:' /mnt/installed-root/etc/passwd | cut -d: -f3,4; umount /mnt/installed-root" 2>/dev/null)
                doas mkdir -p /mnt/installed/tester/.ssh
                doas cp "$HOME/.ssh/authorized_keys" /mnt/installed/tester/.ssh/authorized_keys
                doas chown -R "${uid:-1000:1000}" /mnt/installed/tester/.ssh
                doas chmod 700 /mnt/installed/tester/.ssh
                doas chmod 600 /mnt/installed/tester/.ssh/authorized_keys
                doas umount /mnt/installed
                cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
grep -q 'Bunny Linux' /etc/os-release && ok "it says Bunny Linux (/etc/os-release)" || no "it says Bunny Linux" "$(head -2 /etc/os-release)"
bunny --version >/dev/null 2>&1 && ok "bunny is there ($(bunny --version))" || no "bunny is there"
case "$(uname -r)" in *gentoo*) ok "it runs Gentoo's kernel ($(uname -r))" ;; *) no "it runs Gentoo's kernel" "$(uname -r)" ;; esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
grep -q '^ACCEPT_LICENSE="-\* @FREE"' /etc/portage/make.conf && ok "only free software is accepted" || no "only free software is accepted"
out=$(bunny status 2>&1); echo "$out" | grep -q 'Last change' && ok "bunny status works" || no "bunny status works" "$(echo "$out" | tail -3)"
CHECK
                started_by_check >> "$HOME/boot-check.sh"
                # Test only: what the next start depends on, and the start
                # writing to the serial port. December 23 and 24 it never
                # answered, and the serial port showed only the firmware.
                efi=$(for p in /dev/vdb?*; do [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = vfat ] && { echo "$p"; break; }; done)
                if [ -n "$efi" ]; then
                    boot_entries_info "$efi"
                    grub_to_serial "$efi"
                else
                    look "No EFI partition (vfat) found on /dev/vdb, so the start only shows the firmware's lines"
                fi
                start_report "$root"
                pass "the installed system is ready to be started by the runner"
            fi
        else
            fail "the new system mounts" "no btrfs partition on /dev/vdb, or it didn't mount: $(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
        fi
    fi
fi
look "The runner starts the installed system after this test (its PASS/FAIL lines follow)"
finish
