#!/bin/sh
# bunny status fits an 80-column window: with an old package list, a newer
# kernel waiting for a restart, two repositories added outside bunny and a
# missing config, every line is at most 80 columns, sentences wrap, and each
# command is whole on a line of its own. Everything faked here is put back
# at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

# Every line of $out is at most 80 columns (characters, not bytes: ✓ and ⚠
# are one column each).
fits() {
    wide=$(printf '%s\n' "$out" | PYTHONIOENCODING=utf-8 python3 -c '
import sys
for line in sys.stdin.read().splitlines():
    if len(line) > 80:
        print(f"{len(line)} columns: {line}")
')
    if [ -z "$wide" ]; then
        pass "$1"
    else
        fail "$1" "$wide"
    fi
}

# A line of $out that is exactly this command (spaces around it aside).
command_line() {
    if printf '%s\n' "$out" | sed 's/^ *//; s/ *$//' | grep -qxF -- "$2"; then
        pass "$1"
    else
        fail "$1" "no line of its own with: $2"
        show
    fi
}

# The words appear in this order, wherever the lines were wrapped.
expect_words() {
    if printf '%s' "$out" | tr -s ' \n' '  ' | grep -qF -- "$2"; then
        pass "$1"
    else
        fail "$1" "expected to see (wrapping aside): $2"
        show
    fi
}

section "A plain status fits"
b status bunny.toml
fits "every line fits 80 columns"
refuse "no panic" "panicked at"

section "An old package list, a newer kernel, repositories added outside bunny"
repo=/var/db/repos/gentoo
saved=$(mktemp)
for f in metadata/timestamp.chk .git/FETCH_HEAD .git/HEAD; do
    [ -e "$repo/$f" ] && doas touch -r "$repo/$f" "$saved.$(echo "$f" | tr '/' '_')"
done
for f in metadata/timestamp.chk .git/FETCH_HEAD .git/HEAD; do
    [ -e "$repo/$f" ] && doas touch -d '31 days ago' "$repo/$f"
done
fake=/lib/modules/99.0.0-gentoo-dist-bin
doas mkdir -p "$fake"
doas touch "$fake/modules.dep"
# A kernel too: drivers alone don't count when the running kernel's folder
# has one (restart.rs, newest_kernel). Gentoo's dist-kernels keep a copy
# here, so nothing goes in /boot.
doas touch "$fake/vmlinuz"
doas mkdir -p /etc/portage/repos.conf
printf '[hyproverlay]\nlocation = /var/db/repos/hyproverlay\n\n[steam-overlay]\nlocation = /var/db/repos/steam-overlay\n' \
    | doas tee /etc/portage/repos.conf/eselect-fits-test.conf >/dev/null

b status bunny.toml
fits "every line fits 80 columns"
expect "the Updates line gives the age" "⚠ Updates       package list from 31 days ago"
expect "the sentence under it" "There may be security fixes waiting. To get them:"
command_line "bunny update on a line of its own" "doas bunny update"
expect_words "the restart reminder, wrapped" "⚠ Restart to use the new kernel (99.0.0-gentoo-dist-bin; this one is $(uname -r)):"
command_line "reboot on a line of its own" "doas reboot"
expect_words "the Repositories line, wrapped" "not in your config: hyproverlay, steam-overlay (added outside bunny)"
command_line "repo add on a line of its own" "bunny repo add hyproverlay"
refuse "no panic" "panicked at"
look "The status: $(printf '%s' "$out" | sed -n '/Updates/,/^$/p' | head -n 12 | tr '\n' '|')"

section "The same, as root (it also reads the kernel's messages)"
out=$(doas "$BUNNY" status bunny.toml 2>&1 </dev/null)
fits "every line fits 80 columns as root"

section "No config yet"
b status "$HOME/configs/bunny.toml"
fits "every line fits 80 columns"
expect "it says there's no config" "✗ Config"
command_line "the import command on a line of its own" "doas bunny import -o $HOME/configs/bunny.toml"

section "Put back"
doas rm -f /etc/portage/repos.conf/eselect-fits-test.conf
doas rm -rf "$fake"
for f in metadata/timestamp.chk .git/FETCH_HEAD .git/HEAD; do
    ref="$saved.$(echo "$f" | tr '/' '_')"
    [ -e "$ref" ] && doas touch -r "$ref" "$repo/$f" && doas rm -f "$ref"
done
rm -f "$saved"
b status bunny.toml
refuse "the old package list is gone" "31 days ago"
refuse "the reminder is gone" "Restart to use the new kernel"
finish
