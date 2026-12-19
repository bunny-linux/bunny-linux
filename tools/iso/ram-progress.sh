#!/bin/sh
# Bunny Linux live USB: shows how far "run from memory" has got.
#
# The run-from-memory entry (rd.live.ram=1 in tools/iso/grub.cfg) has
# dracut copy the whole image (about 900 MB) from the USB into memory before
# anything else starts. The entry starts `quiet`, and dracut only notes the
# copy in the kernel's log, so the screen stayed blank the whole time: on a
# slow USB stick that's minutes of what looks exactly like a freeze. This
# runs in the background inside the startup image (the dracut module in
# tools/iso/dracut-ram-progress) and writes one calm line to the screen:
#
#   Copying Bunny Linux into memory... 40% (360 of 900 MB)
#
# and, when it can't go on, a plain message instead of a blank screen:
#   - not enough memory for the copy (dracut then stops at its rescue shell);
#   - the copy stops moving for a minute (a slow or failing USB).
#
# It only watches: it reads file sizes, never touches the copy, and does
# nothing at all unless the kernel line asks for rd.live.ram.
#
#   bunny-ram-progress               # what the startup image runs
#   tools/iso/ram-progress.sh --self-test
#
# The paths can be moved for the self-test: BUNNY_RAM_RUN (/run),
# BUNNY_RAM_PROC (/proc), BUNNY_RAM_CONSOLE (/dev/console), BUNNY_RAM_TICK
# (seconds between looks, 1), BUNNY_RAM_STALL (looks without progress
# before saying so, 60: a minute), BUNNY_RAM_GIVE_UP (looks before it
# stops watching, 3600: an hour).
#
# Only plain ASCII on the screen: the startup image has the kernel's own
# font, which has no "…".
set -u

run=${BUNNY_RAM_RUN:-/run}
proc=${BUNNY_RAM_PROC:-/proc}
console=${BUNNY_RAM_CONSOLE:-/dev/console}
tick=${BUNNY_RAM_TICK:-1}
stall=${BUNNY_RAM_STALL:-60}
give_up=${BUNNY_RAM_GIVE_UP:-3600}

# The value of a kernel option ("" when it's there without a value), or
# return 1 when it isn't there. The last one wins, as in dracut's getarg.
arg() {
    found=1
    value=""
    # shellcheck disable=SC2013 # the kernel line is words, on one line
    for word in $(cat "$proc/cmdline" 2>/dev/null); do
        case "$word" in
            "$1") found=0; value="" ;;
            "$1"=*) found=0; value="${word#*=}" ;;
        esac
    done
    printf '%s' "$value"
    return $found
}

# Like dracut's getargbool 0: on when given bare or as 1, y, yes or on.
wanted() {
    v=$(arg "$1") || return 1
    case "$v" in
        "" | 1 | y | yes | on | Y | YES | On | ON) return 0 ;;
        *) return 1 ;;
    esac
}

size_of() { stat -c %s -- "$1" 2>/dev/null || echo 0; }
mb() { echo $(($1 / 1048576)); }
say() { printf '%b' "$*" >>"$console" 2>/dev/null; }

# Memory in MB, from /proc/meminfo's MemTotal (in kB).
memory_mb() {
    while read -r key kb _; do
        if [ "$key" = "MemTotal:" ]; then echo $((kb / 1024)); return 0; fi
    done <"$proc/meminfo"
    echo 0
}

done_line() {
    say "\rCopying Bunny Linux into memory... done ($total_mb MB).      \n"
    say "Starting Bunny Linux. The USB can come out once it has started.\n"
}

# Stopped by the pre-pivot hook: the copy is over by then (dracut copies
# before it mounts the image), so a finished copy gets its "done" line and
# anything else ends the line where it was.
# shellcheck disable=SC2329 # called from the TERM trap
last_word() {
    trap - TERM
    if [ -e "$dest" ] && [ "$(size_of "$dest")" -ge "$total" ]; then
        done_line
    else
        say "\n"
    fi
}

