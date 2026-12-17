#!/bin/bash
# Bunny Linux: the part of `bunny install` that runs inside the new system
# (chroot). bunny writes /root/bunny-install.env next to it, with:
#   HOST, USERNAME, TIMEZONE, KEYMAP, CMDLINE, PACKAGES, BOOT_TOOLS, SERVICES,
#   BOOT_SERVICES, LOADER (grub or limine)
# Packages come from Gentoo's binary host, so very little is compiled.
set -eu
. /etc/profile
. /root/bunny-install.env

say() { printf '\n==> %s\n' "$*"; }

say "Getting the package list"
emerge-webrsync -q
# The keys that check prebuilt packages are signed by Gentoo.
command -v getuto >/dev/null && getuto

say "Language, time zone and keyboard"
echo "$TIMEZONE" > /etc/timezone
# Current Gentoo reads the zone from this link (/etc/timezone alone no
# longer sets it).
ln -sf "../usr/share/zoneinfo/$TIMEZONE" /etc/localtime
echo "en_US.UTF-8 UTF-8" > /etc/locale.gen
locale-gen -q
eselect locale set en_US.utf8 >/dev/null
. /etc/profile
sed -i "s/^keymap=.*/keymap=\"$KEYMAP\"/" /etc/conf.d/keymaps

# OpenRC starts "user.<name>" (per-user services) at every login through
# PAM. Those need XDG_RUNTIME_DIR, which only elogind sets, so on Bunny
# Linux's minimal system every console login said "ERROR: user.<name>
# failed to start". Bunny Linux doesn't use per-user services, so they're
# turned off (rc_autostart_user, rc.conf(5)); set it back to YES to use them.
if grep -q '^#\?rc_autostart_user=' /etc/rc.conf; then
    sed -i 's/^#\?rc_autostart_user=.*/rc_autostart_user="NO"/' /etc/rc.conf
else
    printf '\n# Added by bunny install: no per-user services at login (they need elogind).\nrc_autostart_user="NO"\n' >> /etc/rc.conf
fi

say "A console font that can draw ✓ ✗ ⚠"
# The console's usual font has no ✓ or ✗ (bunny's ✓ showed as "v"). kbd's
# eurlatgr has both (sharing the √ and × shapes) and ·, but no ⚠, so bunny
# makes a copy with a ⚠ drawn in place of the smiley ☺. The live USB does
# the same.
font_src=/usr/share/consolefonts/eurlatgr.psfu.gz
font=/usr/share/consolefonts/bunny.psfu
[ -f "$font_src" ] || font_src="${font_src%.gz}"
if [ -f "$font_src" ] && /usr/local/bin/bunny make-console-font "$font_src" "$font"; then
    # A screen 1440 dots tall or more gets the double-size copy (16×32),
    # as bunny's switch does (console_font.rs).
    name=bunny
    for d in /sys/class/drm/*; do
        [ "$(cat "$d/status" 2>/dev/null)" = connected ] || continue
        h=$(head -n 1 "$d/modes" 2>/dev/null | cut -dx -f2 | tr -cd 0-9)
        [ "${h:-0}" -ge 1440 ] && name=bunny-2x
    done
    sed -i "s|^#\?consolefont=.*|consolefont=\"$name\"|" /etc/conf.d/consolefont
    # Load it once the graphics driver has the screen: before that some
    # laptops refuse any font ("Unable to load such font with such kernel
    # version").
    if [ -f /etc/init.d/udev-settle ] && ! grep -q '^rc_need=.*udev-settle' /etc/conf.d/consolefont; then
        printf '\n# From bunny: load the font once the graphics driver has the screen.\nrc_need="udev-settle"\n' >>/etc/conf.d/consolefont
    fi
    rc-update add consolefont boot
else
    # Not worth stopping the install for: the marks show as v and x.
    echo "Note: couldn't make the console font from kbd's eurlatgr, so the console keeps its usual font."
fi

say "The tools the kernel's startup image needs"
# When the kernel is installed, dracut builds its startup image with btrfs
# (and cryptsetup, for an encrypted disk) in it, and stops if their tools
# aren't installed yet. emerge's order isn't fixed: compiling everything put
# the kernel first and the install stopped with "Module 'btrfs' cannot be
# installed" (the G16, December 15). So they come first.
# shellcheck disable=SC2086  # a list of package names
emerge -q --noreplace $BOOT_TOOLS

say "Installing the system (prebuilt packages; this takes a while)"
# shellcheck disable=SC2086  # a list of package names
emerge -q --noreplace $PACKAGES

# Gentoo builds its stage3 with a few USE flags turned off that its profile
# turns on (releng's package.use: curl without http2/http3/quic, libb2,
# gettext and portage-utils without openmp, because the stage1 compiler
# can't do it yet). Bring those in line now, from the prebuilt packages,
# with the same options bunny switch uses, so the first switch has nothing
# to rebuild.
emerge -q --update --deep --newuse @world

# Gentoo's announcements so far are older than this system: mark them read,
# so bunny only mentions new ones.
eselect news read --quiet all >/dev/null 2>&1 || true

say "Host name, services and the boot menu"
echo "hostname=\"$HOST\"" > /etc/conf.d/hostname

# Start without warnings. The kernel already sets the clock from the
# computer's at start (Gentoo's kernels are built with RTC_HCTOSYS), so the
# hwclock service doesn't read it again: on some computers and in VMs that
# read times out ("select() to /dev/rtc … timed out") and the start showed
# "Failed to set the system clock". It still saves the time at shut-down.
if grep -q '^#\?clock_hctosys=' /etc/conf.d/hwclock 2>/dev/null; then
    sed -i 's/^#\?clock_hctosys=.*/clock_hctosys="NO"/' /etc/conf.d/hwclock
