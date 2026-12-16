#!/bin/sh
# [boot] splash = true: Plymouth, the bunny theme, the kernel options and a
# rebuilt startup image; taking it out removes bunny's pieces again.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
cp bunny.toml without-splash.toml
config_add boot 'splash = true'

theme=/usr/share/plymouth/themes/bunny
image() { doas sh -c 'ls -t /boot/initramfs-*.img 2>/dev/null | head -n 1'; }

section "The plan says what the boot animation adds"
b plan bunny.toml
status_is "plan works" 0
expect "Plymouth is added, marked" "sys-boot/plymouth   (from [boot] splash: the boot animation)"
expect "its OpenRC plugin too" "sys-boot/plymouth-openrc-plugin"
expect "the kernel options" "vt.global_cursor_default=0"
expect "its own block" "Boot animation ([boot] splash):"
expect "the theme" "Bunny Linux's look for Plymouth"
expect "the startup image" "Plymouth in the startup image"
refuse "no panic" "panicked at"

section "Switching turns it on"
# Yes to the switch (and to taking over package.use, which a fresh VM asks).
ANSWERS='y
y
y' b switch bunny.toml
status_is "the switch works" 0
refuse "the OpenRC plugin's testing version isn't asked about" "only a testing version, needed by what you asked for"
# "…with the boot animation…", or "…font, and the boot animation…" when the
# console font's dracut setting is new too (a fresh VM): one rebuild for both.
expect "the startup image is rebuilt" "Rebuilding the startup image with"
expect "for the boot animation" "the boot animation…"
expect "it says when it shows" "The boot animation shows from the next start"
doas test -f "$theme/bunny.plymouth" && pass "the theme is installed" || fail "the theme is installed" "no $theme/bunny.plymouth"
doas test -f "$theme/header-image.png" && pass "with its logo" || fail "with its logo" "no header-image.png"
if doas grep -q '^Theme=bunny$' /etc/plymouth/plymouthd.conf; then pass "Plymouth is set to the bunny theme"
else fail "Plymouth is set to the bunny theme" "$(doas cat /etc/plymouth/plymouthd.conf 2>&1 | tail -n 5)"; fi
doas grep -q plymouth /etc/dracut.conf.d/bunny-splash.conf && pass "dracut is told to add Plymouth" \
    || fail "dracut is told to add Plymouth" "no /etc/dracut.conf.d/bunny-splash.conf"
if [ -f /boot/limine/limine.conf ] || doas test -f /boot/limine/limine.conf; then
    doas grep -q 'splash' /boot/limine/limine.conf && pass "Limine's menu has the kernel options" \
        || fail "Limine's menu has the kernel options" "no splash in limine.conf"
else
    grep -q 'splash' /etc/default/grub && pass "GRUB's settings have the kernel options" \
        || fail "GRUB's settings have the kernel options" "no splash in /etc/default/grub"
    doas grep -q 'splash' /boot/grub/grub.cfg && pass "and GRUB's menu has them" \
        || fail "and GRUB's menu has them" "no splash in grub.cfg"
fi
img=$(image)
if [ -z "$img" ]; then
    look "no startup image in /boot to look inside"
elif command -v lsinitrd >/dev/null 2>&1; then
    list=$(doas lsinitrd "$img" 2>/dev/null)
    printf '%s\n' "$list" | grep -q 'bin/plymouthd' && pass "Plymouth is in the startup image" \
        || fail "Plymouth is in the startup image" "no plymouthd in $img"
    printf '%s\n' "$list" | grep -q 'themes/bunny/bunny.plymouth' && pass "with the bunny theme" \
        || fail "with the bunny theme" "no themes/bunny in $img"
else
    look "lsinitrd isn't there, so the startup image wasn't looked inside"
fi
b plan bunny.toml
refuse "a second plan has nothing left for the animation" "Boot animation ([boot] splash):"
look "How it looks (the logo, the line, Esc, the password dots, Restarting…) needs a real start: use the PR's manual steps"

section "Taking it out turns it off"
cp without-splash.toml bunny.toml
b plan bunny.toml
expect "the plan says it goes" "- Bunny Linux's look for Plymouth"
# Yes to the switch, and to removing the Plymouth packages if it asks.
ANSWERS='y
y
y' b switch bunny.toml
status_is "the switch works" 0
expect "it says so" "The boot animation is off"
doas test -e "$theme" && fail "the theme is gone" "$theme is still there" || pass "the theme is gone"
doas test -e /etc/dracut.conf.d/bunny-splash.conf && fail "dracut's setting is gone" "still there" || pass "dracut's setting is gone"
doas grep -q '^Theme=bunny$' /etc/plymouth/plymouthd.conf 2>/dev/null \
    && fail "the theme line is gone" "Theme=bunny is still set" || pass "the theme line is gone"
grep -q 'vt.global_cursor_default' /etc/default/grub 2>/dev/null \
    && fail "the kernel options are gone" "still in /etc/default/grub" || pass "the kernel options are gone"

finish
