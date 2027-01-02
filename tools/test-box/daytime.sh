#!/bin/sh
# One daytime round on the home test machine (.github/workflows/daytime-tests.yml):
# tests that take too long for the night, run while the desktop would
# otherwise sit idle (the maintainer, December 19). Every minute it asks
# tools/test-box/may-run.sh --during; the moment the computer is in use, it
# stops its VMs and ends the round as "stepped aside".
#
#   tools/test-box/daytime.sh <kind>
#
# Kinds:
#   undo-cycles        add a small package, undo it, restart, check the system
#                      matches the config from before; again and again for
#                      ROUND_MINUTES (default 50), at most MAX_CYCLES (12)
#   <a test's name>    a test in tests/vm marked "# schedule: daytime" (like
#                      same-config-twice or tinderbox), through
#                      tools/test-prs.sh --main
#
# Needs BUNNY_BUILDS (bunny built from main, in bunny-main/) and TEST_OUT,
# as tools/test-prs.sh --main does. Writes TEST_OUT/daytime.md (one line for
# the issue, then its FAIL and LOOK lines) and TEST_OUT/daytime.txt (all of
# it). Nothing outside the test VM and ~/.cache/bunny-daytime is changed.

set -u

here=$(cd "$(dirname "$0")/../.." && pwd)
vm="$here/tools/bunny-vm.sh"
out_dir="${TEST_OUT:?TEST_OUT needed}"
mkdir -p "$out_dir"
log="$out_dir/daytime.txt"
work="$HOME/.cache/bunny-daytime"
mkdir -p "$work"
export HEADLESS=1

say() { printf '%s\n' "$*"; }

# ---- the round itself, run in its own process group (see the end) --------

# PASS or FAIL for the check named $1: bunny diff finds no difference between
# the VM and its config.
matches_config() {
    # shellcheck disable=SC2088 # ~ is the VM's home, expanded there
    said=$("$vm" exec '~/bunny diff ~/bunny.toml 2>&1; echo "exit $?"' 2>&1)
    if printf '%s\n' "$said" | tail -n 1 | grep -qx 'exit 0'; then
        echo "PASS  $1"
        return 0
    fi
    echo "FAIL  $1"
    # The start of what differs, not its end: the end is the same
    # "To make the system match" advice every time.
    printf '%s\n' "$said" | head -n 20 | sed 's/^/      | /'
    printf '%s\n' "$said" | tail -n 1 | sed 's/^/      | /'
    return 1
}

