#!/bin/sh
# schedule: daytime
# failure case: the power goes at a random second of `bunny apply`, three
#   times in a row; after each cut the system must start, its disk must have
#   no btrfs errors, bunny's note and `bunny status` must agree, and in the
#   end the same command must finish the switch
#
# Power cuts at random moments (the fixes-only week, fix 19; a daytime
# round, after power-cut-switch.sh, fix 15). power-cut-switch.sh cuts at two
# chosen moments (emerge installing, the boot files being written); this one
# lets chance pick, so over many days the cuts land in every part of a
# switch: the snapshot, the files bunny writes, emerge, the services, the
# boot files, the tidying at the end.
#
# One round:
#   1. Go goes into the config, `bunny apply` starts, and the power goes at a
#      random second of it.
#   2. and 3. The VM starts again and is checked; the same `bunny apply`
#      starts again, and the power goes again at another random second.
#   4. The VM starts again and is checked, and the same command runs to the
#      end: it must finish, and the system must match the config.
# If an apply ends before its moment came, the round notes how long it took,
# takes Go back out of the config (a removal is a switch too) and tries
# again, its moment now within that time.
#
# Each cut's moment is written down (seconds into the apply, and what bunny
# and emerge were doing), and the round's last LOOK line gives them as
# CUT_AT='<s1> <s2> <s3>', which picks the same moments when the test is run
# by hand in the VM (the runner doesn't pass it on).
#
# How the power is cut: as in power-cut-switch.sh (docs/VM-TESTS.md, "Power
# cuts"). The test leaves ~/after-power-cut.sh and ends; tools/test-prs.sh
# ends the VM's QEMU with kill -9, starts the same disk again and runs that
# script, which calls this file again with PHASE set. Everything the next
# phase needs travels in that script, never on the VM's disk, whose last
# writes the cut may well have thrown away. A runner that can't cut the
# power kills bunny instead (kill -9), which checks bunny's note and words
# but not the disk after a real cut.
#
# A daytime test: three cuts and four applies of Go take 30 to 60 minutes,
# so the nightly run of main leaves it out unless it's named
# (tools/test-prs.sh --main power-cuts-random).
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

PHASE="${PHASE:-1}"
CUTS_IN_A_ROUND=3
NOTE=/var/lib/bunny/unfinished.toml
# The first apply's moment is picked within this many seconds, until an
# apply that ran to its end shows how long one takes. Ten minutes, because
# a switch that installs Go on the test VM can take that long (syncing,
# downloading, emerge, the boot files), and a smaller number would never
# cut near its end.
FIRST_LIMIT=600

boot_id() { cat /proc/sys/kernel/random/boot_id; }
snapshots() { doas ls /.snapshots 2>/dev/null | grep -c '^bunny-[0-9-]*$'; }
sum() { if [ -e "$1" ]; then md5sum "$1" | cut -d' ' -f1; else echo missing; fi; }
btrfs_errors() { doas dmesg 2>/dev/null | grep -i -E 'btrfs.*(error|corrupt|csum failed)' | tail -n 5; }
has_go() { grep -q '"dev-lang/go"' "$HOME/bunny.toml"; }

# A whole number from 1 to $1, from the kernel's random numbers.
random_up_to() {
    r=$(od -An -N2 -tu2 /dev/urandom | tr -d ' ')
    echo $((r % $1 + 1))
}

# The moment for cut $1, in seconds into the apply: the one CUT_AT names
# (to repeat a round), or a random one within $2 seconds.
moment_for() {
    # shellcheck disable=SC2086 # one moment per word
    given=$(printf '%s\n' ${CUT_AT:-} | sed -n "${1}p")
    case "$given" in
        '' | *[!0-9]*) random_up_to "$2" ;;
        *) echo "$given" ;;
    esac
}

# Puts Go in the config, or takes it out: either way the next apply has a
# switch to make.
toggle_go() {
    if has_go; then
        sed -i '/^  "dev-lang\/go",$/d' "$HOME/bunny.toml"
    else
        sed -i '/^packages = \[/a\  "dev-lang/go",' "$HOME/bunny.toml"
    fi
}

