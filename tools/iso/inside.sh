#!/bin/bash
# Bunny Linux live USB: the part of tools/build-iso.sh that runs inside the
# image (chroot). Installs the packages, sets up the USB's start-up, and
# leaves a kernel and startup image in /boot for build-iso.sh to take out.
set -eu
# shellcheck source=/dev/null
. /etc/profile

say() { printf '\n==> %s\n' "$*"; }

say "Getting the package list"
emerge-webrsync -q
command -v getuto >/dev/null && getuto

cat >> /etc/portage/make.conf <<'EOF'

# Bunny Linux live USB: prebuilt packages only, checked against Gentoo's keys.
FEATURES="getbinpkg binpkg-request-signature -news"
ACCEPT_LICENSE="-* @FREE @BINARY-REDISTRIBUTABLE"
EOF
mkdir -p /etc/portage/package.use
cat > /etc/portage/package.use/bunny-live <<'EOF'
# The startup image is made below with dracut's live-USB module, so the
# kernel package doesn't need to make its own.
sys-kernel/gentoo-kernel-bin -initramfs
sys-kernel/installkernel -dracut -grub
EOF

say "Installing the packages"
emerge -q --noreplace --usepkg --getbinpkg \
    sys-kernel/gentoo-kernel-bin \
    sys-kernel/linux-firmware \
    sys-kernel/dracut \
    sys-fs/cryptsetup \
    sys-fs/btrfs-progs \
    sys-fs/dosfstools \
    sys-apps/gptfdisk \
    net-misc/dhcpcd \
    net-wireless/iwd \
    net-misc/chrony \
    dev-vcs/git \
    dev-libs/libinput \
    x11-libs/libxkbcommon \
    media-libs/fontconfig \
    media-fonts/dejavu \
    sys-apps/pciutils \
    sys-apps/usbutils \
    app-portage/cpuid2cpuflags \
    x11-terms/kitty-terminfo \
    app-crypt/gnupg \
    sec-keys/openpgp-keys-gentoo-release \
    app-editors/vim

say "Start-up: log in as root on the screen, with the welcome"
# A live USB has no password: the person at the keyboard owns it.
passwd -d root >/dev/null
sed -i 's|^c1:12345:respawn:/sbin/agetty .*|c1:12345:respawn:/sbin/agetty --autologin root --noclear 38400 tty1 linux|' /etc/inittab
grep -q -- '--autologin root' /etc/inittab || { echo "Couldn't set up the automatic login." >&2; exit 1; }
# Every start of the USB is a first login (its records are in memory), so
# PAM's lastlog module said "Welcome to your new account!" above the welcome
# each time. That's Gentoo's pambase (`pam_lastlog.so never` in
# system-login); on the USB, "Last login" means nothing either, so it goes.
sed -i '/^session[[:space:]].*pam_lastlog\.so/d' /etc/pam.d/system-login
if grep -q 'pam_lastlog' /etc/pam.d/system-login; then
    echo "Couldn't turn off the \"new account\" message." >&2; exit 1
fi
echo 'hostname="bunny-live"' > /etc/conf.d/hostname
# The live system's root is in memory; an fstab with something in it keeps
# OpenRC from warning about an empty one at start-up.
echo 'tmpfs  /tmp  tmpfs  defaults,nosuid,nodev  0 0' >> /etc/fstab
# The clock is in UTC. Current Gentoo reads the zone from the
# /etc/localtime link (like bunny install's inside.sh); `emerge --config
# sys-libs/timezone-data` no longer sets it, so the USB kept the stage3's
# placeholder zone ("-00" in `date`).
[ -e /usr/share/zoneinfo/UTC ] || { echo "The UTC time zone file is missing." >&2; exit 1; }
echo "UTC" > /etc/timezone
ln -sf ../usr/share/zoneinfo/UTC /etc/localtime
rc-update add dhcpcd default
rc-update add iwd default
# Says so when the USB drive is pulled out (tools/iso/usb-watch.sh).
rc-update add bunny-usb-watch default
# Quiet start-up: only warnings and errors.
sed -i 's/^#\?rc_verbose=.*/rc_verbose=NO/' /etc/rc.conf
# And none of OpenRC's "Starting …" lines when the kernel line says quiet
# (the boot menu's normal entries): every runlevel goes through
# bunny-openrc (tools/iso/openrc-quiet.sh), which reads the kernel line.
sed -i 's|:/sbin/openrc |:/usr/local/sbin/bunny-openrc |' /etc/inittab
if grep -q ':/sbin/openrc ' /etc/inittab || ! grep -q ':/usr/local/sbin/bunny-openrc sysinit' /etc/inittab; then
    echo "Couldn't make OpenRC's start-up quiet." >&2; exit 1
