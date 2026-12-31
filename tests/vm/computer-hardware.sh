#!/bin/sh
# needs: file docs/guide/src/hardware/asus-rog-zephyrus-g16-gu605cm.md
# shellcheck disable=SC2154 # $out and $code come from lib.sh
# Guide: "Computer Hardware" and its first laptop, the Zephyrus G16. A VM
# isn't that laptop, so this takes the three files out of the page, as people
# would paste them, and checks what a VM can: the script refuses on another
# computer, it would send the messages that lit the real keyboard (against a
# made-up /sys), and bunny puts the page's files and kernel option in place.
. "$HOME/lib.sh"

page="$HOME/asus-rog-zephyrus-g16-gu605cm.md"
work=$(mktemp -d)

# from_page NAME: what the page pastes into /etc/bunny/files/NAME.
from_page() {
    awk -v start="sudo tee /etc/bunny/files/$1 >" '
        index($0, start) == 1 { on = 1; next }
        on && $0 == "EOF" { exit }
        on { print }
    ' "$page"
}

section "The three files, taken from the page"
for f in kbd-light kbd-light.start power-mode.start; do
    from_page "$f" >"$work/$f"
    if [ -s "$work/$f" ]; then
        pass "$f is on the page ($(wc -l <"$work/$f") lines)"
    else
        fail "$f is on the page" "nothing found in $page"
        finish
    fi
done

# failure case: another computer. Nothing may be sent, even with --send.
section "On a computer that isn't a GU605CM, it refuses"
for how in "" --send; do
    # shellcheck disable=SC2086 # no argument when it's empty
    out=$(doas python3 -I "$work/kbd-light" $how 2>&1)
    code=$?
    failed_with_error "it stops (${how:-preview})"
    expect "and says nothing was sent" "Nothing was sent."
    refuse "without a Python traceback" "Traceback"
done

section "On a made-up GU605CM"
sys="$work/sys"
mkdir -p "$sys/class/dmi/id" "$sys/class/hidraw/hidraw3/device"
echo GU605CM >"$sys/class/dmi/id/board_name"
echo "HID_ID=0003:00000B05:000019B6" >"$sys/class/hidraw/hidraw3/device/uevent"
sed "s|/sys/class|$sys/class|" "$work/kbd-light" >"$work/fake"
out=$(python3 -I "$work/fake" 2>&1)
code=$?
status_is "the preview works" 0
expect "it finds the keyboard" "Would send to /dev/hidraw3:"
# What lit the real keyboard on December 28, 2026.
expect "hello" "5d 41 53 55 53 20 54 65 63 68 2e 49 6e 63 2e"
expect "light on" "5d bd 01 0f"
expect "steady white" "5d b3 00 00 ff ff ff"
expect "set" "5d b5"
expect "apply" "5d b4"
expect "full brightness" "5d ba c5 c4 03"
sed 's/^COLOUR = "ffffff"/COLOUR = "ff8c42"/' "$work/fake" >"$work/orange"
out=$(python3 -I "$work/orange" 2>&1)
expect "another colour changes only the colour" "5d b3 00 00 ff 8c 42"
# The page's own "Try one first" line, as the page has it.
try=$(grep -m1 '^sed "s/^COLOUR' "$page" | sed "s|/usr/local/sbin/kbd-light|$work/fake|; s/sudo //; s/ --send//")
out=$(sh -c "colour=00a0ff; $try" 2>&1)
expect "the page's line for trying a colour works" "5d b3 00 00 00 a0 ff"
out=$(sh -c "colour='#00a0ff'; $try" 2>&1)
expect "a code with # in front works too" "5d b3 00 00 00 a0 ff"
# failure case: a name instead of a code
out=$(sh -c "colour=orange; $try" 2>&1)
code=$?
failed_with_error "a colour's name stops it"
expect "and says what a code looks like" "isn't a colour code. It needs six digits, like ff8c42. Nothing was sent."
refuse "without a Python traceback" "Traceback"
if [ "$(printf '%02x%02x%02x\n' 255 140 66)" = ff8c42 ]; then
    pass "the page's sum for 255, 140, 66 is right"
else
    fail "the page's sum for 255, 140, 66 is right"