watch_copy() {
    wanted rd.live.ram || return 0

    live_dir=$(arg rd.live.dir) || live_dir=""
    [ -n "$live_dir" ] || live_dir=LiveOS
    squash=$(arg rd.live.squashimg) || squash=""
    [ -n "$squash" ] || squash=squashfs.img
    minmem=$(arg rd.minmem) || minmem=""
    case "$minmem" in
        "" | *[!0-9]*) minmem=1024 ;; # not a number: dracut's own default
    esac

    # 1. Wait for dracut to find the USB and open the image on it.
    waited=0
    src=""
    dest=""
    while [ -z "$src" ]; do
        if [ -e "$run/initramfs/live/$live_dir/$squash" ]; then
            src="$run/initramfs/live/$live_dir/$squash"
            dest="$run/initramfs/squashed.img"
        elif [ -e "$run/initramfs/live/$live_dir/rootfs.img" ]; then
            src="$run/initramfs/live/$live_dir/rootfs.img"
            dest="$run/initramfs/rootfs.img"
        else
            [ "$waited" -ge "$give_up" ] && return 0
            sleep "$tick"
            waited=$((waited + 1))
        fi
    done
    total=$(size_of "$src")
    [ "$total" -gt 0 ] || return 0
    total_mb=$(mb "$total")

    # 2. Enough memory? The same sum dracut makes (check_live_ram): the
    # image plus rd.minmem (1 GB unless the kernel line says otherwise).
    have=$(memory_mb)
    need=$((total_mb + minmem))
    if [ "$have" -gt 0 ] && [ "$have" -lt "$need" ]; then
        say "\n\nNot enough memory to run Bunny Linux from memory.\n"
        say "This computer has $have MB; the copy needs about $need MB\n"
        say "($total_mb MB for the image, $minmem MB to run).\n"
        say "Restart the computer (hold the power button) and pick\n"
        say "\"Install Bunny Linux\" instead: it runs from the USB, so keep\n"
        say "the USB plugged in until the install is done.\n\n"
        return 0
    fi

    # 3. Watch the copy grow.
    shown=-1
    still=0
    warned=0
    last=-1
    waited=0
    # dracut can finish the copy and reach the system's start within one
    # look (seen in the ISO workflow's VM), and the pre-pivot hook then
    # stops this watcher: on that signal, say where the copy got to first.
    trap 'last_word; exit 0' TERM
    while :; do
        now=$(size_of "$dest")
        if [ -e "$dest" ] && [ "$now" -ge "$total" ]; then
            done_line
            return 0
        fi
        if [ -e "$dest" ]; then
            percent=$((now * 100 / total))
            if [ "$percent" != "$shown" ]; then
                if [ "$warned" = 1 ]; then
                    # It moved again after the warning: start a fresh line.
                    say "\n"
                    warned=0
                fi
                say "\rCopying Bunny Linux into memory... $percent% ($(mb "$now") of $total_mb MB)  "
                shown=$percent
            fi
            if [ "$now" = "$last" ]; then
                still=$((still + 1))
            else
                still=0
            fi
            last=$now
            if [ "$still" -ge "$stall" ] && [ "$warned" = 0 ]; then
                say "\n\nThe copy hasn't moved for a minute ($(mb "$now") of $total_mb MB).\n"
                say "The USB may be slow or failing. Keep waiting, or restart and\n"
                say "pick \"Install Bunny Linux\" instead. If it happens every time,\n"
                say "write the USB again (the Guide: Installing, step 2).\n"
                warned=1
                shown=-1
            fi
        fi
        [ "$waited" -ge "$give_up" ] && return 0
        sleep "$tick"
        waited=$((waited + 1))
    done
}

