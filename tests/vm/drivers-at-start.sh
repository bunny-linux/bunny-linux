#!/bin/sh
# needs: spare-disk
# An installed system loads its drivers at every start (fix 42). On December
# 24, five of about thirteen installed systems came up with no network card:
# udev and udev-trigger said "started", the card's alias led to virtio_net,
# and loading it by hand worked, but udev had loaded no driver for it, nor
# for the graphics card. It comes and goes, so one start proves nothing:
# this installs once, then the new system restarts itself again and again
# and writes down what udev did each time. Only then does it start sshd, so
# the runner logs in once, at the end.
# failure case: a start whose network card got no driver; the system then
# asks udev a second time, which says whether the first request got lost
#
# The starts take turns: as installed; as installed; without the console
# font waiting for udev (bunny's own addition); with udev's debug log.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

versions() {
    for p in sys-apps/systemd-utils sys-fs/udev-init-scripts sys-apps/openrc sys-apps/kmod sys-kernel/dracut sys-kernel/gentoo-kernel-bin; do
        doas sh -c "ls -d $1/var/db/pkg/$p-[0-9]* 2>/dev/null" | sed 's|.*/var/db/pkg/||'
    done | tr '\n' ' '
}

section "A real install onto the spare disk"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
out=$(echo 'bunny-test-pw-1' | doas "$BUNNY" install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname drivers --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin 2>&1)
code=$?
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."

doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
new=/mnt/installed
doas mkdir -p "$new" /mnt/esp
if [ -z "$efi" ] || [ -z "$root" ] || ! doas mount -o subvol=@ "$root" "$new" || ! doas mount "$efi" /mnt/esp; then
    fail "the new system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi

section "The startup packages"
echo "  this VM (it never lost its network card): $(versions "")"
echo "  the new system:                           $(versions "$new")"

section "Make the new system restart itself and write down what it found"
doas sed -i -e 's/^set timeout=.*/set timeout=0/' \
    -e '/^[[:space:]]*linux[[:space:]]/ s/$/ console=tty0 console=ttyS0,115200 printk.devkmsg=on log_buf_len=16M/' /mnt/esp/grub/grub.cfg
