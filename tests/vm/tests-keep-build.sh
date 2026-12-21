#!/bin/sh
# needs: spare-disk
# A test install keeps the bunny being tested: with /etc/bunny-test-build
# (tools/test-prs.sh makes it), the first switch installs bunny's package
# but leaves the installer's copy, so later checks test this bunny, not the
# last release. Without the file, the copy is swapped out as before
# (bunny-package.sh checks that path).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

section "The marker is there"
# The runner uses main's tools/test-prs.sh, so until this PR is merged
# the marker isn't made for us: make it here, so the install part is tested
# either way.
if [ -f /etc/bunny-test-build ]; then pass "this test VM has /etc/bunny-test-build"
else
    look "tools/test-prs.sh didn't make /etc/bunny-test-build (expected until this PR is merged: the runner uses main's copy); making it here"
    doas touch /etc/bunny-test-build
fi

section "A real install keeps this bunny"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
    exit 0
fi
ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname kept --timezone UTC --keymap us \
    --licenses free --password-stdin
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
case "$out" in *"Removed the installer's copy of bunny"*) fail "the first switch keeps the copy" "it removed it" ;;
    *) pass "the first switch keeps the copy" ;; esac
doas udevadm settle 2>/dev/null || true
root=""
for p in /dev/vdb?*; do
    [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = btrfs ] && { root=$p; break; }
done
m=/mnt/installed
doas mkdir -p "$m"
if [ -n "$root" ] && doas mount -o subvol=@ "$root" "$m"; then
    [ -f "$m/etc/bunny-test-build" ] && pass "the marker went along" || fail "the marker went along"
    if doas cmp -s "$BUNNY" "$m/usr/local/bin/bunny"; then pass "/usr/local/bin/bunny is the bunny being tested"
    else fail "/usr/local/bin/bunny is the bunny being tested" "$(doas ls -l "$m/usr/local/bin/bunny" "$m/usr/bin/bunny" 2>&1)"; fi
    doas sh -c "ls -d $m/var/db/pkg/app-admin/bunny-bin-*" >/dev/null 2>&1 \
        && pass "bunny's package is installed too" || look "bunny's package isn't installed (the config may not list it)"
    first=$(doas chroot "$m" sh -lc 'command -v bunny' 2>&1)
    [ "$first" = /usr/local/bin/bunny ] && pass "bunny on the PATH is the tested one" \
        || fail "bunny on the PATH is the tested one" "$first"
    if doas cmp -s "$BUNNY" "$m/usr/bin/bunny"; then pass "/usr/bin/bunny is the tested one too (doas and kernel hooks look there first)"
    else fail "/usr/bin/bunny is the tested one too" "doas and kernel hooks would run the release"; fi
    # As a kernel hook runs it: through doas, whose search path puts /usr/bin first.
    v=$(doas chroot "$m" bunny boot-menu --help 2>&1)
    case "$v" in *"unrecognized subcommand"*) fail "it knows commands newer than the release" "$v" ;;
        *) pass "it knows commands newer than the release (boot-menu)" ;; esac

    doas umount "$m"
else
    fail "the installed system mounts" "no btrfs partition on /dev/vdb"
fi

finish
