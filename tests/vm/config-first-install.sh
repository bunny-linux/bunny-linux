#!/bin/sh
# Config first, then install (dry runs only).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
disk=$(lsblk -dno NAME,TYPE | awk '$2 == "disk" {print $1; exit}')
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
b install --dry-run --disk "$disk" --yes --user you --hostname vm --config new.toml
expect "it reads it from the start" "From your config: everything compiled on this computer; licences -* @FREE"
refuse "no panic" "panicked at"

look "The real flow (bunny install --edit opening nano, then a real install from the file) is the PR's manual steps"
finish
