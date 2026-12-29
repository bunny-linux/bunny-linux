#!/bin/sh
# needs: file docs/guide/src/tasks/fortnite.md
# failure case: a kernel that insists on signed drivers must be told to stop, not to go on
# The Guide's Fortnite page, step 9: leaving Secure Boot on with Limine. The
# start itself is tested by limine-signed-by-hand.sh (a real install with
# Secure Boot on); this checks the page's own commands on this system, and
# that it never tells anyone to sign CachyOS's files.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
page="$HOME/fortnite.md"
step=$(sed -n '/^## 9\. /,/^## Every day after that$/p' "$page")

section "The page's step 9"
if [ -n "$step" ]; then pass "it's there"; else fail "it's there" "no '## 9.' in the page"; fi
signs=$(grep -c '^doas sbctl sign' "$page")
if [ "$signs" = 2 ]; then pass "it signs two files"; else fail "it signs two files" "$signs lines"; fi
if grep '^doas sbctl sign' "$page" | grep -q cachyos; then
    fail "none of them is CachyOS's" "$(grep '^doas sbctl sign' "$page")"
else
    pass "none of them is CachyOS's"
fi

section "Its kernel check, on this kernel"
line=$(printf '%s\n' "$step" | grep '^doas grep MODULE_SIG_FORCE')
out=$(eval "$line" 2>&1)
case "$out" in
    "" | "# CONFIG_MODULE_SIG_FORCE is not set") pass "Bunny's kernel gives an answer the page calls good" ;;
    *) fail "Bunny's kernel gives an answer the page calls good" "$out" ;;
esac
case "$step" in
    *"CONFIG_MODULE_SIG_FORCE=y"*"stop here"*) pass "a kernel that insists on signatures: the page says stop" ;;
    *) fail "a kernel that insists on signatures: the page says stop" ;;
esac

section "Limine or GRUB: its question works here"
if doas ls /boot/limine/limine.conf >/dev/null 2>&1; then
    if doas test -e /boot/grub/grub.cfg; then look "both menus are here"; else pass "Limine, and no GRUB"; fi
elif doas test -e /boot/grub/grub.cfg; then
    pass "no Limine menu: this VM has GRUB, as the page says"
else
    fail "one of the two menus is here" "neither limine.conf nor grub.cfg"
fi
finish
