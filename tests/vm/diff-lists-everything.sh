#!/bin/sh
# bunny diff lists every change a switch would make (roadmap fix 47). On a
# fresh test VM it used to print only "Comparing bunny.toml with this
# system." and "To make the system match your config: bunny switch", and
# exit 1: the console font, waiting for udev and the start check counted as
# differences but had no line of their own.
# failure case: diff says the system doesn't match but shows nothing
# between its first line and "To make the system match" (the old output).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The lines between diff's first line and its "To make the system match"
# part: what it found. Empty is the bug this test is for.
found() {
    printf '%s\n' "$out" \
        | sed -n '/with this system\./,/^To make the system match/p' \
        | sed '1d;$d' | grep -v '^ *$'
}

section "bunny diff on the fresh VM"
config
b plan bunny.toml
plan_out="$out"
b diff bunny.toml
refuse "no panic" "panicked at"
if [ "$code" = 0 ]; then
    look "bunny diff found nothing on this fresh VM (exit 0), so there was no unlisted change to show; the unit tests cover each kind"
else
    status_is "bunny diff exits 1: the system doesn't match yet" 1
    if [ -n "$(found)" ]; then
        pass "it says what differs, not only that something does"
    else
        fail "it says what differs, not only that something does" \
            "only the first and last lines (fix 47 isn't working)"
        show
    fi
    # Each part bunny plan has here must show in diff too.
    if printf '%s' "$plan_out" | grep -qF "Console font, so"; then
        expect "the console font is listed" "console font:"
    fi
    if printf '%s' "$plan_out" | grep -qF "Drivers at every start"; then
        expect "waiting for udev is listed" "each start waits until udev"
    fi
    if printf '%s' "$plan_out" | grep -qF "Checking each start"; then
        expect "the start check is listed" "the bunny-boot-check service"
        expect "it says how to leave the start check out instead" "set \`check = false\` under [boot]"
    fi
    wide=$(printf '%s\n' "$out" | awk 'length($0) > 80' | head -n 3)
    if [ -z "$wide" ]; then
        pass "every line fits an 80-column console"
    else
        look "lines wider than 80 columns (older parts of diff may have some): $wide"
    fi
    look "what bunny diff said on the fresh VM:"
    printf '%s\n' "$out" | head -n 30 | sed 's/^/      | /'
fi

section "After a switch, nothing is left"
ANSWERS='y' b switch bunny.toml
status_is "the switch works" 0
b diff bunny.toml
status_is "bunny diff exits 0 now" 0
expect "it says there are no differences" "No differences"
if [ "$code" != 0 ]; then
    look "what bunny diff still found after the switch:"
    printf '%s\n' "$out" | head -n 30 | sed 's/^/      | /'
fi

section "Failure case: a change of its own comes back"
# Take the start check away by hand, as a person might: diff must name it
# rather than only say the system doesn't match.
doas rc-update del bunny-boot-check default >/dev/null 2>&1
doas rm -f /etc/init.d/bunny-boot-check
b diff bunny.toml
refuse "no panic" "panicked at"
if [ "$code" = 0 ]; then
    look "bunny diff didn't count the start check taken away by hand (exit 0); nothing unlisted to check"
else
    if [ -n "$(found)" ]; then
        pass "diff names what changed, not only that something did"
    else
        fail "diff names what changed, not only that something did" \
            "only the first and last lines"
        show
    fi
    expect "it names the start check" "bunny-boot-check"
fi

finish
