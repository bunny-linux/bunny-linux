#!/bin/sh
# needs: spare-disk
# Every start waits until udev answers (fix 42). Gentoo's udev service
# starts udev in the background; the next one asks it to load every device's
# driver. When udev is slow to come up, that request is lost: on December
# 24, five of about thirteen installed systems had no network card. Here
# udev is made slow on purpose (three seconds), first in this VM, then in a
# newly installed system, which the runner starts afterwards.
# failure case: a slow udev without bunny's wait misses its devices (the
# driver isn't loaded); with the wait it loads it
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# Puts a udev in $1 that needs three seconds before it listens.
slow_udev() {
    doas sh -c '
        d=$1/usr/lib/systemd/bunny-test; mkdir -p "$d"
        if [ -L "$1/usr/lib/systemd/systemd-udevd" ]; then
            ln -sf /usr/bin/udevadm "$d/systemd-udevd"
            rm "$1/usr/lib/systemd/systemd-udevd"
        else
            mv "$1/usr/lib/systemd/systemd-udevd" "$d/systemd-udevd"
        fi
        printf "#!/bin/sh\nsleep 3\nexec /usr/lib/systemd/bunny-test/systemd-udevd \"\$@\"\n" \
            >"$1/usr/lib/systemd/systemd-udevd"
        chmod 755 "$1/usr/lib/systemd/systemd-udevd"
        # An older name for the same program, if it is one.
        ls -l "$1/sbin/udevd" "$1/lib/systemd/systemd-udevd" 2>/dev/null' sh "$1"
}

# Restarts udev alone, as a start does it: udev, then the request for every
# device. Sets $loaded to yes or no for the driver $module.
udev_again() {
    doas rc-service --nodeps udev stop >/dev/null 2>&1
    doas modprobe -r "$module"
    grep -q "^$module " /proc/modules && fail "the driver $module can be unloaded for the test"
    doas rc-service --nodeps udev-trigger zap >/dev/null 2>&1
    out=$(doas rc-service --nodeps udev start 2>&1; doas rc-service --nodeps udev-trigger start 2>&1)
    sleep 5
    doas udevadm settle
    grep -q "^$module " /proc/modules && loaded=yes || loaded=no
}

section "bunny adds the wait to a system that doesn't have it"
if ! grep -q '^command_background=' /etc/init.d/udev; then
    look "This VM's udev service doesn't start udev in the background any more: is bunny's wait still needed?"
    finish
fi
doas cp /etc/conf.d/udev /tmp/udev-as-it-was
"$BUNNY" import -o bunny.toml >/dev/null 2>&1
b plan bunny.toml
expect "the plan shows it" "wait until udev, which loads them, is ready"
ANSWERS=$(printf 'y\ny\ny') b switch bunny.toml
status_is "the switch finishes" 0
doas grep -q 'udevadm control --ping' /etc/conf.d/udev && pass "the wait is in /etc/conf.d/udev" \
    || fail "the wait is in /etc/conf.d/udev" "$(printf '%s\n' "$out" | tail -n 5)"
b plan bunny.toml
refuse "the next plan has nothing left to do for it" "wait until udev, which loads them"
doas cp /etc/conf.d/udev /tmp/udev-with-wait

section "failure case: a slow udev"
module=""
for m in pcspkr joydev serio_raw ppdev qemu_fw_cfg i2c_i801; do
    grep -q "^$m [0-9]* 0 " /proc/modules && { module=$m; break; }
done
if [ -z "$module" ]; then
    look "None of the small drivers this test unloads is loaded here, so the slow udev wasn't tried in this VM"
else
    slow_udev ""
    doas cp /tmp/udev-as-it-was /etc/conf.d/udev
    udev_again
    [ "$loaded" = no ] && pass "without the wait, udev misses its devices ($module isn't loaded): the bug" \
        || fail "without the wait, udev misses its devices ($module isn't loaded): the bug" "$out"
    doas cp /tmp/udev-with-wait /etc/conf.d/udev
    udev_again
    [ "$loaded" = yes ] && pass "with the wait, udev hears about them ($module is loaded)" \
        || fail "with the wait, udev hears about them ($module is loaded)" "$out"
    refuse "udev answered in time" "udev doesn't answer"
fi

section "A new install has the wait, and starts with a slow udev"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
out=$(echo 'bunny-test-pw-1' | doas "$BUNNY" install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname slowudev --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin 2>&1)
# shellcheck disable=SC2034
code=$?
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
doas udevadm settle 2>/dev/null || true
root=""
for p in /dev/vdb?*; do
    [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = btrfs ] && root=$p
done
doas mkdir -p /mnt/installed
if [ -z "$root" ] || ! doas mount -o subvol=@ "$root" /mnt/installed; then
    fail "the new system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
doas grep -q 'udevadm control --ping' /mnt/installed/etc/conf.d/udev && pass "the new system has the wait" \
    || fail "the new system has the wait" "$(doas cat /mnt/installed/etc/conf.d/udev)"
slow_udev /mnt/installed
uid=$(doas grep '^tester:' /mnt/installed/etc/passwd | cut -d: -f3,4)
doas umount /mnt/installed
if doas mount -o subvol=@home "$root" /mnt/installed; then
    doas mkdir -p /mnt/installed/tester/.ssh
    doas cp "$HOME/.ssh/authorized_keys" /mnt/installed/tester/.ssh/authorized_keys
    doas chown -R "${uid:-1000:1000}" /mnt/installed/tester/.ssh
    doas chmod 700 /mnt/installed/tester/.ssh
    doas chmod 600 /mnt/installed/tester/.ssh/authorized_keys
    doas umount /mnt/installed
fi
doas sync

cat >"$HOME/boot-check.sh" <<'CHECK'
# user: tester
grep -q sleep /usr/lib/systemd/systemd-udevd && echo "PASS  this start had the slow udev" \
    || echo "FAIL  this start had the slow udev"
grep -q '^virtio_net ' /proc/modules && echo "PASS  its network card got its driver by itself" \
    || echo "FAIL  its network card got its driver by itself"
CHECK
look "The runner starts the installed system next: with a slow udev it only answers if the wait works"
finish
