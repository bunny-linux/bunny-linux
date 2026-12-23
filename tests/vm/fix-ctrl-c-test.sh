#!/bin/sh
# The fix for apply-ctrl-c on main (December 22): its two checks of
# `bunny status` looked for "  bunny switch" and "  bunny rollback", but
# status prints "doas bunny switch" and "doas bunny rollback". This runs
# the corrected apply-ctrl-c test itself, unchanged otherwise, so the
# result is the same one the run of main will show.
# failure case: Ctrl+C while emerge runs, then bunny status must say how to finish (doas bunny switch) and undo (doas bunny rollback)
# needs: file tests/vm/apply-ctrl-c.sh
if [ ! -f "$HOME/apply-ctrl-c.sh" ]; then
    echo "FAIL  the apply-ctrl-c test was copied into the VM"
    echo "      expected ~/apply-ctrl-c.sh (the runner copies it from the '# needs: file' line)"
    exit 1
fi
. "$HOME/apply-ctrl-c.sh"
