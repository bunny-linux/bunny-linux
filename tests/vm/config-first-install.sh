#!/bin/sh
# Config first, then install (dry runs only).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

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

look "The real flow (bunny install --edit opening nano, then a real install from the file) is the PR's manual steps"
finish
