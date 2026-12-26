#!/bin/sh
# Power cut in the middle of a switch (the fixes-only week, fix 15). The
# power goes while `bunny apply` installs a package; the VM starts again,
# `bunny status` says the switch didn't finish, and nothing on the disk is
# broken. Then the power goes again while that same command writes the
# boot files (the boot menu, or a startup image); the VM must still start
# from them, and the third `bunny apply` finishes the job.
# failure case: the power cut while the boot menu or a startup image is
#   being written (both live outside the snapshot); the system must still
#   start from them, and the same command must finish the switch
#
# How the power is cut: the test leaves ~/after-power-cut.sh and ends;
# tools/test-prs.sh ends the VM's QEMU with kill -9 (no shutdown, nothing
# the VM held in memory is written out), starts the same disk again and
# runs that script, which calls this file again with PHASE set. A runner
# from before this test (its tools/test-prs.sh comes from main) can't cut
# the power: then bunny itself is killed (kill -9) at the same moments, in
# one go, which checks bunny's note and words but not the disk after a cut.
# The VM is thrown away after the test, so nothing is tidied at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

PHASE="${PHASE:-1}"
NOTE=/var/lib/bunny/unfinished.toml
MENU=/boot/grub/bunny.cfg
GRUB_CFG=/boot/grub/grub.cfg

boot_id() { cat /proc/sys/kernel/random/boot_id; }
snapshots() { doas ls /.snapshots 2>/dev/null | grep -c '^bunny-[0-9-]*$'; }
sum() { if [ -e "$1" ]; then doas md5sum "$1" | cut -d' ' -f1; else echo missing; fi; }
emerge_log_lines() { doas sh -c 'wc -l < /var/log/emerge.log' 2>/dev/null || echo 0; }
# What emerge.log says since line $1.
emerge_log_since() { doas tail -n "+$(($1 + 1))" /var/log/emerge.log 2>/dev/null; }
# The boot files, as one line that changes when bunny, grub-mkconfig or
# dracut writes one (a new file each time: the inode changes even when
# FAT's two-second clock doesn't). The startup images count because the
# test VM's boot menu may not be bunny's (no undo entry there), while a
# switch still rebuilds its startup image (the console font, the
# microcode): dracut's staged .bunny-new file appearing counts too.
boot_files() { doas sh -c "ls -d $MENU $GRUB_CFG /boot/initramfs-* 2>/dev/null"; }
menu_stamp() { boot_files | xargs -r doas stat -c '%n %i %Y %s' 2>/dev/null | tr '\n' ' '; }
# Which boot file is new or changed since the stamp $1.
changed_file() {
    for f in $(boot_files); do
        printf '%s' "$1" | grep -qF "$(doas stat -c '%n %i %Y %s' "$f" 2>/dev/null)" || { echo "$f"; return; }
    done
    echo "(one went away)"
}
btrfs_errors() { doas dmesg 2>/dev/null | grep -i -E 'btrfs.*(error|corrupt|csum failed)' | tail -n 5; }

# Starts `bunny apply` in its own process group, answering y to everything
# (the plan, emerge's list, the cleanup). $1 names its output file. Nothing
# of it keeps SSH's output open: otherwise the runner's SSH would wait for
# the apply to end before the test counts as done, and the cut would come
# too late.
apply_in_background() {
    rm -f "/var/tmp/$1.out" "/var/tmp/$1.code"
    (
        printf 'y\ny\ny\ny\n' | setsid "$BUNNY" apply bunny.toml >"/var/tmp/$1.out" 2>&1
        echo $? >"/var/tmp/$1.code"
    ) </dev/null >/dev/null 2>&1 &
}

