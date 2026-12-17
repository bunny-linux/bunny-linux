#!/bin/sh
# shellcheck disable=SC2154
# Broken configs say where the mistake is and what to change (roadmap 19d).
# The unit test covers 20 cases without a package tree; here are the ones
# that need the real one (a misspelled package, a flag the package doesn't
# have), and the plain-words lines for a file that isn't valid TOML.
# failure case: a config bunny can't read stops plan and switch before anything changes
. "$HOME/lib.sh"

# This computer's name, the way bunny finds it (OpenRC's setting first).
host=$(sed -n 's/^hostname=["'\'']\{0,1\}\([^"'\'']*\).*/\1/p' /etc/conf.d/hostname 2>/dev/null | tail -n 1)
[ -n "$host" ] || host=$(cat /etc/hostname 2>/dev/null)
[ -n "$host" ] || host=$(hostname)

c="$HOME/broken"
rm -rf "$c"
mkdir -p "$c/hosts"

section "A list that isn't closed"
cat > "$c/bunny.toml" <<'TOML'
packages = [
    "app-misc/tmux",
    "app-editors/nano"

services = ["sshd"]
TOML
b check "$c/bunny.toml"
failed_with_error "the check fails"
expect "it names the file" "$c/bunny.toml has a mistake in it"
expect "the reader's line is still there" "TOML parse error at line 5"
expect "in plain words" "In plain words: a list that opens with [ isn't closed"
expect "it points at the line with the mistake, not the one after" "at the end of line 3."
expect "and says what to change" "Fix: add the missing ]"
refuse "no panic" "panicked at"

section "plan and switch stop the same way, before anything changes"
world_before=$(md5sum /var/lib/portage/world | cut -d' ' -f1)
b plan "$c/bunny.toml"
failed_with_error "the plan stops"
expect "with the same explanation" "Fix: add the missing ]"
ANSWERS='y' b switch "$c/bunny.toml"
failed_with_error "the switch stops"
expect "with the same explanation" "In plain words:"
if [ "$(md5sum /var/lib/portage/world | cut -d' ' -f1)" = "$world_before" ]; then
    pass "nothing was changed"
else
    fail "nothing was changed" "the list of installed packages is different"
fi

section "A misspelled setting, in the host file"
cat > "$c/bunny.toml" <<'TOML'
packages = ["app-misc/tmux"]
services = ["sshd"]
TOML
cat > "$c/hosts/$host.toml" <<'TOML'
packages = ["sys-kernel/gentoo-kernel-bin"]

[hardwear]
video_cards = ["intel"]
TOML
b check "$c/bunny.toml"
failed_with_error "the check fails"
expect "it names the host file" "$c/hosts/$host.toml (the settings for this computer) has a"
expect "the line" "TOML parse error at line 3"
expect "what's wrong, in plain words" "bunny has no setting called \`hardwear\` here."
expect "the fix" "Fix: change \`hardwear\` to \`hardware\`"

section "A value of the wrong kind"
rm -f "$c/hosts/$host.toml"
printf 'packages = "app-misc/tmux"\n' > "$c/bunny.toml"
b check "$c/bunny.toml"
failed_with_error "the check fails"
expect "what it is" "this setting is a list, even for one item."
expect "how to write it" 'Fix: put the value in square brackets, like packages = ["…"].'

section "A package no repository has (needs the real package tree)"
cat > "$c/bunny.toml" <<'TOML'
packages = [
    "app-misc/tmux",
    "app-editors/nanoo",
]
services = ["sshd"]
TOML
cat > "$c/hosts/$host.toml" <<'TOML'
packages = [
    "sys-kernel/gentoo-kernel-bin",
    "app-misc/tmuxx",
]
TOML
b check "$c/bunny.toml"
expect "the misspelled name in bunny.toml" "app-editors/nanoo: did you mean"
expect "its file and line" "Where: $c/bunny.toml, line 3"
expect "the one in the host file" "Where: $c/hosts/$host.toml, line 3"
expect "what to do" "bunny search <name>"

section "A USE flag the package doesn't have"
cat > "$c/bunny.toml" <<'TOML'
packages = ["app-misc/tmux"]
services = ["sshd"]

[pkg."app-misc/tmux"]
use = [
    "vim-syntax",
    "-utempter-typo",
]
TOML
rm -f "$c/hosts/$host.toml"
b check "$c/bunny.toml"
expect "the flag is named" "app-misc/tmux: utempter-typo"
expect "with its file and line" "Where: $c/bunny.toml, line 7"
b plan "$c/bunny.toml"
expect "the plan says where too" "Where: $c/bunny.toml, line 7"
refuse "no panic" "panicked at"

rm -rf "$c"
finish
