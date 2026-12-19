#!/bin/bash
# dracut module "bunny-ram-progress" for the Bunny Linux live USB: shows
# how far the run-from-memory copy has got (tools/iso/ram-progress.sh says
# why). tools/build-iso.sh installs this folder as
# /usr/lib/dracut/modules.d/90bunny-ram-progress, and tools/iso/inside.sh
# adds it to the USB's startup image with --add.

# called by dracut: only when asked for by name.
check() {
    return 255
}

# called by dracut: the copy it watches is dmsquash-live's.
depends() {
    echo dmsquash-live
    return 0
}

# called by dracut ($moddir is dracut's: this folder)
# shellcheck disable=SC2154
install() {
    inst_multiple stat sleep cat
    inst_script "$moddir/bunny-ram-progress.sh" /sbin/bunny-ram-progress
    # pre-udev: before udev finds the USB, so it's watching when the copy
    # starts (dmsquash-live's own rules are pre-udev 30).
    inst_hook pre-udev 40 "$moddir/start-ram-progress.sh"
    # pre-pivot: stop watching before the real system starts.
    inst_hook pre-pivot 10 "$moddir/stop-ram-progress.sh"
}