else
    echo 'clock_hctosys="NO"' >> /etc/conf.d/hwclock
fi
# The binfmt service (programs like Wine or other CPUs' programs that run
# by themselves) needs the binfmt_misc module, which Gentoo's kernel has as
# a module: load it with the others, so the start doesn't warn that it
# "needs to be loaded by the modules service".
cat >> /etc/conf.d/modules <<'MODULES'

# Added by bunny install: the binfmt service needs it (Wine, other CPUs'
# programs).
modules="${modules} binfmt_misc"
MODULES
for service in $SERVICES; do rc-update add "$service" default; done
for service in $BOOT_SERVICES; do rc-update add "$service" boot; done
# The /home disk: unlocked at boot with its key file.
if [ -f /root/bunny-dmcrypt.conf ]; then
    cat /root/bunny-dmcrypt.conf >> /etc/conf.d/dmcrypt
fi

if [ "$LOADER" = limine ]; then
    # Limine: its EFI program on the EFI partition (/boot), named
    # "Bunny Linux" in the computer's boot list, and at the fallback path.
    # bunny writes its menu (/boot/limine/limine.conf) after this script.
    mkdir -p /boot/EFI/limine /boot/EFI/BOOT
    cp /usr/share/limine/BOOTX64.EFI /boot/EFI/limine/BOOTX64.EFI
    cp /usr/share/limine/BOOTX64.EFI /boot/EFI/BOOT/BOOTX64.EFI
    esp=$(findmnt -no SOURCE /boot)
    esp_name=$(basename "$esp")
    part=$(cat "/sys/class/block/$esp_name/partition")
    disk=/dev/$(basename "$(readlink -f "/sys/class/block/$esp_name/..")")
    efibootmgr --quiet --create --disk "$disk" --part "$part" \
        --label "Bunny Linux" --loader '\EFI\limine\BOOTX64.EFI' --unicode
    # The kernel was installed before cryptsetup and the dracut settings
    # were in place: rebuild its startup image so it can unlock and mount
    # the disk.
    emerge -q --config "$KERNEL"
else
    {
        echo
        echo "# Added by bunny install"
        echo "GRUB_DISTRIBUTOR=\"Bunny Linux\""
        echo "GRUB_CMDLINE_LINUX=\"$CMDLINE\""
    } >> /etc/default/grub
    grub-install --target=x86_64-efi --efi-directory=/boot --bootloader-id="Bunny Linux"
    # Also at the fallback path, for computers that forget their boot entries.
    grub-install --target=x86_64-efi --efi-directory=/boot --removable
    # The kernel was installed before cryptsetup and the dracut settings were
    # in place: rebuild its startup image so it can unlock and mount the disk.
    emerge -q --config "$KERNEL"
    grub-mkconfig -o /boot/grub/grub.cfg
fi

say "Your account"
useradd -m -G wheel,users,audio,video,input -s /bin/bash "$USERNAME"
# bunny wrote /etc/sudoers.d/bunny (admin rights for wheel); check it now
# that sudo is installed.
visudo -cf /etc/sudoers.d/bunny >/dev/null
