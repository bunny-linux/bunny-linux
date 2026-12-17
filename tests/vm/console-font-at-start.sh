#!/bin/sh
# The console font waits for the graphics driver (rc_need="udev-settle" in
# /etc/conf.d/consolefont), and bunny makes a double-size copy (bunny-2x,
# 16×32) for big screens. The VM's screen is small, so it keeps "bunny".
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "The plan lists the new steps"
config
b plan bunny.toml
status_is "plan works" 0
expect "the font waits for the graphics driver" "load it once the graphics driver has the screen"
expect "the double-size copy is made" "bunny-2x.psfu"
refuse "no panic" "panicked at"

section "Switching"
ANSWERS='y' b switch bunny.toml
status_is "the switch works" 0
refuse "no raw setfont error" "Unable to load such font"
if doas grep -q '^rc_need="udev-settle"' /etc/conf.d/consolefont; then
    pass "/etc/conf.d/consolefont has rc_need=\"udev-settle\""
else
    fail "rc_need line" "$(doas cat /etc/conf.d/consolefont | grep -v '^#' | grep .)"
fi
if doas grep -q '^consolefont="bunny"' /etc/conf.d/consolefont; then
    pass "the VM's small screen keeps the 8×16 font"
else
    fail "small screen keeps bunny" "$(doas grep '^consolefont=' /etc/conf.d/consolefont)"
fi
magic=$(od -An -tx1 -N4 /usr/share/consolefonts/bunny-2x.psfu 2>/dev/null | tr -d ' ')
if [ "$magic" = "72b54a86" ]; then
    pass "bunny-2x.psfu is a PSF2 font"
else
    fail "bunny-2x.psfu" "first bytes: '${magic:-missing}'"
fi

section "The kernel takes both fonts"
# From /: setfont looks in the current folder first, and the test's own
# ~/bunny program would be taken for a font called "bunny".
cd / || exit 1
if doas setfont -C /dev/tty1 bunny-2x 2>"$HOME/err.txt"; then
    pass "setfont bunny-2x on tty1"
else
    fail "setfont bunny-2x" "$(cat "$HOME/err.txt")"
fi
if doas setfont -C /dev/tty1 bunny 2>"$HOME/err.txt"; then
    pass "setfont bunny on tty1"
else
    fail "setfont bunny" "$(cat "$HOME/err.txt")"
fi
if doas rc-service consolefont restart >"$HOME/svc.txt" 2>&1; then
    pass "consolefont restarts with the new setting"
else
    fail "consolefont restart" "$(cat "$HOME/svc.txt")"
fi

section "Done once"
cd "$HOME" || exit 1
b plan bunny.toml
refuse "nothing left for the console font" "Console font, so"

section "Boot order"
# OpenRC starts what consolefont needs first: udev-settle must be in it.
# rc-depend is OpenRC's own helper; where it lives depends on the version.
depend=rc-depend
for d in /usr/libexec/rc/bin /lib/rc/bin /usr/lib/rc/bin /lib64/rc/bin; do
    [ -x "$d/rc-depend" ] && depend="$d/rc-depend" && break
done
if doas "$depend" consolefont 2>/dev/null | grep -q udev-settle; then
    pass "OpenRC starts udev-settle before consolefont"
else
    fail "boot order" "rc-depend consolefont: $(doas "$depend" consolefont 2>&1)"
fi
look "On the G16: doas bunny switch, restart, and 'consolefont failed to start' should be gone, with the bigger font."
finish
