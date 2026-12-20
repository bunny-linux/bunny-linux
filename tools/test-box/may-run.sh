#!/bin/sh
# May the daytime tests use this computer right now? Exit 0: yes. Exit 1: no.
# The test machine is the maintainer's own desktop, so the daytime runs step
# aside whenever it's being used (the maintainer, December 19):
#
#   - Paused by hand: `touch /var/tmp/bunny-tests-pause` pauses them for the
#     next 8 hours (touch it again to extend); `rm` it to let them run again.
#   - A game or a heavy program is open (BUSY_PROGRAMS, process names).
#   - Before a round starts only: the computer is already busy (its load is
#     over half its cores), like a compile. During a round the test VMs are
#     the load, so this one isn't checked then.
#
#   tools/test-box/may-run.sh           before a round
#   tools/test-box/may-run.sh --during  every minute during one
#
# Privacy: this repository is public and so are its Actions logs. The reason
# never goes to the log or GitHub: only to a file on this computer,
# ~/.cache/bunny-daytime/last-reason (for the runner's own user), and stdout
# just says "in use".

set -u

pause=${PAUSE_FILE:-/var/tmp/bunny-tests-pause}
hours=${PAUSE_HOURS:-8}
programs=${BUSY_PROGRAMS:-gamescope wineserver blender obs kdenlive krita gimp}
during=0
[ "${1:-}" = --during ] && during=1
notes="$HOME/.cache/bunny-daytime"
mkdir -p "$notes"

busy() {
    printf '%s %s\n' "$(date '+%F %T')" "$1" >"$notes/last-reason"
    echo "in use"
    exit 1
}

if [ -e "$pause" ]; then
    age=$(($(date +%s) - $(stat -c %Y "$pause")))
    [ "$age" -lt $((hours * 3600)) ] && busy "paused by hand ($pause, $(((hours * 3600 - age) / 60)) minutes left)"
fi

# A Steam game runs under Steam's "reaper" with SteamLaunch on its command
# line; Windows games under Wine have a wineserver.
pgrep -f 'SteamLaunch AppId=' >/dev/null 2>&1 && busy "a Steam game is running"
for p in $programs; do
    pgrep -x "$p" >/dev/null 2>&1 && busy "$p is running"
done

if [ "$during" = 0 ]; then
    cores=$(nproc)
    load=$(cut -d' ' -f1 /proc/loadavg)
    if awk -v l="$load" -v c="$cores" 'BEGIN { exit !(l > c / 2) }'; then
        busy "the computer is busy (load $load on $cores cores)"
    fi
fi

rm -f "$notes/last-reason"
echo "free"
exit 0