fi
rm "$sys/class/hidraw/hidraw3/device/uevent"
: >"$sys/class/hidraw/hidraw3/device/uevent"
# lib.sh's checks read $out and $code
# shellcheck disable=SC2034
out=$(python3 -I "$work/fake" --send 2>&1)
# shellcheck disable=SC2034
code=$?
failed_with_error "with no such keyboard, it stops"
expect "and says so" "found 0. Nothing was sent."

section "The power modes, on a made-up G16"
mode="$sys/firmware/acpi/platform_profile"
mkdir -p "$sys/firmware/acpi"
for n in 0 5 15; do
    mkdir -p "$sys/devices/system/cpu/cpu$n/cpufreq"
    echo balance_performance >"$sys/devices/system/cpu/cpu$n/cpufreq/energy_performance_preference"
done
# The processor's setting on all three made-up cores, once each if they differ.
cpu_setting() { sort -u "$sys"/devices/system/cpu/cpu*/cpufreq/energy_performance_preference; }
# same_pair WHAT MODE SETTING: the mode and the processor's setting, now.
same_pair() {
    now="$(cat "$mode") $(cpu_setting)"
    if [ "$now" = "$2 $3" ]; then pass "$1"; else fail "$1" "it's: $now"; fi
}
sed "s|/sys/|$sys/|g" "$work/power-mode.start" >"$work/fake-start"
# The button's script, with its message printed instead of shown.
awk "index(\$0, \"cat > ~/.config/hypr/scripts/power-mode <\") == 1 { on = 1; next }
     on && \$0 == \"EOF\" { exit }
     on { print }" "$page" | sed "s|/sys/|$sys/|g; s/notify-send/echo/" >"$work/fake-button"
for pair in "performance performance" "balanced balance_performance" "quiet balance_power"; do
    echo "${pair% *}" >"$mode"
    doas sh "$work/fake-start"
    same_pair "at the start, ${pair% *} gives the processor ${pair#* }" "${pair% *}" "${pair#* }"
done
if [ "$(stat -c %G "$mode" "$sys"/devices/system/cpu/cpu*/cpufreq/* | sort -u)" = wheel ]; then
    pass "the wheel group may change them"
else
    fail "the wheel group may change them"
fi
sh "$work/fake-button" >/dev/null
same_pair "one press: balanced" balanced balance_performance
sh "$work/fake-button" >/dev/null
same_pair "two presses: performance, with the processor at full speed too" performance performance
sh "$work/fake-button" >/dev/null
same_pair "three presses: back to quiet" quiet balance_power
# failure case: the start-up file didn't run, so the mode can't be changed
doas chown root "$mode"
doas chmod 644 "$mode"
# shellcheck disable=SC2034 # lib.sh's checks read $out
out=$(sh "$work/fake-button" 2>&1)
expect "a mode it can't change is said" "Couldn't change it"
same_pair "and the processor's setting is left alone" quiet balance_power

section "bunny takes the page's settings"
config
mkdir -p files
cp "$work/kbd-light" "$work/kbd-light.start" "$work/power-mode.start" files/
# The three [files] lines and the kernel option, as the page has them.
{ echo; echo "[files]"; grep -E '^"/(usr/local|etc/local.d)/' "$page"; } >>bunny.toml
config_add boot "$(grep -m1 '^kernel_options = ' "$page")"
b check bunny.toml
status_is "bunny check likes them" 0
b plan bunny.toml
expect "the plan lists the script" "/usr/local/sbin/kbd-light"
expect "and what runs it at the start" "/etc/local.d/kbd-light.start"
expect "and the power button's script" "/etc/local.d/power-mode.start"
expect "and the kernel option" "+ i915.enable_dpcd_backlight=1"
ANSWERS='y' b switch bunny.toml
status_is "bunny switch works" 0
for f in /usr/local/sbin/kbd-light /etc/local.d/kbd-light.start /etc/local.d/power-mode.start; do
    mode=$(stat -c %a "$f" 2>&1)
    if [ "$mode" = 755 ]; then
        pass "$f is in place and can be run"
    else
        fail "$f is in place and can be run" "mode: $mode"
    fi
done
if rc-update show default 2>/dev/null | grep -q '\blocal\b'; then
    pass "OpenRC runs /etc/local.d at the start (the service local)"
else
    fail "OpenRC runs /etc/local.d at the start" "local isn't in the default runlevel"
fi
rm -rf "$work"
finish