fi
[ -x /usr/local/sbin/bunny-openrc ] || { echo "bunny-openrc is missing." >&2; exit 1; }
# One line still showed on a quiet start: OpenRC's modules service loads
# what /usr/lib/modules-load.d lists (iwd's pkcs8_key_parser) with
# `modprobe --verbose`, which prints "insmod /lib/modules/…" itself, not
# through OpenRC's quiet messages. The service reads /etc/conf.d/modules
# first, so a modprobe there that leaves out --verbose when OpenRC is quiet
# hides that line; errors still show, and "show start-up messages" is as
# before. (Package files are left as they are.)
cat >> /etc/conf.d/modules <<'MODULES'

# Added for the Bunny Linux live USB: no "insmod …" lines on a quiet start
# (EINFO_QUIET, set by bunny-openrc when the kernel line says quiet).
modprobe() {
	if [ "${EINFO_QUIET:-NO}" = "YES" ]; then
		_bunny_n=$#
		while [ "$_bunny_n" -gt 0 ]; do
			[ "$1" = "--verbose" ] || set -- "$@" "$1"
			shift
			_bunny_n=$((_bunny_n - 1))
		done
	fi
	command modprobe "$@"
}
MODULES
grep -q '^modprobe()' /etc/conf.d/modules || { echo "Couldn't quiet the modules service." >&2; exit 1; }

# The same for the hwclock service: in a VM (and on some computers) hwclock
# says "select() to /dev/rtc to wait for clock tick timed out" and then
# reads the clock another way, which works. OpenRC's hwclock service passes
# whatever hwclock says on as a problem, so on a quiet start that one line
# is left out (anything else it says still shows).
cat >> /etc/conf.d/hwclock <<'HWCLOCK'

# Added for the Bunny Linux live USB: no "select() … timed out" line on a
# quiet start (EINFO_QUIET, set by bunny-openrc when the kernel line says
# quiet). hwclock carries on without the clock tick, so it isn't a problem.
hwclock() {
	if [ "${EINFO_QUIET:-NO}" = "YES" ]; then
		_bunny_err=$(command hwclock "$@" 2>&1 >/dev/null)
		_bunny_rc=$?
		printf '%s\n' "$_bunny_err" | grep -v 'to wait for clock tick timed out' | grep . >&2
		return $_bunny_rc
	fi
	command hwclock "$@"
}
HWCLOCK
grep -q '^hwclock()' /etc/conf.d/hwclock || { echo "Couldn't quiet the hwclock service." >&2; exit 1; }

say "The name: Bunny Linux"
# The stage3's /etc/os-release says Gentoo (fastfetch and `cat
# /etc/os-release` showed it). Write Bunny Linux's, the same text as the
# bunny-release package an installed system gets, beside Gentoo's, and
# point the link at it. The version comes from build-iso.sh: "0.1 alpha" on
# a release image, "preview 2026-12-12" on a preview (the day it was built,
# the same as in the image's file name).
: "${DISTRO_VERSION:?build-iso.sh sets DISTRO_VERSION}" "${DISTRO_VERSION_ID:?build-iso.sh sets DISTRO_VERSION_ID}"
mkdir -p /usr/lib/bunny-release
cat > /usr/lib/bunny-release/os-release <<OSRELEASE
NAME="Bunny Linux"
ID=bunny
ID_LIKE=gentoo
PRETTY_NAME="Bunny Linux $DISTRO_VERSION"
VERSION="$DISTRO_VERSION"
VERSION_ID=$DISTRO_VERSION_ID
HOME_URL="https://github.com/bunny-linux/bunny-linux"
DOCUMENTATION_URL="https://bunny-linux.github.io/bunny-linux/guide/"
BUG_REPORT_URL="https://github.com/bunny-linux/bunny-linux/issues"
OSRELEASE
ln -sfn ../usr/lib/bunny-release/os-release /etc/os-release
grep -q '^ID=bunny' /etc/os-release || { echo "Couldn't make /etc/os-release say Bunny Linux." >&2; exit 1; }

