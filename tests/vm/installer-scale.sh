#!/bin/sh
# The graphical installer works out how big to draw itself from the screen
# (crates/bunny-installer/src/scale.rs) before its window opens. The VM has
# no installer build, so this compiles scale.rs on its own, with a tiny
# main(), and runs it against the VM's real /sys/class/drm (a real kernel's
# files, not the unit tests' fake ones) and against made-up screens.
# failure case: a screen's EDID is cut short or missing, its modes list is empty or nonsense, or there's no screen at all: the installer must open at the normal size, never crash before its window appears
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

work="$HOME/scale-test"
rm -rf "$work"
mkdir -p "$work"

section "The code being tested"
# The test is put in the VM alone, so take scale.rs from GitHub: this branch
# while it's a PR, main once it's merged.
got=""
for ref in daily/installer-scale main; do
    if wget -q -O "$work/scale.rs" \
        "https://raw.githubusercontent.com/bunny-linux/bunny-linux/$ref/crates/bunny-installer/src/scale.rs" \
        && grep -q 'pub fn from_screens' "$work/scale.rs"; then
        got="$ref"
        break
    fi
done
if [ -n "$got" ]; then
    pass "scale.rs downloaded ($got)"
else
    fail "scale.rs downloaded" "neither daily/installer-scale nor main had it on GitHub"
    finish
fi

if ! command -v rustc >/dev/null 2>&1; then
    # The ready-made Rust (a download, nothing to compile).
    log=$(doas timeout 1500 emerge --oneshot --quiet --color=n dev-lang/rust-bin 2>&1)
    command -v rustc >/dev/null 2>&1 \
        || { fail "rustc is available" "emerge dev-lang/rust-bin didn't give one: $(printf '%s\n' "$log" | tail -8)"; finish; }
fi
pass "rustc is available ($(rustc --version))"

cat >"$work/main.rs" <<'EOF'
#[path = "scale.rs"]
#[allow(dead_code)]
mod scale;

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        // What the installer does at start: the real /sys/class/drm, and a
        // SLINT_SCALE_FACTOR you set yourself wins.
        Some("--set") => {
            scale::set_from_screen();
            match std::env::var("SLINT_SCALE_FACTOR") {
                Ok(v) => println!("SLINT_SCALE_FACTOR={v}"),
                Err(_) => println!("SLINT_SCALE_FACTOR unset"),
            }
        }
        Some(dir) => match scale::from_screens(std::path::Path::new(dir)) {
            Some(f) => println!("scale {f}"),
            None => println!("scale none"),
        },
        None => eprintln!("usage: scale <drm folder> | --set"),
    }
}
EOF
if rustc --edition 2021 -O -o "$work/scale" "$work/main.rs" >"$work/build.txt" 2>&1; then
    pass "scale.rs compiles on its own"
else
    fail "scale.rs compiles on its own" "$(tail -20 "$work/build.txt")"
    finish
fi

# Runs the compiled check on a folder; its output in $out, status in $code.
scale() {
    out=$("$work/scale" "$@" 2>&1)
    code=$?
}

section "The VM's real screen (what the kernel puts in /sys/class/drm)"
connectors=$(find /sys/class/drm -maxdepth 1 -name 'card*-*' 2>/dev/null | sort)
if [ -n "$connectors" ]; then
    pass "the kernel lists screen outputs as card<N>-<name>, as scale.rs expects ($(echo "$connectors" | xargs -n1 basename | tr '\n' ' '))"
else
    fail "screen outputs in /sys/class/drm" "$(ls /sys/class/drm 2>&1)"
fi
seen=""
for c in $connectors; do
    [ "$(cat "$c/status" 2>/dev/null)" = connected ] || continue
    seen=1
    name=$(basename "$c")
    first=$(head -n 1 "$c/modes" 2>/dev/null)
    case "$first" in
        [0-9]*x[0-9]*) pass "$name: its modes list starts with <width>x<height> ($first)" ;;
        *) fail "$name: modes starts with <width>x<height>" "first line: '${first:-empty}'" ;;
    esac
    size=$(wc -c <"$c/edid" 2>/dev/null || echo 0)
    if [ "$size" -ge 128 ]; then
        cm=$(od -An -tu1 -j21 -N1 "$c/edid" | tr -d ' ')
        hcm=$(od -An -tu1 -j22 -N1 "$c/edid" | tr -d ' ')
        look "$name: EDID $size bytes, width $cm cm (byte 21), height $hcm cm (byte 22), $first"
    else
        look "$name: no full EDID ($size bytes): the installer keeps the normal size"
    fi
done
if [ -n "$seen" ]; then
    pass "at least one output is connected"
else
    look "no output says connected (the installer keeps the normal size)"
fi

scale /sys/class/drm
status_is "it reads the real folder without an error" 0
refuse "no panic on the real folder" "panicked"
case "$out" in
    "scale none"|"scale 1") pass "the VM's screen gets the normal size ($out)" ;;
    *) fail "the VM's screen gets the normal size" "it said '$out': a VM's screen isn't that dense, so the installer would open too big" ;;
