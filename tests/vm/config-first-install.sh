#!/bin/sh
# needs: spare-disk
# Config first, then install: dry runs, then a real install from a config
# onto the runner's spare disk (/dev/vdb).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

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
# ("it's in use"). The dry run below uses a made-up spare disk instead,
# through bunny install's hidden --lsblk option (lsblk --json output read
# from a file). It's a dry run: nothing touches a disk.
disks="$HOME/spare-disk.json"
cat > "$disks" <<'JSON'
{"blockdevices":[{"name":"vdz","path":"/dev/vdz","size":64424509440,"type":"disk","model":"Spare test disk","tran":"virtio","rm":false,"ro":false,"mountpoints":[null],"fstype":null,"label":null}]}
JSON
rm -f "$HOME/new.toml"
# An editor that closes straight away, so nothing waits for a person.
export EDITOR=true

section "Writing a config first"
b install --new-config new.toml --user you --hostname vm --licenses free --compile-all
status_is "it works without root" 0
expect "it says it wrote the file" "Wrote new.toml"
expect "it checked it after the editor" "The config looks good."
expect "it says what to run next" "bunny install --config new.toml"
grep -q '^licenses = \["@FREE"\]' new.toml && pass "the licence answer is in the file" || fail "the licence answer is in the file"
grep -q '^features = \["binpkg-request-signature"\]' new.toml && pass "compiling everything is in the file" || fail "compiling everything is in the file"

section "It never writes over a file"
cp new.toml before.toml
b install --new-config new.toml --user you --hostname vm
expect "it refuses" "already exists"
cmp -s new.toml before.toml && pass "the file is unchanged" || fail "the file is unchanged"

section "The install follows it"
b install --dry-run --lsblk "$disks" --disk vdz --yes --user you --hostname vm --config new.toml
expect "it reads it from the start" "From your config: everything compiled on this computer; licences -* @FREE"
refuse "no panic" "panicked at"
expect "the dry run finishes" "Dry run finished. Nothing was changed."

section "A real install from a config, onto the spare disk"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
else
    rm -f real.toml
    # Answer 1 to "How should programs be installed?" (ready-made).
    ANSWERS='1' b install --new-config real.toml --user tester --hostname fromconfig --licenses firmware
    status_is "the config is written" 0
    # Something of our own in it, to find on the installed system.
    printf '\n# made-by-the-vm-test\n' >> real.toml
    ANSWERS='bunny-test-pw-1' broot install --config real.toml --disk /dev/vdb --yes --no-encrypt \
        --user tester --hostname fromconfig --timezone UTC --keymap us --password-stdin
    status_is "the install finishes" 0
    expect "it follows the config from the start" "From your config: ready-made programs; licences -* @FREE @BINARY-REDISTRIBUTABLE"
    expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
    # lsblk as a normal user can't see filesystem types here: ask blkid as root
    doas udevadm settle 2>/dev/null || true
    root=$(for p in /dev/vdb?*; do [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = btrfs ] && { echo "$p"; break; }; done)
    doas mkdir -p /mnt/installed
    if [ -n "$root" ] && doas mount -o ro,subvol=@ "$root" /mnt/installed; then
        pass "the new system mounts ($root)"
        doas grep -q 'made-by-the-vm-test' /mnt/installed/etc/bunny/bunny.toml \
            && pass "the installed system's bunny.toml is that config" \
            || fail "the installed system's bunny.toml is that config" "$(doas head -5 /mnt/installed/etc/bunny/bunny.toml)"
        doas grep -q '^ACCEPT_LICENSE="-\* @FREE @BINARY-REDISTRIBUTABLE"' /mnt/installed/etc/portage/make.conf \
            && pass "make.conf has the config's licences" \
            || fail "make.conf has the config's licences" "$(doas grep ACCEPT_LICENSE /mnt/installed/etc/portage/make.conf)"
        doas grep -q '^hostname="fromconfig"' /mnt/installed/etc/conf.d/hostname \
            && pass "the hostname is set" || fail "the hostname is set" "$(doas cat /mnt/installed/etc/conf.d/hostname 2>&1)"
        doas umount /mnt/installed
    else
        fail "the new system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    fi
fi
look "--edit opening nano by hand, and starting the installed system, are still the PR's manual steps"
finish
