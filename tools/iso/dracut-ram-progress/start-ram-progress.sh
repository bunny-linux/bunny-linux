#!/bin/sh
# dracut pre-udev hook (sourced by dracut's init): start the progress line
# for the run-from-memory entry. The watcher itself does nothing unless the
# kernel line has rd.live.ram.
if getargbool 0 rd.live.ram; then
    /sbin/bunny-ram-progress </dev/null >/dev/null 2>&1 &
    echo $! >/run/bunny-ram-progress.pid
fi
