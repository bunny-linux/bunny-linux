#!/bin/sh
# dracut pre-pivot hook (sourced by dracut's init): the system is about to
# start, so the progress line's watcher stops if it's still running. It
# normally ends by itself once the copy is done, but dracut can get here
# within a second of the copy, before the watcher's next look: on the
# signal it prints its "done" line, so give it a moment (it may be in the
# middle of a one-second sleep).
if [ -s /run/bunny-ram-progress.pid ]; then
    ram_progress_pid="$(cat /run/bunny-ram-progress.pid)"
    if kill "$ram_progress_pid" 2>/dev/null; then
        for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
            kill -0 "$ram_progress_pid" 2>/dev/null || break
            sleep 0.1
        done
    fi
    rm -f /run/bunny-ram-progress.pid
    unset ram_progress_pid
fi
