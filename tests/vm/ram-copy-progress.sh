#!/bin/sh
# The live USB's run-from-memory entry shows how far its copy has got
# instead of a blank screen (tools/iso/ram-progress.sh, run inside the USB's
# startup image by the dracut module in tools/iso/dracut-ram-progress).
# Here: the watcher itself, against a fake /run and /proc in this VM, with
# a copy made to grow step by step. Booting the USB with the entry (and the
# other entries staying quiet) is checked by the ISO workflow on GitHub,
# which builds and starts the image.
# failure case: too little memory for the copy, and a copy that stops halfway (a failing USB), each get a plain message on the screen instead of a blank one; the other entries (no rd.live.ram) print nothing
# shellcheck disable=SC2154,SC2034 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The test VM only gets bunny and this script, so the watcher comes from
# this branch on GitHub (from main once the branch is merged and deleted).
repo=https://raw.githubusercontent.com/bunny-linux/bunny-linux
dir="$HOME/ram-progress"
rm -rf "$dir" && mkdir -p "$dir"
fetch() { # fetch <path in the repo> <file>
    for ref in refs/heads/daily/ram-copy-progress refs/heads/main; do
        if command -v curl >/dev/null 2>&1; then
            curl -fsSL -o "$2" "$repo/$ref/$1" 2>/dev/null && return 0
        else
            wget -q -O "$2" "$repo/$ref/$1" 2>/dev/null && return 0
        fi
    done
    return 1
}

section "Getting the watcher and its dracut module"
if fetch tools/iso/ram-progress.sh "$dir/ram-progress.sh" \
    && fetch tools/iso/dracut-ram-progress/module-setup.sh "$dir/module-setup.sh" \
    && fetch tools/iso/dracut-ram-progress/start-ram-progress.sh "$dir/start-ram-progress.sh" \
    && fetch tools/iso/dracut-ram-progress/stop-ram-progress.sh "$dir/stop-ram-progress.sh"; then
    pass "downloaded tools/iso/ram-progress.sh and tools/iso/dracut-ram-progress/"
else
    fail "downloaded tools/iso/ram-progress.sh and tools/iso/dracut-ram-progress/" "GitHub didn't answer from the VM; is it online?"
    finish
fi
chmod +x "$dir/ram-progress.sh"

section "The scripts are valid shell"
for f in ram-progress.sh start-ram-progress.sh stop-ram-progress.sh; do
    if out=$(sh -n "$dir/$f" 2>&1); then
        pass "$f: sh -n finds no mistakes"
    else
        fail "$f: sh -n finds no mistakes" "$out"
    fi
done
if out=$(bash -n "$dir/module-setup.sh" 2>&1); then
    pass "module-setup.sh: bash -n finds no mistakes"
else
    fail "module-setup.sh: bash -n finds no mistakes" "$out"
fi
if grep -q 'inst_hook pre-udev' "$dir/module-setup.sh" && grep -q 'inst_hook pre-pivot' "$dir/module-setup.sh" \
    && grep -q 'inst_script .*/sbin/bunny-ram-progress' "$dir/module-setup.sh"; then
    pass "the module starts the watcher before udev and stops it before the system starts"
else
    fail "the module starts the watcher before udev and stops it before the system starts" "$(cat "$dir/module-setup.sh")"
fi

section "The self-test (a copy, the other entries, and the failure cases)"
out=$("$dir/ram-progress.sh" --self-test 2>&1); code=$?
status_is "the self-test passes" 0
expect "a copy shows how far it is, then that it's done" "✓ self-test: a copy shows how far it is, then that it's done"
expect "stopped right after the copy, it still says done" "✓ self-test: stopped right after the copy (before its next look): it still says done"
expect "only plain ASCII on the screen" "✓ self-test: the screen only gets plain ASCII"
expect "the other entries print nothing" "✓ self-test: the other entries (no rd.live.ram) print nothing"
expect "rd.live.ram=0 prints nothing" "✓ self-test: rd.live.ram=0 prints nothing"
expect "too little memory gets a plain message" "✓ self-test: too little memory: a plain message, with what to pick instead"
expect "a copy that stops gets a plain message" "✓ self-test: a copy that stops: a plain message, then progress again when it moves"
expect "every line fits 80 columns" "✓ self-test: every line fits 80 columns"
refuse "no self-test failed" "✗ self-test"

section "What the screen shows (for the report)"
# A copy of a 900 MB image, as on the USB, in four steps.
fake="$dir/fake"
mkdir -p "$fake/run/initramfs/live/LiveOS" "$fake/proc"
echo "root=live:CDLABEL=BUNNY rd.live.image rd.overlay rd.live.ram=1 quiet" >"$fake/proc/cmdline"
printf 'MemTotal:       8000000 kB\n' >"$fake/proc/meminfo"
: >"$fake/console"
truncate -s 900M "$fake/run/initramfs/live/LiveOS/squashfs.img"
BUNNY_RAM_RUN="$fake/run" BUNNY_RAM_PROC="$fake/proc" BUNNY_RAM_CONSOLE="$fake/console" \
    BUNNY_RAM_TICK=0.1 "$dir/ram-progress.sh" &
pid=$!
for size in 0 360 720 900; do
    truncate -s "${size}M" "$fake/run/initramfs/squashed.img"
    sleep 0.5
done
sleep 1
if kill -0 "$pid" 2>/dev/null; then
    kill "$pid"
    fail "the watcher stops by itself once the copy is done" "it was still running"
else
    pass "the watcher stops by itself once the copy is done"
fi
screen=$(tr '\r' '\n' <"$fake/console" | grep -v '^ *$')
if printf '%s\n' "$screen" | grep -q '^Copying Bunny Linux into memory\.\.\. 40% (360 of 900 MB)'; then
    pass "it shows \"Copying Bunny Linux into memory... 40% (360 of 900 MB)\""
else
    fail "it shows \"Copying Bunny Linux into memory... 40% (360 of 900 MB)\"" "$screen"
fi
look "The screen during a copy (each update on its own line here): $(printf '%s\n' "$screen" | tr '\n' '|')"

# Too little memory: 1.5 GB for a 900 MB image (it needs 900 + 1024).
printf 'MemTotal:       1572864 kB\n' >"$fake/proc/meminfo"
rm -f "$fake/run/initramfs/squashed.img"
: >"$fake/console"
BUNNY_RAM_RUN="$fake/run" BUNNY_RAM_PROC="$fake/proc" BUNNY_RAM_CONSOLE="$fake/console" \
    BUNNY_RAM_TICK=0.1 BUNNY_RAM_GIVE_UP=30 "$dir/ram-progress.sh"
if grep -q 'This computer has 1536 MB; the copy needs about 1924 MB' "$fake/console"; then
    pass "too little memory: it says how much there is and how much the copy needs"
else
    fail "too little memory: it says how much there is and how much the copy needs" "$(cat "$fake/console")"
fi
look "The too-little-memory message: $(tr '\n' '|' <"$fake/console")"

rm -rf "$dir"
finish