say "A console font that can draw ✓ ✗ ⚠"
# The console's usual font has no ✓ or ✗ (bunny's ✓ showed as "v"). kbd's
# eurlatgr has both (sharing the √ and × shapes) and ·, but no ⚠, so bunny
# makes a copy with a ⚠ drawn in place of the smiley ☺ (bunny's psf.rs).
font_src=/usr/share/consolefonts/eurlatgr.psfu.gz
font=/usr/share/consolefonts/bunny.psfu
[ -f "$font_src" ] || font_src="${font_src%.gz}"
[ -f "$font_src" ] || { echo "kbd's eurlatgr console font is missing." >&2; exit 1; }
/usr/local/bin/bunny make-console-font "$font_src" "$font" \
    || { echo "Couldn't make the console font." >&2; exit 1; }
# ⚠ must have a glyph of its own, not "!"'s.
if psfgettable "$font" - | grep -i 'U+0021' | grep -qi 'U+26a0'; then
    echo "The console font draws ⚠ as \"!\"." >&2; exit 1
fi
for mark in 2713 2717 26a0 00b7; do
    psfgettable "$font" - | grep -qi "U+$mark" \
        || { echo "The console font can't draw U+$mark." >&2; exit 1; }
done
sed -i "s|^#\?consolefont=.*|consolefont=\"bunny\"|" /etc/conf.d/consolefont
grep -q "^consolefont=\"bunny\"" /etc/conf.d/consolefont \
    || { echo "Couldn't set the console font." >&2; exit 1; }
# Load it once the graphics driver has the screen: before that some laptops
# refuse any font ("Unable to load such font with such kernel version").
printf '\n# From bunny: load the font once the graphics driver has the screen.\nrc_need="udev-settle"\n' >>/etc/conf.d/consolefont
rc-update add consolefont boot

say "The kernel and the live startup image"
kver="$(find /lib/modules -mindepth 1 -maxdepth 1 -printf '%f\n' | sort -V | tail -1)"
[ -n "$kver" ] || { echo "No kernel was installed." >&2; exit 1; }
kernel=""
for candidate in "/boot/vmlinuz-$kver" "/lib/modules/$kver/vmlinuz" "/usr/src/linux-$kver/arch/x86/boot/bzImage"; do
    if [ -f "$candidate" ]; then kernel="$candidate"; break; fi
done
[ -n "$kernel" ] || { echo "Couldn't find the kernel for $kver." >&2; exit 1; }
cp "$kernel" /boot/vmlinuz-live
# bunny-ram-progress (tools/iso/dracut-ram-progress, put in place by
# build-iso.sh): the "Copying Bunny Linux into memory... 40%" line for the
# run-from-memory entry, which otherwise shows a blank screen while it copies.
dracut --force --no-hostonly --kver "$kver" \
    --add "dmsquash-live bunny-ram-progress" --omit "plymouth" \
    --add-drivers "squashfs overlay loop iso9660 sr_mod usb_storage uas nvme virtio_blk virtio_scsi" \
    /boot/initramfs-live.img
if command -v lsinitrd >/dev/null 2>&1; then
    # Where the watcher lands depends on the stage3's layout: /sbin is a
    # link to usr/bin on a merged-usr system, so look for the name and the
    # hook that starts it, not one path.
    contents="$(lsinitrd /boot/initramfs-live.img 2>/dev/null)"
    if ! printf '%s\n' "$contents" | grep -q 'bin/bunny-ram-progress$' \
        || ! printf '%s\n' "$contents" | grep -q 'pre-udev/40-start-ram-progress.sh$'; then
        echo "The startup image doesn't have the run-from-memory progress line (dracut module bunny-ram-progress). What it has with that name:" >&2
        printf '%s\n' "$contents" | grep -i 'ram-progress' >&2 || echo "  (nothing)" >&2
        exit 1
    fi
fi
rm -f /boot/vmlinuz-"$kver" /boot/initramfs-"$kver".img /boot/System.map-"$kver" /boot/config-"$kver"

# Making it smaller (removing what the USB doesn't need) is
# tools/iso/smaller.sh, which build-iso.sh runs right after this script.
