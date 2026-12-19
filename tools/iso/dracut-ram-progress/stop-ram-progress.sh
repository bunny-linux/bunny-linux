#!/bin/sh
# dracut pre-pivot hook (sourced by dracut's init): the system is about to
# start, so the progress line's watcher stops if it's still running (it
# normally ends by itself once the copy is done).
if [ -s /run/bunny-ram-progress.pid ]; then
    kill "$(cat /run/bunny-ram-progress.pid)" 2>/dev/null
    rm -f /run/bunny-ram-progress.pid
fi
