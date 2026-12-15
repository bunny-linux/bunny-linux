#!/bin/sh
# bunny install's plan says what this install really does: Limine or GRUB,
# compiled or prebuilt, and "then everything your config lists" for your
# own config (dry runs only: no disk is touched).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

disks="$HOME/spare-disk.json"
cat > "$disks" <<'JSON'
{"blockdevices":[{"name":"vdz","path":"/dev/vdz","size":64424509440,"type":"disk","model":"Spare test disk","tran":"virtio","rm":false,"ro":false,"mountpoints":[null],"fstype":null,"label":null}]}
JSON
spare="--lsblk $disks --disk vdz"
export EDITOR=true

section "Limine, everything compiled, your own config"
rm -f "$HOME/own.toml"
ANSWERS='1' b install --new-config own.toml --user you --hostname vm --licenses free --compile-all --loader limine
# shellcheck disable=SC2086
b install --dry-run --config own.toml $spare --yes --user you --hostname vm --no-encrypt
status_is "the dry run works" 0
expect "the step says it compiles" "Installing inside the new system (compiling: this takes hours)"
expect "and names Limine" "Limine (named Bunny Linux)"
refuse "not GRUB" "GRUB (named Bunny Linux)"
expect "the settings say compiled" "everything compiled on this computer"
expect "what you get includes the config" "everything your config lists"
refuse "no \"No desktop yet\" with your own config" "desktop yet"
refuse "no \"with sudo\"" "account with sudo"

section "The plain install: GRUB, prebuilt, the starter config"
# shellcheck disable=SC2086
ANSWERS='1' b install --dry-run $spare --yes --user you --hostname vm --no-encrypt --licenses free
status_is "the dry run works" 0
expect "the step says prebuilt" "Installing inside the new system (prebuilt packages; this takes a while)"
expect "and names GRUB" "GRUB (named Bunny Linux)"
expect "the starter says no desktop yet" "desktop yet: adding one"
finish