# ------------------------------------------------------------- self-test --
self_test() {
    here=$(cd "$(dirname "$0")" && pwd)
    me="$here/$(basename "$0")"
    dir=$(mktemp -d) || exit 2
    trap 'rm -rf "$dir"' EXIT
    bad=0
    ok() { echo "✓ self-test: $1"; }
    no() { echo "✗ self-test: $1"; [ -n "${2:-}" ] && printf '    %s\n' "$2"; bad=1; }

    # A fake /run and /proc for one case: setup <case> <cmdline> <memory kB>
    setup() {
        c="$dir/$1"
        mkdir -p "$c/run/initramfs/live/LiveOS" "$c/proc"
        printf '%s\n' "$2" >"$c/proc/cmdline"
        printf 'MemTotal:       %s kB\nMemFree:        1000 kB\n' "$3" >"$c/proc/meminfo"
        : >"$c/console"
    }
    watcher() { # watcher <case>, in the background; its pid in $pid
        BUNNY_RAM_RUN="$c/run" BUNNY_RAM_PROC="$c/proc" BUNNY_RAM_CONSOLE="$c/console" \
            BUNNY_RAM_TICK=${tick_s:-0.1} BUNNY_RAM_STALL=${stall_ticks:-20} BUNNY_RAM_GIVE_UP=300 \
            sh "$me" &
        pid=$!
    }
    wait_for() { # wait_for <seconds>: until the watcher ends; 1 if it didn't
        i=0
        while kill -0 "$pid" 2>/dev/null; do
            [ "$i" -ge $(($1 * 10)) ] && return 1
            sleep 0.1
            i=$((i + 1))
        done
        return 0
    }
    # The image dracut copies: 100 MB, as a sparse file (only its size counts).
    image() { truncate -s 100M "$c/run/initramfs/live/LiveOS/squashfs.img"; }
    grow() { # grow <MB>...: the copy, a step every 0.3 s
        for step in "$@"; do
            truncate -s "${step}M" "$c/run/initramfs/squashed.img"
            sleep 0.3
        done
    }

    # 1. The copy goes through: progress, then done.
    setup copy "BOOT_IMAGE=/boot/vmlinuz root=live:CDLABEL=BUNNY rd.live.image rd.overlay rd.live.ram=1 quiet" 8000000
    watcher
    sleep 0.3
    image
    grow 0 20 40 70 100
    if wait_for 5; then
        out=$(tr '\r' '\n' <"$c/console")
        if printf '%s\n' "$out" | grep -q '^Copying Bunny Linux into memory\.\.\. 40% (40 of 100 MB)' \
            && printf '%s\n' "$out" | grep -q 'Copying Bunny Linux into memory\.\.\. done (100 MB)' \
            && printf '%s\n' "$out" | grep -q 'The USB can come out once it has started'; then
            ok "a copy shows how far it is, then that it's done"
        else
            no "a copy shows how far it is, then that it's done" "it printed: $out"
        fi
        if LC_ALL=C grep -q '[^ -~[:space:]]' "$c/console"; then
            no "the screen only gets plain ASCII (the startup image's font has no more)" "$(cat "$c/console")"
        else
            ok "the screen only gets plain ASCII (the startup image's font has no more)"
        fi
    else
        kill "$pid" 2>/dev/null
        no "a copy shows how far it is, then that it's done" "it was still watching after the copy ended"
    fi

    # dracut finishes the copy and starts the system within one look, so
    # the pre-pivot hook stops the watcher before it sees 100%: it still
    # says "done" (seen in the ISO workflow, December 19).
    setup fast "root=live:CDLABEL=BUNNY rd.live.image rd.overlay rd.live.ram=1 quiet" 8000000
    image
    tick_s=3 watcher
    sleep 0.5
    truncate -s 50M "$c/run/initramfs/squashed.img"
    sleep 3.2
    truncate -s 100M "$c/run/initramfs/squashed.img"
    sleep 0.3
    kill -TERM "$pid" 2>/dev/null
    if wait_for 5 && tr '\r' '\n' <"$c/console" | grep -q 'Copying Bunny Linux into memory\.\.\. done (100 MB)'; then
        ok "stopped right after the copy (before its next look): it still says done"
    else
        kill -9 "$pid" 2>/dev/null
        no "stopped right after the copy (before its next look): it still says done" "$(tr '\r' '\n' <"$c/console")"
    fi

    # 2. The other entries: no rd.live.ram, so nothing at all is printed.
    setup other "root=live:CDLABEL=BUNNY rd.live.image rd.overlay quiet" 8000000
    image
    watcher
    if wait_for 3 && [ ! -s "$c/console" ]; then
        ok "the other entries (no rd.live.ram) print nothing"
    else
        kill "$pid" 2>/dev/null
        no "the other entries (no rd.live.ram) print nothing" "$(cat "$c/console")"
    fi
    setup off "root=live:CDLABEL=BUNNY rd.live.image rd.live.ram=0 quiet" 8000000
    image
    watcher
    if wait_for 3 && [ ! -s "$c/console" ]; then
        ok "rd.live.ram=0 prints nothing"
    else
        kill "$pid" 2>/dev/null
        no "rd.live.ram=0 prints nothing" "$(cat "$c/console")"
    fi

    # 3. The failure cases.
    # Not enough memory: 600 MB, and the copy needs 100 + 1024.
    setup small "root=live:CDLABEL=BUNNY rd.live.image rd.live.ram=1 quiet" 614400
    image
    watcher
    if wait_for 3 && grep -q 'Not enough memory to run Bunny Linux from memory' "$c/console" \
        && grep -q 'This computer has 600 MB; the copy needs about 1124 MB' "$c/console" \
        && grep -q 'pick$' "$c/console" && grep -q '"Install Bunny Linux" instead' "$c/console"; then
        ok "too little memory: a plain message, with what to pick instead"
    else
        kill "$pid" 2>/dev/null
        no "too little memory: a plain message, with what to pick instead" "$(cat "$c/console")"
    fi

    # The copy stops halfway (a failing USB): it says so, and goes on
    # showing progress if the copy moves again.
    setup stuck "root=live:CDLABEL=BUNNY rd.live.image rd.live.ram yes quiet" 8000000
    image
    stall_ticks=5 watcher
    grow 0 30 50 50 50 50 50 50 50 50 80 100
    if wait_for 5; then
        out=$(tr '\r' '\n' <"$c/console")
        if printf '%s\n' "$out" | grep -q "The copy hasn't moved for a minute (50 of 100 MB)" \
            && printf '%s\n' "$out" | grep -q 'The USB may be slow or failing' \
            && printf '%s\n' "$out" | grep -q '^Copying Bunny Linux into memory\.\.\. 80% (80 of 100 MB)' \
            && printf '%s\n' "$out" | grep -q 'done (100 MB)'; then
            ok "a copy that stops: a plain message, then progress again when it moves"
        else
            no "a copy that stops: a plain message, then progress again when it moves" "it printed: $out"
        fi
    else
        kill "$pid" 2>/dev/null
        no "a copy that stops: a plain message, then progress again when it moves" "it was still watching"
    fi

    # Every line fits an 80-column screen.
    long=$(cat "$dir"/*/console | tr '\r' '\n' | awk 'length > 80')
    if [ -z "$long" ]; then
        ok "every line fits 80 columns"
    else
        no "every line fits 80 columns" "$long"
    fi

    if [ "$bad" = 0 ]; then
        echo "✓ The run-from-memory progress line works."
        return 0
    fi
    return 1
}

case "${1:-}" in
    --self-test) self_test; exit $? ;;
    "") watch_copy; exit 0 ;;
    *) echo "Usage: $0 [--self-test]" >&2; exit 2 ;;
esac
