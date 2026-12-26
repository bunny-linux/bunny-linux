#!/bin/sh
# bunny status lines up (fixes-only week 21): on every row, the text after
# the label starts in the same column, the longest label ("Your services")
# included, with at least one space between label and text. Checked on a
# plain status, as your user and as root, and on one with a problem on
# several rows (an old package list, a repository added outside bunny), the
# case where a label is most likely to run into its text. Everything faked
# here is put back at the end.
# shellcheck disable=SC2154 # $out comes from lib.sh
. "$HOME/lib.sh"
config

# Every row of $out (a line starting with ✓ ⚠ ✗ or ·, then a space) has its
# text in column 17 (16 characters in: the mark, a space, a 14-wide label
# column), after a space. Characters, not bytes: the marks are one column.
lines_up() {
    wrong=$(printf '%s\n' "$out" | PYTHONIOENCODING=utf-8 python3 -c '
import sys
for line in sys.stdin.read().splitlines():
    if len(line) < 3 or line[0] not in "✓⚠✗·" or line[1] != " ":
        continue
    if len(line) <= 16 or line[15] != " " or line[16] == " ":
        print(f"text not in column 17: {line}")
')
    if [ -z "$wrong" ]; then
        pass "$1"
    else
        fail "$1" "$wrong"
        show
    fi
}

# The rows' labels, one per line, to show in a LOOK line.
labels() {
    printf '%s\n' "$out" | PYTHONIOENCODING=utf-8 python3 -c '
import sys
for line in sys.stdin.read().splitlines():
    if len(line) > 2 and line[0] in "✓⚠✗·" and line[1] == " ":
        print(line[2:16].rstrip())
' | tr '\n' ',' | sed 's/,$//; s/,/, /g'
}

section "A plain status"
b status bunny.toml
lines_up "every row's text starts in one column"
refuse "no panic" "panicked at"
look "Labels shown: $(labels)"

section "As root (it also reads the kernel's messages)"
out=$(doas "$BUNNY" status bunny.toml 2>&1 </dev/null)
lines_up "every row's text starts in one column as root"

section "The longest label"
# A per-user service that didn't start (user.you without elogind) is the
# usual way to see "Your services" on a fresh VM. If this start had none,
# the row isn't there to check, and the unit test covers it instead.
if printf '%s\n' "$out" | grep -q '^· Your services'; then
    expect "Your services leaves a space before its text" "· Your services user."
else
    look "No \"Your services\" row on this start; the unit test every_row_lines_up checks it"
fi

section "A problem on several rows"
# failure case: an old package list and a repository added outside bunny
# give ⚠ and · rows; their text must line up with the ✓ rows around them.
repo=/var/db/repos/gentoo
saved=$(mktemp)
for f in metadata/timestamp.chk .git/FETCH_HEAD .git/HEAD; do
    [ -e "$repo/$f" ] && doas touch -r "$repo/$f" "$saved.$(echo "$f" | tr '/' '_')"
done
for f in metadata/timestamp.chk .git/FETCH_HEAD .git/HEAD; do
    [ -e "$repo/$f" ] && doas touch -d '31 days ago' "$repo/$f"
done
doas mkdir -p /etc/portage/repos.conf
printf '[lines-up-test]\nlocation = /var/db/repos/lines-up-test\n' \
    | doas tee /etc/portage/repos.conf/eselect-lines-up-test.conf >/dev/null

b status bunny.toml
expect "the Updates row is there" "⚠ Updates       package list from 31 days ago"
expect "the Repositories row is there" "· Repositories  not in your config: lines-up-test"
lines_up "every row's text starts in one column"
look "Labels shown: $(labels)"

section "Put back"
doas rm -f /etc/portage/repos.conf/eselect-lines-up-test.conf
for f in metadata/timestamp.chk .git/FETCH_HEAD .git/HEAD; do
    ref="$saved.$(echo "$f" | tr '/' '_')"
    [ -e "$ref" ] && doas touch -r "$ref" "$repo/$f" && doas rm -f "$ref"
done
rm -f "$saved"
b status bunny.toml
refuse "the old package list is gone" "31 days ago"
refuse "the test's repository is gone" "lines-up-test"
finish
