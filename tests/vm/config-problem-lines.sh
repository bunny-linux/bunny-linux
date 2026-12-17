#!/bin/sh
# shellcheck disable=SC2154
# Config problems name the file and line: a mistake in the host file says
# hosts/<this computer>.toml, line N, not just "bunny.toml (with …)".
# failure case: a [files] target outside /etc in the host file is refused with its file and line, and nothing is written
. "$HOME/lib.sh"

# This computer's name, the way bunny finds it (OpenRC's setting first).
host=$(sed -n 's/^hostname=["'\'']\{0,1\}\([^"'\'']*\).*/\1/p' /etc/conf.d/hostname 2>/dev/null | tail -n 1)
[ -n "$host" ] || host=$(cat /etc/hostname 2>/dev/null)
[ -n "$host" ] || host=$(hostname)

rm -rf "$HOME/where"
mkdir -p "$HOME/where/hosts"
cat > "$HOME/where/bunny.toml" <<'TOML'
packages = ["app-misc/tmux"]
services = ["sshd"]

[pkg."app-misc/tmux"]
use = [
  "vim-syntax",
  "bad!flag",
]
TOML
cat > "$HOME/where/hosts/$host.toml" <<'TOML'
packages = ["sys-kernel/gentoo-kernel-bin"]

services = [
  "",
]
TOML

section "bunny check names the file and line"
b check "$HOME"/where/bunny.toml
status_is "the check fails" 1
expect "it says it read the host file" "(with $HOME/where/hosts/$host.toml, for this computer)"
expect "the empty service is in the host file, line 4" "Where: $HOME/where/hosts/$host.toml, line 4"
expect "the bad flag is in bunny.toml, line 7" "Where: $HOME/where/bunny.toml, line 7"
expect "it still says how to fix it" "Fix: Use the plain service name"
refuse "no panic" "panicked at"

section "bunny plan says the same"
b plan "$HOME"/where/bunny.toml
failed_with_error "the plan stops"
expect "the host file's line" "Where: $HOME/where/hosts/$host.toml, line 4"
expect "what to do next" "Fix these first"

section "A [files] target bunny refuses (files.rs, a hotspot): its line, nothing written"
mkdir -p "$HOME/where/files"
echo "hello" > "$HOME/where/files/note"
cat > "$HOME/where/hosts/$host.toml" <<'TOML'
services = []

[files]
"/opt/bunny-where-test" = "files/note"
TOML
sed -i '/bad!flag/d' "$HOME/where/bunny.toml"
ANSWERS='y' b switch "$HOME"/where/bunny.toml
failed_with_error "the switch stops"
expect "it says why" "is outside /etc and /usr/local"
expect "and where" "Where: $HOME/where/hosts/$host.toml, line 4"
if [ -e /opt/bunny-where-test ]; then
    fail "nothing was written" "/opt/bunny-where-test is there"
else
    pass "nothing was written"
fi

section "A file that isn't valid TOML (unchanged: TOML's own line)"
printf 'services = [\n' > "$HOME/where/hosts/$host.toml"
b check "$HOME"/where/bunny.toml
failed_with_error "the check fails"
expect "it names the host file" "$host.toml (the settings for this computer)"
expect "and the line" "at line 1"

section "Fixed: it looks good again"
printf 'services = []\n' > "$HOME/where/hosts/$host.toml"
b check "$HOME"/where/bunny.toml
status_is "the check passes" 0
expect "looks good" "looks good"
refuse "no Where line" "Where:"

rm -rf "$HOME/where"
finish