# The power cut, or (on an older runner) bunny killed in its place.
# $1 is the next phase; the rest are settings for it, carried in the
# script the runner keeps (not on the disk that's about to lose power).
cut_power() {
    next=$1
    shift
    if [ -e "$HOME/.bunny-runner-cuts-power" ]; then
        {
            printf '%s ' "$@"
            # shellcheck disable=SC2016 # $HOME is for the script, not now
            printf 'BOOT_BEFORE=%s PHASE=%s exec sh "$HOME/power-cut-switch.sh"\n' "$(boot_id)" "$next"
        } >"$HOME/after-power-cut.sh"
        look "The runner cuts the power now (kill -9 of the VM), then starts it again: the checks after the cut follow"
        finish
    fi
    look "This runner can't cut the power yet (its tools/test-prs.sh comes from main and is older than this test): bunny itself is killed instead (kill -9), which checks its note and words but not the disk after a real cut"
    pid=$(pgrep -o -f "apply bunny.toml" || true)
    if [ -n "$pid" ]; then
        pgid=$(ps -o pgid= -p "$pid" | tr -d ' ')
        doas kill -KILL -- "-$pgid"
    fi
    sleep 3
    # The same file again, as the runner would run it, in this process.
    env "$@" BOOT_BEFORE="$(boot_id)" PHASE="$next" sh "$0"
    exit $?
}

# The checks every start after a cut begins with.
started_again() {
    section "The system started again after the power cut"
    pass "the VM answered again"
    if [ "$(boot_id)" != "${BOOT_BEFORE:-}" ]; then
        pass "it's a new start (the power really went)"
    else
        look "Same start as before (bunny was killed, the power wasn't cut)"
    fi
    errors=$(btrfs_errors)
    [ -z "$errors" ] && pass "the disk came back without errors (no btrfs errors in dmesg)" ||
        fail "the disk came back without errors" "$errors"
    if pgrep -f "apply bunny.toml" >/dev/null 2>&1; then
        fail "no bunny apply is still running" "$(pgrep -a -f 'apply bunny.toml')"
    else
        pass "no bunny apply is still running"
    fi
}

# ---------------------------------------------------------------------------
phase_1() {
    config
    # One small change: Go. It's a big download and a big install, so there's
    # time to cut the power while emerge installs it (the Ctrl+C test's choice).
    sed -i '/^packages = \[/a\  "dev-lang/go",' bunny.toml
    grep -q '"dev-lang/go"' bunny.toml && pass "the config now lists Go" ||
        fail "the config now lists Go" "the sed didn't add it"
    look "/boot/grub is on $(findmnt -n -o FSTYPE --target /boot/grub 2>/dev/null || echo '?') (FAT on a Bunny install: where a file can wait in memory)"

    section "The power goes while bunny apply installs"
    snaps=$(snapshots)
    lock=$(sum "$HOME/bunny.lock")
    toml=$(sum "$HOME/bunny.toml")
    lines=$(emerge_log_lines)
    apply_in_background apply-1
    # Wait for emerge to start on Go, then for it to start copying it into
    # place ("Merging"); cut then, or after a minute if that never shows.
    i=0
    while [ $i -lt 900 ] && ! emerge_log_since "$lines" | grep -q '>>> emerge ('; do
        [ -s /var/tmp/apply-1.code ] && break
        sleep 1
        i=$((i + 1))
    done
    i=0
    while [ $i -lt 60 ] && ! emerge_log_since "$lines" | grep -q '=== (.*Merging'; do
        sleep 1
        i=$((i + 1))
    done
    if [ -s /var/tmp/apply-1.code ]; then
        out=$(cat /var/tmp/apply-1.out)
        fail "the apply was still running when the power went" "it had already ended (exit $(cat /var/tmp/apply-1.code))"
        show
        finish
    fi
    if emerge_log_since "$lines" | grep -q '>>> emerge ('; then
        pass "emerge was installing (Go or what it needs) when the power went"
    else
        fail "emerge was installing (Go or what it needs) when the power went" "emerge didn't start within 15 minutes"
        finish
    fi
    look "emerge.log's last line before the cut: $(emerge_log_since "$lines" | tail -n 1 | cut -d: -f2- | cut -c1-90)"
    doas test -f "$NOTE" && pass "bunny's note says a switch is under way" ||
        fail "bunny's note says a switch is under way" "no $NOTE yet"
    cut_power 2 SNAPS_BEFORE="$snaps" LOCK_SUM="$lock" TOML_SUM="$toml"
}