# Starts `bunny apply` in its own process group, answering y to everything
# (the plan, emerge's list, the cleanup), with nothing of it keeping SSH's
# output open (the runner's SSH would wait for it, and the cut would come
# too late). Its output goes to /var/tmp/apply.out, its exit status to
# /var/tmp/apply.code when it ends.
apply_in_background() {
    rm -f /var/tmp/apply.out /var/tmp/apply.code
    log_start=$(doas sh -c 'wc -l < /var/log/emerge.log' 2>/dev/null || echo 0)
    (
        printf 'y\ny\ny\ny\n' | setsid "$BUNNY" apply bunny.toml >/var/tmp/apply.out 2>&1
        echo $? >/var/tmp/apply.code
    ) </dev/null >/dev/null 2>&1 &
}

# What bunny and emerge were doing just now, in one short line. Only
# emerge.log's lines from this apply count, not an earlier one's.
doing_now() {
    said=$(grep -v '^[[:space:]]*$' /var/tmp/apply.out 2>/dev/null | tail -n 1 | tr -d '\r' | cut -c1-70)
    emerged=$(doas tail -n "+$((log_start + 1))" /var/log/emerge.log 2>/dev/null | tail -n 1 | cut -d: -f2- | sed 's/^ *//' | cut -c1-60)
    printf 'bunny: %s / emerge.log: %s' "${said:-nothing yet}" "${emerged:-nothing from this apply yet}"
}

# How long an apply of this kind took when one ran to its end: adding Go
# (ADD_SECS) or taking it out (REMOVE_SECS), the other kind if this one
# hasn't been seen, or FIRST_LIMIT. Kept apart because adding takes far
# longer: one limit for both put every cut in the first seconds of an add
# (the PR's first run, December 25: all three in "Asking Portage").
limit_now() {
    if has_go; then echo "${ADD_SECS:-${REMOVE_SECS:-$FIRST_LIMIT}}"
    else echo "${REMOVE_SECS:-${ADD_SECS:-$FIRST_LIMIT}}"; fi
}

# Words that can go into the script the runner keeps: no quotes, no
# backslashes, no new lines.
plain() { printf '%s' "$1" | tr -d "'\"\\\\\`\$" | tr '\n' ' '; }

# Starts the same apply and cuts the power $1 (1 to 3) at a random second
# of it. An apply that ends first is noted, Go is toggled, and it tries
# again, its moment now within the time the last apply of that kind took.
# The first apply that adds Go also downloads it, so the next one is much
# shorter (50 s, then 14 s on the test machine, December 25): that's why
# it learns from every apply and tries up to six times. When none is long
# enough, nothing was tested: a NOT TESTED line, not a FAIL, because bunny
# did nothing wrong.
apply_and_cut() {
    n=$1
    try=1
    while :; do
        limit=$(limit_now)
        at=$(moment_for "$n" "$limit")
        apply_in_background
        s=0
        while [ "$s" -lt "$at" ] && [ ! -s /var/tmp/apply.code ]; do
            sleep 1
            s=$((s + 1))
        done
        if [ ! -s /var/tmp/apply.code ]; then
            doing=$(doing_now)
            look "Cut $n comes $at seconds into bunny apply (picked from 1 to $limit; $doing)"
            doas test -f "$NOTE" && note="the note was there" || note="no note yet"
            CUTS="${CUTS:+$CUTS; }cut $n at ${at}s, $note ($(plain "$doing"))"
            cut_power "$((n + 1))"
        fi
        # It ended before its moment.
        out=$(cat /var/tmp/apply.out)
        code=$(cat /var/tmp/apply.code)
        if [ "$code" != 0 ]; then
            fail "bunny apply works (before cut $n came)" "it ended with exit $code after about $s seconds"
            show
            finish
        fi
        look "bunny apply finished after about $s seconds, before cut $n's moment ($at s): Go is toggled and it starts again"
        # An apply that ran to its end must leave what the end of the round
        # checks: no note, and Go there exactly when the config lists it.
        # Checked here too, because the toggling that follows can hide it:
        # the next switch clears a leftover note (the run of December 28,
        # 13:50 UTC passed with a cut during the removal for that reason).
        finished_whole "the apply that finished before cut $n"
        if [ "$s" -gt 1 ]; then
            if has_go; then ADD_SECS=$s; else REMOVE_SECS=$s; fi
        fi
        CUT_AT=""
        try=$((try + 1))
        if [ "$try" -gt 6 ]; then
            look "NOT TESTED: six applies in a row ended before their moment, so cut $n never came (the last took about $s seconds)"
            finish
        fi
        toggle_go
    done
}