undo_cycles() {
    bin="${BUNNY_BUILDS:?}/bunny-main/bunny"
    [ -f "$bin" ] || { echo "FAIL  bunny was built"; echo "      no $bin"; return; }
    "$vm" stop >/dev/null 2>&1
    "$vm" restore clean-install-auto >/dev/null || { echo "FAIL  the test VM's clean-install-auto snapshot restores"; return; }
    "$vm" run >"$work/vm.log" 2>&1 &
    "$vm" wait-ssh 300 >/dev/null || { echo "FAIL  the test VM starts"; return; }
    "$vm" put "$bin" >/dev/null || { echo "FAIL  bunny is copied into the VM"; return; }
    "$vm" exec 'chmod +x ~/bunny && ~/bunny import -o ~/bunny.toml >/dev/null 2>&1 && cp ~/bunny.toml ~/bunny.toml.before' ||
        { echo "FAIL  bunny import writes a config"; return; }
    # bunny import writes no bunny.lock, and without one to put back, the lock
    # the first `bunny add` writes (with everything that add brought in)
    # stayed after each undo, so `bunny diff` rightly found packages "locked,
    # not installed" (issue #499, December 19 to 25). An installed Bunny
    # system always has a lock, so the round starts from one too: the check
    # after each undo then also proves the exact versions came back.
    # shellcheck disable=SC2088 # ~ is the VM's home, expanded there
    "$vm" exec '~/bunny lock ~/bunny.toml >/dev/null 2>&1' ||
        { echo "FAIL  bunny lock writes the lock the round starts from"; return; }
    echo "PASS  bunny lock writes the lock the round starts from"
    # The VM is a plain Gentoo system. Without a switch first, each undo
    # rightly went back to one without the console font and the start check,
    # and `bunny diff` rightly said so (issue #499, until January 1).
    said=$("$vm" exec "printf 'y\ny\ny\n' | ~/bunny switch ~/bunny.toml 2>&1; echo \"exit \$?\"" 2>&1)
    if printf '%s\n' "$said" | tail -n 1 | grep -qx 'exit 0'; then
        echo "PASS  bunny switch sets the system up"
    else
        echo "FAIL  bunny switch sets the system up"
        printf '%s\n' "$said" | tail -n 12 | sed 's/^/      | /'
        return
    fi
    # If it doesn't match now, it won't after an undo either.
    matches_config "before the first cycle, the system matches the config" || return
    "$vm" exec 'cp ~/bunny.lock ~/bunny.lock.before' ||
        { echo "FAIL  the lock is kept, to put back after each undo"; return; }
    start=$(date +%s)
    first_free=$("$vm" exec "df --output=avail -m / | tail -n 1" 2>/dev/null | tr -d ' ')
    i=0
    while [ "$i" -lt "${MAX_CYCLES:-12}" ] && [ $(($(date +%s) - start)) -lt $((${ROUND_MINUTES:-50} * 60)) ]; do
        i=$((i + 1))
        echo
        echo "== Cycle $i"
        said=$("$vm" exec "printf 'y\ny\ny\n' | ~/bunny add --config ~/bunny.toml app-text/tree 2>&1; echo \"exit \$?\"" 2>&1)
        if printf '%s\n' "$said" | tail -n 1 | grep -qx 'exit 0' && "$vm" exec 'command -v tree' >/dev/null 2>&1; then
            echo "PASS  cycle $i: bunny add installs tree"
        else
            echo "FAIL  cycle $i: bunny add installs tree"
            printf '%s\n' "$said" | tail -n 12 | sed 's/^/      | /'
            return
        fi
        list=$("$vm" exec 'doas ~/bunny rollback list 2>&1')
        n=$(printf '%s\n' "$list" | grep -E '^ *[0-9]+\. .*before adding' | tail -n 1 | sed 's/^ *\([0-9]*\)\..*/\1/')
        if [ -z "$n" ]; then
            echo "FAIL  cycle $i: rollback list shows the generation from before adding tree"
            printf '%s\n' "$list" | tail -n 12 | sed 's/^/      | /'
            return
        fi
        said=$("$vm" exec "printf 'y\n' | doas ~/bunny rollback $n 2>&1; echo \"exit \$?\"" 2>&1)
        if printf '%s\n' "$said" | tail -n 1 | grep -qx 'exit 0'; then
            echo "PASS  cycle $i: rollback $n is ready for the restart"
        else
            echo "FAIL  cycle $i: rollback $n is ready for the restart"
            printf '%s\n' "$said" | tail -n 12 | sed 's/^/      | /'
            return
        fi
        # The config and its lock in the home folder aren't rolled back (only
        # /etc/bunny is), so they go back by hand, as the Guide says. The lock
        # is removed first: `bunny add` runs as root and may leave it owned
        # by root, which the user can't write over but can remove from their
        # own home folder.
        "$vm" exec 'cp ~/bunny.toml.before ~/bunny.toml; rm -f ~/bunny.lock; cp ~/bunny.lock.before ~/bunny.lock; doas reboot' >/dev/null 2>&1
        sleep 20
        if "$vm" wait-ssh 300 >/dev/null; then
            echo "PASS  cycle $i: it starts again after the undo"
        else
            "$vm" screenshot "$out_dir/undo-cycle-$i.png" >/dev/null 2>&1
            echo "FAIL  cycle $i: it starts again after the undo"
            echo "      no answer on SSH within 5 minutes (screen: undo-cycle-$i.png in the run's files)"
            return
        fi
        "$vm" exec 'command -v tree' >/dev/null 2>&1 &&
            echo "FAIL  cycle $i: tree is gone after the undo" ||
            echo "PASS  cycle $i: tree is gone after the undo"
        matches_config "cycle $i: the system matches the config from before"
        state=$("$vm" exec "df --output=avail -m / | tail -n 1; ls /.snapshots 2>/dev/null | grep -c '^bunny-'" 2>/dev/null | tr '\n' ' ')
        echo "      (free on /: $(echo "$state" | cut -d' ' -f1) MB, saved generations: $(echo "$state" | cut -d' ' -f2))"
    done
    last_free=$("$vm" exec "df --output=avail -m / | tail -n 1" 2>/dev/null | tr -d ' ')
    if [ -n "$first_free" ] && [ -n "$last_free" ] && [ $((first_free - last_free)) -gt 2048 ]; then
        echo "LOOK  $i cycles used $((first_free - last_free)) MB of the disk: do old generations pile up?"
    fi
    echo
    echo "$i cycles in $((($(date +%s) - start) / 60)) minutes"
    "$vm" stop >/dev/null 2>&1
}