# ---------------------------------------------------------------------------
phase_2() {
    started_again

    section "bunny status says the switch didn't finish"
    b status bunny.toml
    expect "it names the switch that didn't finish" "Unfinished    a switch didn't finish"
    expect "it says what it was doing" "It was doing: + go"
    expect "it says bunny itself was stopped" "bunny itself was stopped (closed, killed, or power lost)."
    expect "it says how to finish it, on its own line" "                  doas bunny switch"
    expect "it says how to undo it, on its own line" "                  doas bunny rollback"
    refuse "it doesn't say all is in order" "Everything is in order."
    refuse "it doesn't think the switch is still running" "is running right now"
    refuse "no panic" "panicked at"
    printf '%s\n' "$out" | sed -n '/Unfinished/,/^[^ ]/p' | sed '$!b; /^[^ ]/d' | sed 's/^/      | /'
    look "Read the Unfinished lines above: after a power cut, do they say plainly what happened and what to do?"

    section "Nothing that should stay was lost or half-written"
    if [ "$(snapshots)" -gt "${SNAPS_BEFORE:-0}" ]; then
        pass "the snapshot from before the switch is there (the way back)"
    else
        fail "the snapshot from before the switch is there (the way back)" \
            "snapshots: ${SNAPS_BEFORE:-?} before, $(snapshots) now"
    fi
    [ "$(sum "$HOME/bunny.lock")" = "${LOCK_SUM:-}" ] && pass "bunny.lock is exactly as before" ||
        fail "bunny.lock is exactly as before" "it changed"
    [ "$(sum "$HOME/bunny.toml")" = "${TOML_SUM:-}" ] && pass "bunny.toml is exactly as you left it" ||
        fail "bunny.toml is exactly as you left it" "it changed"
    if doas grep -q 'what = "switch"' "$NOTE" 2>/dev/null; then
        pass "bunny's note survived the cut whole"
    else
        fail "bunny's note survived the cut whole" "$(doas cat "$NOTE" 2>&1 | head -n 5)"
    fi
    # A staged file (.<name>.bunny-new) can stay after a cut: the file it was
    # going to replace is whole, and Portage skips hidden files.
    staged=$(doas find /etc/bunny /etc/portage /var/lib/bunny /boot -maxdepth 4 -name '.*.bunny-new' 2>/dev/null)
    [ -n "$staged" ] && look "Staged files left by the cut (harmless, the old files are whole): $(echo "$staged" | tr '\n' ' ')"

    section "The power goes again, while the same command writes the boot files"
    before=$(menu_stamp)
    apply_in_background apply-2
    i=0
    # Every 0.2 seconds, for up to 30 minutes (Go may be downloaded again).
    # bunny says it's rebuilding a startup image before dracut starts; dracut
    # builds the image elsewhere and writes it to /boot only at its end, so
    # waiting for the file alone came after the switch's last step in three
    # runs out of three (December 24). The line comes first.
    boot_step() {
        [ "$(menu_stamp)" != "$before" ] ||
            grep -q -e 'Rebuilding the startup image' -e 'Adding the undo step' /var/tmp/apply-2.out 2>/dev/null
    }
    while [ $i -lt 9000 ] && ! boot_step && [ ! -s /var/tmp/apply-2.code ]; do
        sleep 0.2
        i=$((i + 1))
    done
    out=$(cat /var/tmp/apply-2.out 2>/dev/null)
    if boot_step; then
        pass "the second bunny apply got as far as the boot files"
        if [ "$(menu_stamp)" != "$before" ]; then
            look "What changed first: $(changed_file "$before")"
        else
            look "bunny had said it was rebuilding a startup image; no boot file had changed yet"
        fi
        printf '%s\n' "$out" | tail -n 6 | sed 's/^/      | /'
        look "What bunny apply had printed when the power went (above)"
        cut_power 3
    fi
    if [ -s /var/tmp/apply-2.code ]; then
        code=$(cat /var/tmp/apply-2.code)
        fail "the second bunny apply got as far as the boot files" "it ended (exit $code) without writing the boot menu or a startup image"
    else
        fail "the second bunny apply got as far as the boot files" "nothing in 30 minutes"
    fi
    show
    finish
}