# After an apply that ran to its end ($1 names it): bunny's note is gone
# and Go is installed exactly when the config lists it. A cut while Go was
# being removed breaks both until fix 44 (daily/finish-unfinished-removal).
finished_whole() {
    if doas test -e "$NOTE"; then
        fail "$1 left no note behind" "the note is still there, so bunny status keeps saying a switch didn't finish (after a cut while Go was being removed, that's fix 44)"
    else
        pass "$1 left no note behind"
    fi
    if has_go; then
        command -v go >/dev/null 2>&1 && pass "$1: Go is installed, as the config says" ||
            fail "$1: Go is installed, as the config says"
    else
        command -v go >/dev/null 2>&1 && fail "$1: Go is gone, as the config says" "go is still there (fix 44, if a cut came while Go was being removed)" ||
            pass "$1: Go is gone, as the config says"
    fi
}

# The power cut, or (on a runner that can't) bunny killed in its place.
# $1 is the next phase. What that phase needs is written into the script
# the runner keeps, each setting in single quotes.
cut_power() {
    next=$1
    settings="BOOT_BEFORE='$(boot_id)' SNAPS_BEFORE='$SNAPS_BEFORE' TOML_SUM='$(sum "$HOME/bunny.toml")' ADD_SECS='${ADD_SECS:-}' REMOVE_SECS='${REMOVE_SECS:-}' CUT_AT='$(plain "${CUT_AT:-}")' MOMENTS='${MOMENTS:+$MOMENTS }$at' CUTS='$CUTS'"
    if [ -e "$HOME/.bunny-runner-cuts-power" ]; then
        # shellcheck disable=SC2016 # $HOME is for the script, not now
        printf '%s PHASE=%s exec sh "$HOME/power-cuts-random.sh"\n' "$settings" "$next" >"$HOME/after-power-cut.sh"
        look "The runner cuts the power now (kill -9 of the VM), then starts it again"
        finish
    fi
    look "This runner can't cut the power: bunny itself is killed instead (kill -9), which checks its note and words but not the disk after a real cut"
    pid=$(pgrep -o -f "apply bunny.toml" || true)
    if [ -n "$pid" ]; then
        pgid=$(ps -o pgid= -p "$pid" | tr -d ' ')
        doas kill -KILL -- "-$pgid"
    fi
    sleep 3
    eval "env $settings PHASE=$next sh \"\$0\""
    exit $?
}