esac

unset SLINT_SCALE_FACTOR
out=$("$work/scale" --set 2>&1)
case "$out" in
    "SLINT_SCALE_FACTOR unset"|"SLINT_SCALE_FACTOR=1") pass "at start, the installer leaves the VM's size as before ($out)" ;;
    *) fail "the installer leaves the VM's size as before" "$out" ;;
esac
out=$(SLINT_SCALE_FACTOR=1.75 "$work/scale" --set 2>&1)
expect "a SLINT_SCALE_FACTOR you set yourself wins" "SLINT_SCALE_FACTOR=1.75"

# A made-up screen: screen <folder> <name> <status> <EDID bytes> <cm> <modes>
screen() {
    d="$1/$2"
    mkdir -p "$d"
    printf '%s\n' "$3" >"$d/status"
    if [ "$4" -gt 0 ]; then
        head -c "$4" /dev/zero >"$d/edid"
        [ "$4" -gt 21 ] && printf '%b' "\\0$(printf '%o' "$5")" \
            | dd of="$d/edid" bs=1 seek=21 conv=notrunc 2>/dev/null
        # Byte 22, the height, as a real screen sends it ($7, or about 5/8
        # of the width): with it at 0, byte 21 would be an aspect ratio.
        h=${7:-$(( $5 * 5 / 8 ))}
        [ "$4" -gt 22 ] && printf '%b' "\\0$(printf '%o' "$h")" \
            | dd of="$d/edid" bs=1 seek=22 conv=notrunc 2>/dev/null
    fi
    printf '%b' "$6" >"$d/modes"
}

section "Made-up screens"
f="$work/g16"
screen "$f" card1-HDMI-A-1 disconnected 128 60 '2560x1440\n'
screen "$f" card1-eDP-1 connected 128 34 '2560x1600\n1920x1200\n'
mkdir -p "$f/card1"
scale "$f"
expect "a 16-inch 2560×1600 laptop screen is drawn twice as big" "scale 2"

f="$work/monitor"
screen "$f" card0-DP-1 connected 128 60 '2560x1440\n'
scale "$f"
expect "a 27-inch 2560×1440 monitor stays at the normal size" "scale 1"

f="$work/laptop-and-monitor"
screen "$f" card0-DP-2 connected 128 53 '1920x1080\n'
screen "$f" card0-eDP-1 connected 128 34 '1920x1080\n'
scale "$f"
expect "with a monitor plugged in, the laptop's own screen decides (15.6-inch 1080p: 1.5)" "scale 1.5"

section "Failure case: screens that don't say their size properly"
# Each must give "scale none" (the normal size), never a crash: a panic here
# would stop the installer before its window opens.
check_none() {
    scale "$2"
    if [ "$code" = 0 ] && [ "$out" = "scale none" ]; then
        pass "$1: normal size, no crash"
    else
        fail "$1: normal size, no crash" "exit $code: $out"
    fi
}
f="$work/short-edid"; screen "$f" card0-eDP-1 connected 10 0 '2560x1600\n'
check_none "an EDID cut short (10 bytes)" "$f"
f="$work/no-edid"; screen "$f" card0-eDP-1 connected 0 0 '2560x1600\n'
check_none "no EDID file at all" "$f"
f="$work/zero-size"; screen "$f" card0-Virtual-1 connected 128 0 '1280x800\n'
check_none "a size of 0 cm (projectors, some TVs)" "$f"
f="$work/aspect-ratio"; screen "$f" card0-HDMI-A-1 connected 128 79 '1920x1080\n' 0
check_none "byte 21 an aspect ratio (byte 22 is 0: no fixed size)" "$f"
f="$work/no-modes"; screen "$f" card0-eDP-1 connected 128 34 ''
check_none "an empty modes list" "$f"
f="$work/bad-modes"; screen "$f" card0-eDP-1 connected 128 34 'preferred\n'
check_none "a modes list that isn't <width>x<height>" "$f"
f="$work/huge-modes"; screen "$f" card0-eDP-1 connected 128 34 '99999999999x1\n'
check_none "a width too big to be a number of pixels" "$f"
f="$work/only-disconnected"; screen "$f" card0-eDP-1 disconnected 128 34 '2560x1600\n'
check_none "a sharp screen that isn't connected" "$f"
check_none "no /sys/class/drm folder at all" "$work/does-not-exist"
# (Root reads any file, so this one only means something as a user.)
if [ "$(id -u)" != 0 ]; then
    f="$work/unreadable"; screen "$f" card0-eDP-1 connected 128 34 '2560x1600\n'
    chmod 000 "$f/card0-eDP-1/edid"
    check_none "an EDID it may not read" "$f"
    chmod 644 "$f/card0-eDP-1/edid"
fi

finish