daytime_test() {
    f="$here/tests/vm/$1.sh"
    if [ ! -f "$f" ] || ! grep -q '^# schedule: daytime' "$f"; then
        echo "FAIL  $1 is a daytime test"
        echo "      tests/vm/$1.sh isn't there or has no '# schedule: daytime' line"
        return
    fi
    JOBS=1 "$here/tools/test-prs.sh" --main "$1" >"$work/test-prs.log" 2>&1
    cat "$out_dir/main-$1.txt" 2>/dev/null || { echo "FAIL  $1 ran"; tail -n 12 "$work/test-prs.log" | sed 's/^/      | /'; }
}

if [ "${1:-}" = --work ]; then
    case "$2" in
        undo-cycles) undo_cycles ;;
        *) daytime_test "$2" ;;
    esac
    exit 0
fi

# ---- the round, watched ------------------------------------------------

kind="${1:?say which kind: undo-cycles, or the name of a daytime test}"
case "$kind" in
    *[!a-z0-9-]*) say "✗ \"$kind\" isn't a kind or a test name."; exit 1 ;;
esac
rm -f "$out_dir/stepped-aside"
started=$(date +%s)

# Its own process group, so stepping aside stops everything it started.
setsid "$0" --work "$kind" >"$log" 2>&1 &
round=$!
(
    while kill -0 "$round" 2>/dev/null; do
        sleep 60
        kill -0 "$round" 2>/dev/null || break
        if ! "$here/tools/test-box/may-run.sh" --during >/dev/null; then
            echo "$((($(date +%s) - started) / 60))" >"$out_dir/stepped-aside"
            kill -TERM -- "-$round" 2>/dev/null
            sleep 5
            # The VMs this user started (qemu and its TPM), and nothing else.
            pkill -u "$(id -u)" -f 'qemu-system' 2>/dev/null
            pkill -u "$(id -u)" -x swtpm 2>/dev/null
            break
        fi
    done
) &
watcher=$!
wait "$round"
kill "$watcher" 2>/dev/null

passes=$(grep -c '^PASS' "$log")
fails=$(grep -c '^FAIL' "$log")
looks=$(grep -c '^LOOK' "$log")
minutes=$((($(date +%s) - started) / 60))
{
    if [ -f "$out_dir/stepped-aside" ]; then
        printf -- '- **%s**: ⏸ stepped aside after %s minutes (the computer was needed); %s passed, %s failed until then\n' \
            "$kind" "$(cat "$out_dir/stepped-aside")" "$passes" "$fails"
    elif [ "$fails" -gt 0 ]; then
        printf -- '- **%s**: ✗ %s failed, %s passed (%s minutes)\n' "$kind" "$fails" "$passes" "$minutes"
    else
        printf -- '- **%s**: ✓ %s passed (%s minutes)\n' "$kind" "$passes" "$minutes"
    fi
    [ "$looks" -gt 0 ] && [ ! -f "$out_dir/stepped-aside" ] && printf '  (%s to look at)\n' "$looks"
    grep -E '^(FAIL|LOOK)' -A 12 "$log" | grep -E '^(FAIL|LOOK)|^      ' | head -n 40 | sed 's/^/      /'
} >"$out_dir/daytime.md"
say "$(head -n 1 "$out_dir/daytime.md")"