# ---------------------------------------------------------------------------
phase_3() {
    started_again

    section "The boot files after the cut"
    # It started, so the menu worked. Each file is also whole: GRUB reads
    # bunny.cfg from grub.cfg, and a half-written one stops the menu there.
    for f in "$GRUB_CFG" "$MENU"; do
        doas test -e "$f" || continue
        if ! doas grep -q 'menuentry' "$f"; then
            fail "$f has its entries" "no menuentry in it ($(doas stat -c '%s bytes' "$f"))"
        elif command -v grub-script-check >/dev/null 2>&1; then
            said=$(doas grub-script-check "$f" 2>&1)
            [ -z "$said" ] && pass "$f is whole (grub-script-check)" ||
                fail "$f is whole (grub-script-check)" "$said"
        else
            pass "$f has its entries"
        fi
    done
    # A startup image that's half-written stops the start before anything
    # else; one that lsinitrd can read is whole. A leftover staged image
    # (.bunny-new) is harmless: it never took the real one's name.
    for img in /boot/initramfs-*.img; do
        [ -e "$img" ] || continue
        if doas lsinitrd "$img" >/dev/null 2>&1; then
            pass "$img is whole (lsinitrd reads it)"
        else
            fail "$img is whole (lsinitrd reads it)" "$(doas lsinitrd "$img" 2>&1 | tail -n 2)"
        fi
    done
    leftover=$(boot_files | grep 'bunny-new$')
    [ -n "$leftover" ] && look "A staged startup image the cut left behind (harmless, never used): $leftover"
    b status bunny.toml
    unfinished=""
    if printf '%s' "$out" | grep -q 'Unfinished'; then
        unfinished=1
        look "The cut came before the switch's end: status says $(printf '%s' "$out" | grep 'Unfinished' | sed 's/^ *//')"
    else
        look "The cut came after the switch's last step (status has no Unfinished line); the next apply has nothing left to do"
    fi

    section "The same command finishes the switch"
    ANSWERS=$(printf 'y\ny\ny') b apply bunny.toml
    status_is "bunny apply finishes" 0
    # The startup image is rebuilt near the switch's end, so the cut can come
    # just after the last step (once on the runner, December 24). Then there's
    # nothing left to finish, and bunny rightly says so.
    if [ -n "$unfinished" ]; then
        expect "it says the system matches the config" "This system now matches"
    else
        expect "it says there's nothing left to do" "This system already matches your config"
    fi
    refuse "the lock wasn't left held" "Another bunny command is changing this system"
    refuse "no panic" "panicked at"
    command -v go >/dev/null 2>&1 && pass "Go is installed" || fail "Go is installed"
    doas test -e "$NOTE" && fail "bunny's note is gone" "it's still there" ||
        pass "bunny's note is gone"
    b status bunny.toml
    refuse "status no longer says Unfinished" "Unfinished"
    expect "the last change is now this switch" "Last change   a switch"
    grep -q 'dev-lang/go' "$HOME/bunny.lock" 2>/dev/null && pass "bunny.lock now records Go" ||
        fail "bunny.lock now records Go" "$(ls -l "$HOME/bunny.lock" 2>&1)"
    errors=$(btrfs_errors)
    [ -z "$errors" ] && pass "still no btrfs errors" || fail "still no btrfs errors" "$errors"
    finish
}

case "$PHASE" in
    1) phase_1 ;;
    2) phase_2 ;;
    3) phase_3 ;;
    *) fail "a known phase" "PHASE=$PHASE"; finish ;;
esac