# The checks after every cut: it started, the disk is whole, and bunny's
# note and `bunny status` agree on whether a switch didn't finish.
after_the_cut() {
    section "The system started again after cut $((PHASE - 1))"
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
    [ "$(sum "$HOME/bunny.toml")" = "${TOML_SUM:-}" ] && pass "bunny.toml is exactly as you left it" ||
        fail "bunny.toml is exactly as you left it" "it changed"
    if [ "$(snapshots)" -ge "${SNAPS_BEFORE:-0}" ]; then
        pass "no saved generation went missing"
    else
        fail "no saved generation went missing" "${SNAPS_BEFORE:-?} before the round, $(snapshots) now"
    fi

    b status bunny.toml
    refuse "bunny status doesn't panic" "panicked at"
    if doas test -e "$NOTE"; then
        # A note that's there but can't be read would hide the warning:
        # status treats an unreadable note as none.
        if doas grep -q 'what = "switch"' "$NOTE" 2>/dev/null; then
            pass "bunny's note survived the cut whole"
        else
            fail "bunny's note survived the cut whole" "$(doas stat -c '%s bytes' "$NOTE"): $(doas head -c 200 "$NOTE" 2>&1)"
        fi
        expect "status says a switch didn't finish" "Unfinished    a switch didn't finish"
        expect "it says bunny itself was stopped" "bunny itself was stopped (closed, killed, or power lost)."
        expect "it says how to finish it, on its own line" "                  doas bunny switch"
        expect "it says how to undo it, on its own line" "                  doas bunny rollback"
        refuse "it doesn't think the switch is still running" "is running right now"
    else
        look "No note after this cut: it came before bunny started changing anything, or after it was done"
        refuse "status doesn't say a switch didn't finish" "Unfinished"
    fi
}

# ---------------------------------------------------------------------------
phase_1() {
    config
    sed -i '/^packages = \[/a\  "dev-lang/go",' bunny.toml
    has_go && pass "the config now lists Go" ||
        fail "the config now lists Go" "the sed didn't add it"
    [ -n "${CUT_AT:-}" ] && look "Repeating the moments CUT_AT=$CUT_AT"
    SNAPS_BEFORE=$(snapshots)
    CUTS=""
    section "The power goes at a random second of bunny apply"
    apply_and_cut 1
}

phase_cut_again() {
    after_the_cut
    section "The same command, and the power goes again"
    apply_and_cut "$PHASE"
}

phase_last() {
    after_the_cut

    section "The same command finishes the switch"
    ANSWERS=$(printf 'y\ny\ny\ny') b apply bunny.toml
    status_is "bunny apply finishes" 0
    refuse "the lock wasn't left held" "Another bunny command is changing this system"
    refuse "no panic" "panicked at"
    # A cut while Go was being taken out leaves the note behind until fix 44
    # (daily/finish-unfinished-removal) is merged; the hint says so, so a red
    # result there doesn't send anyone looking for a new bug.
    doas test -e "$NOTE" && fail "bunny's note is gone" "it's still there (after a cut while Go was being removed, that's fix 44, daily/finish-unfinished-removal)" ||
        pass "bunny's note is gone"
    b diff bunny.toml
    status_is "the system matches the config (bunny diff finds nothing)" 0
    if has_go; then
        command -v go >/dev/null 2>&1 && pass "Go is installed, as the config says" ||
            fail "Go is installed, as the config says"
        grep -q 'dev-lang/go' "$HOME/bunny.lock" 2>/dev/null && pass "bunny.lock records Go" ||
            fail "bunny.lock records Go" "$(ls -l "$HOME/bunny.lock" 2>&1)"
    else
        command -v go >/dev/null 2>&1 && fail "Go is gone, as the config says" "go is still there" ||
            pass "Go is gone, as the config says"
    fi
    b status bunny.toml
    refuse "status no longer says Unfinished" "Unfinished"
    errors=$(btrfs_errors)
    [ -z "$errors" ] && pass "still no btrfs errors" || fail "still no btrfs errors" "$errors"

    section "When the cuts came"
    printf '%s\n' "$CUTS" | tr ';' '\n' | sed 's/^ */      | /'
    look "The cuts came at: $(printf '%s' "$MOMENTS" | sed 's/ /, /g') seconds into each apply. To try the same moments by hand in a fresh test VM (bunny is killed there instead of the power being cut): CUT_AT='$MOMENTS' sh power-cuts-random.sh"
    finish
}

case "$PHASE" in
    1) phase_1 ;;
    [2-9])
        if [ "$PHASE" -le "$CUTS_IN_A_ROUND" ]; then phase_cut_again; else phase_last; fi
        ;;
    *) fail "a known phase" "PHASE=$PHASE"; finish ;;
esac