doas umount /mnt/esp
doas rm -f "$new/etc/runlevels/default/sshd"
doas sh -c "echo 'rc_logger=\"YES\"' >> $new/etc/rc.conf"
doas mkdir -p "$new/var/lib/bunny-test" "$new/etc/local.d"
doas sh -c "cat > $new/etc/local.d/bunny-test-drivers.start" <<'START'
#!/bin/sh
# Test only (tests/vm/drivers-at-start.sh): what udev did at this start.
d=/var/lib/bunny-test
n=$(($(cat $d/count 2>/dev/null || echo 0) + 1)); echo "$n" >$d/count
[ -f $d/began ] || date +%s >$d/began
kind=$(cat $d/kind 2>/dev/null || echo installed)
cards() { ls /sys/class/net | grep -vx lo | tr '\n' ' '; }
no_driver() {
    for v in /sys/bus/*/devices/*; do
        [ -e "$v/modalias" ] && [ ! -e "$v/driver" ] || continue
        m=$(modprobe -R "$(cat "$v/modalias")" 2>/dev/null | tr '\n' ' ')
        [ -n "$m" ] && printf '%s(%s) ' "${v#/sys/bus/}" "${m% }"
    done
}
net=""
for v in /sys/bus/virtio/devices/*; do [ "$(cat "$v/device")" = 0x0001 ] && net=$v; done
udevadm settle --timeout=20; settled=$?
r=$d/start-$n
first=$(cards)
{
    echo "start $n ($kind): network card: ${first:-NONE}; modules loaded: $(wc -l </proc/modules); settle exit $settled; uptime $(cut -d' ' -f1 /proc/uptime)"
    echo "  modules: $(cut -d' ' -f1 /proc/modules | sort | tr '\n' ' ')"
    echo "  devices with a driver available but not loaded: $(no_driver)"
    echo "  udevd: $(ps -eo pid,ppid,etimes,args | grep '[u]devd' | tr -s ' ' | tr '\n' ';')"
    echo "  devices udev has seen: $(ls /run/udev/data 2>/dev/null | wc -l) in its list; the card: $(udevadm info -q property "$net" 2>&1 | grep -E 'INITIALIZED|MODALIAS|CURRENT_TAGS|DRIVER|SEQNUM' | tr '\n' ' ')"
    if [ -z "$first" ]; then
        udevadm trigger --type=devices --action=add; udevadm settle --timeout=20
        second=$(cards)
        echo "  asked udev a second time: network card: ${second:-STILL NONE}; modules now: $(wc -l </proc/modules)"
    fi
    echo "  the start's own words:"
    grep -a -i -E 'udev|uevent|dev|sysinit|boot logging' /var/log/rc.log 2>/dev/null | tail -n 14 | sed 's/^/    /'
    if [ "$kind" = debug ]; then
        echo "  udev's debug log: $(dmesg | grep -c -i udev) lines; about the card and its driver:"
        dmesg | grep -i -E "virtio0|virtio_net|kmod|Failed|udevd.*(start|exit|listen)" | cut -c1-200 | head -n 40 | sed 's/^/    /'
    fi
} >"$r" 2>&1
: >/var/log/rc.log
[ -z "$first" ] && echo "$kind" >>$d/none
echo "$kind" >>$d/kinds
echo "bunny test: $(head -n 1 "$r")" >/dev/ttyS0

if [ "$n" -lt 16 ] && [ $(($(date +%s) - $(cat $d/began))) -lt 270 ]; then
    # What the next start tries.
    sed -i 's/^#test#rc_need/rc_need/' /etc/conf.d/consolefont
    sed -i '/^udev_log=debug/d' /etc/udev/udev.conf 2>/dev/null
    case $((n % 4)) in
        2) echo no-font-wait >$d/kind; sed -i 's/^rc_need=/#test#rc_need=/' /etc/conf.d/consolefont ;;
        3) echo debug >$d/kind; echo udev_log=debug >>/etc/udev/udev.conf ;;
        *) echo installed >$d/kind ;;
    esac
    sync
    setsid sh -c 'sleep 1; reboot' >/dev/null 2>&1 &
    exit 0
fi
# The last start: let the runner in, whatever udev did.
if [ -z "$(cards)" ]; then modprobe virtio_net; sleep 2; fi
[ -z "$first" ] && rc-service dhcpcd restart >/dev/null 2>&1
chmod -R a+rX $d
touch $d/finished
rc-service sshd start >/dev/null 2>&1
START
doas chmod 755 "$new/etc/local.d/bunny-test-drivers.start"
doas test -L "$new/etc/runlevels/default/local" && pass "the new system runs local.d at the end of its start" \
    || fail "the new system runs local.d at the end of its start" "no local in the default runlevel"
uid=$(doas grep '^tester:' "$new/etc/passwd" | cut -d: -f3,4)
doas umount "$new"
doas mount -o subvol=@home "$root" "$new"
doas mkdir -p "$new/tester/.ssh"
doas cp "$HOME/.ssh/authorized_keys" "$new/tester/.ssh/authorized_keys"
doas chown -R "${uid:-1000:1000}" "$new/tester/.ssh"
doas chmod 700 "$new/tester/.ssh"
doas chmod 600 "$new/tester/.ssh/authorized_keys"
doas umount "$new"
doas sync

cat >"$HOME/boot-check.sh" <<'CHECK'
# user: tester
d=/var/lib/bunny-test
for i in $(seq 1 60); do [ -e $d/finished ] && break; sleep 1; done
count() { grep -c "^$1\$" "$d/$2" 2>/dev/null || true; }
all=$(cat $d/count)
echo "  $all starts in a row, by kind (starts with no network card / starts):"
for k in installed no-font-wait debug; do echo "    $k: $(count $k none) / $(count $k kinds)"; done
if [ -s $d/none ]; then
    echo "FAIL  the network card came up by itself at every start"
    echo "      it didn't at $(wc -l <$d/none) of $all starts"
else
    echo "PASS  the network card came up by itself at every start ($all of $all)"
fi
for i in $(seq 1 "$all"); do sed 's/^/  | /' "$d/start-$i"; done
echo "== The scripts that did it"
for f in /etc/init.d/udev /etc/init.d/udev-trigger /etc/init.d/udev-settle /etc/conf.d/udev /etc/conf.d/udev-trigger /etc/conf.d/udev-settle /etc/conf.d/consolefont; do
    [ -f "$f" ] && { echo "-- $f"; grep -v '^[[:space:]]*#' "$f" | grep -v '^[[:space:]]*$' | sed 's/^/  : /'; }
done
CHECK
look "The runner starts the installed system next; it restarts itself for up to 5 minutes, then lets the runner in"
finish
