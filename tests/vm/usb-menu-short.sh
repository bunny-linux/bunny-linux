#!/bin/sh
# The live USB's boot menu: the run-from-memory entry has a title that fits
# an 80-column screen, and GRUB (this VM's own, Gentoo's sys-boot/grub) can
# read the whole menu. Booting the USB itself, both the first entry and the
# run-from-memory one, is checked by the ISO workflow on GitHub.
# failure case: broken copies of the menu (a title that's cut off, an entry without its }, no run-from-memory entry, an entry that doesn't find the USB, a first entry that doesn't start Linux) are each refused with a plain message
# shellcheck disable=SC2154,SC2034 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The test VM only gets bunny and this script, so the menu and its check
# come from this branch on GitHub (from main once the branch is merged and
# deleted).
repo=https://raw.githubusercontent.com/bunny-linux/bunny-linux
dir="$HOME/usb-menu"
rm -rf "$dir" && mkdir -p "$dir"
fetch() { # fetch <path in the repo> <file>
    for ref in refs/heads/daily/usb-menu-short refs/heads/main; do
        if command -v curl >/dev/null 2>&1; then
            curl -fsSL -o "$2" "$repo/$ref/$1" 2>/dev/null && return 0
        else
            wget -q -O "$2" "$repo/$ref/$1" 2>/dev/null && return 0
        fi
    done
    return 1
}

section "Getting the menu and its check"
if fetch tools/iso/grub.cfg "$dir/grub.cfg" && fetch tools/iso/menu-check.sh "$dir/menu-check.sh"; then
    pass "downloaded tools/iso/grub.cfg and tools/iso/menu-check.sh"
else
    fail "downloaded tools/iso/grub.cfg and tools/iso/menu-check.sh" "GitHub didn't answer from the VM; is it online?"
    finish
fi
chmod +x "$dir/menu-check.sh"

section "GRUB's own tools are here"
if command -v grub-script-check >/dev/null 2>&1 || doas sh -c 'command -v grub-script-check' >/dev/null 2>&1; then
    pass "grub-script-check is installed (sys-boot/grub)"
else
    look "grub-script-check isn't on this VM's PATH, so only the menu check's own checks ran"
fi
# grub-script-check lives in /usr/bin on Gentoo; make sure the check finds it.
PATH="$PATH:/usr/sbin:/sbin"

section "The new menu"
out=$("$dir/menu-check.sh" "$dir/grub.cfg" 2>&1); code=$?
status_is "the menu check passes" 0
expect "it says the menu looks right" "The boot menu looks right"
refuse "GRUB's syntax check wasn't skipped" "syntax check was skipped"
if grep -q '^menuentry "Bunny Linux live USB (run from memory)"' "$dir/grub.cfg"; then
    pass "the entry is now \"Bunny Linux live USB (run from memory)\""
else
    fail "the entry is now \"Bunny Linux live USB (run from memory)\"" "$(grep '^menuentry' "$dir/grub.cfg")"
fi
if grep -q 'then the USB can be removed' "$dir/grub.cfg"; then
    fail "the old long title isn't in the menu" "it's still there"
else
    pass "the old long title isn't in the menu"
fi
if grep -A3 'run from memory' "$dir/grub.cfg" | grep -q 'rd\.live\.ram=1'; then
    pass "the run-from-memory entry still loads everything into memory (rd.live.ram=1)"
else
    fail "the run-from-memory entry still loads everything into memory (rd.live.ram=1)"
fi

section "Broken menus are refused (the failure case)"
# --self-test breaks copies of the menu each way and checks every one is
# refused, with GRUB's own syntax check from this VM.
out=$("$dir/menu-check.sh" --self-test 2>&1); code=$?
status_is "the self-test passes" 0
expect "a title that's cut off is refused" "✓ self-test: a title that's cut off is refused"
expect "an entry without its } is refused" "✓ self-test: an entry without its } is refused"
expect "a menu without the run-from-memory entry is refused" "✓ self-test: a menu without the run-from-memory entry is refused"
expect "an entry that doesn't find the USB is refused" "✓ self-test: an entry that doesn't find the USB is refused"
expect "a first entry that doesn't start Linux is refused" "✓ self-test: a first entry that doesn't start Linux is refused"
expect "the menu without the installer's terminal twin passes" "✓ self-test: the menu without the installer's terminal twin passes"
refuse "no self-test failed" "✗ self-test"

# The old 0.2 title, checked directly, so the message itself is in the report.
sed 's/^menuentry "Bunny Linux live USB (run from memory)"/menuentry "Bunny Linux live USB (load everything into memory, then the USB can be removed)"/' \
    "$dir/grub.cfg" >"$dir/old.cfg"
out=$("$dir/menu-check.sh" "$dir/old.cfg" 2>&1); code=$?
status_is "the 0.2 menu is refused" 1
expect "it says how long the title is" "characters long"
expect "it says what to do" "Shorten it and put the rest in the Guide"

# An entry without its closing brace: GRUB's own check (from this VM) says so too.
awk '/run from memory/ { m = 1 } m && /^}/ { m = 0; next } { print }' "$dir/grub.cfg" >"$dir/unclosed.cfg"
out=$("$dir/menu-check.sh" "$dir/unclosed.cfg" 2>&1); code=$?
status_is "a menu without a } is refused" 1
expect "it names the entry" "\"Bunny Linux live USB (run from memory)\" has no closing }"

rm -rf "$dir"
finish
