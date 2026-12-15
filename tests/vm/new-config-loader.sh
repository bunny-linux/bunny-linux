#!/bin/sh
# --new-config remembers --loader limine, and a config that doesn't say its
# boot menu follows --loader (dry runs only: no disk is touched).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
# The new-config calls answer "1" (ready-made programs) to the one question
# the flags don't cover.
. "$HOME/lib.sh"

disks="$HOME/spare-disk.json"
cat > "$disks" <<'JSON'
{"blockdevices":[{"name":"vdz","path":"/dev/vdz","size":64424509440,"type":"disk","model":"Spare test disk","tran":"virtio","rm":false,"ro":false,"mountpoints":[null],"fstype":null,"label":null}]}
JSON
spare="--lsblk $disks --disk vdz"
export EDITOR=true
rm -f "$HOME/limine.toml" "$HOME/plain.toml"

section "A new config with --loader limine"
ANSWERS='1' b install --new-config limine.toml --user you --hostname vm --licenses free --loader limine
status_is "it works" 0
grep -q '^loader = "limine"' limine.toml && pass "the file says loader = \"limine\"" || fail "the file says loader = \"limine\"" "$(grep -n -A3 '^\[boot\]' limine.toml)"
expect "it checked it after the editor" "The config looks good."

section "Installing from it (dry run)"
# shellcheck disable=SC2086
b install --dry-run --config limine.toml $spare --yes --user you --hostname vm --no-encrypt
status_is "the dry run works" 0
expect "it follows the config's boot menu" "Boot menu: Limine"

section "A config that doesn't say, with --loader limine"
ANSWERS='1' b install --new-config plain.toml --user you --hostname vm --licenses free
grep -q '^loader' plain.toml && fail "a plain config doesn't say a boot menu" "it does" || pass "a plain config doesn't say a boot menu"
# shellcheck disable=SC2086
b install --dry-run --config plain.toml $spare --yes --user you --hostname vm --no-encrypt --loader limine
status_is "--loader limine is followed" 0
refuse "no mismatch error" "doesn't match your config"
expect "the summary says Limine" "Boot menu: Limine"

section "A config that says GRUB, with --loader limine"
sed -i 's/^loader = "limine"/loader = "grub"/' limine.toml
# shellcheck disable=SC2086
b install --dry-run --config limine.toml $spare --yes --user you --hostname vm --no-encrypt --loader limine
failed_with_error "a real disagreement still stops it"
expect "and says how to fix it" "doesn't match your config"
finish
