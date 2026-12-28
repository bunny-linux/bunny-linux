#!/bin/sh
# needs: spare-disk
# needs: file docs/guide/src/tasks/fortnite.md
# needs: file tests/vm/helpers/grub-start.sh
# changes: firmware
# failure case: installing the Fortnite start before its files are downloaded stops and changes nothing
# The Guide's "Play Fortnite" page, as far as a VM can go: a real install,
# then the page's scripts (firesand's Gentoo-EAC-v2-Fortnite, at the commit
# the page names) put CachyOS's signed kernel next to Bunny's, and the
# runner starts that kernel. With Secure Boot on too, if this VM's firmware
# takes the keys.
#
# What a VM can't show, so the page needs a real computer before it's
# merged: an NVIDIA card, an IOMMU, Epic's service (its files and terms are
# the player's to accept) and the game itself.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
# shellcheck source=/dev/null
. "$HOME/grub-start.sh"

page="$HOME/fortnite.md"
commit=$(sed -n 's/^git checkout \([0-9a-f]\{40\}\)$/\1/p' "$page")
tools=$(sed -n 's/^bunny add \(app-crypt.*\)$/\1/p' "$page")
if [ -n "$commit" ] && [ -n "$tools" ]; then
    pass "the page names the scripts' version and the tools to add"
else
    fail "the page names the scripts' version and the tools to add" "commit: ${commit:-none}; tools: ${tools:-none}"
    finish
fi
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was installed: run it with tools/test-prs.sh"
    finish
fi

section "A real install with the page's tools"
rm -f eac.toml
ANSWERS='1' b install --new-config eac.toml --user tester --hostname gaming --licenses firmware
status_is "the config is written" 0
# elogind too: every desktop has it, and Epic's programs borrow its library.
for package in $tools sys-auth/elogind; do
    sed -i "0,/^packages = \[/s||&\n    \"$package\",|" eac.toml
done
out=$(printf 'bunny-test-pw-1\n' | doas "$BUNNY" install --config eac.toml --disk /dev/vdb --yes \
    --no-encrypt --user tester --hostname gaming --timezone UTC --keymap us --ssh --password-stdin 2>&1)
code=$?
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
if [ "$code" != 0 ]; then finish; fi

section "Inside the installed system"
doas udevadm settle 2>/dev/null || true
efi=""; root=""
for part in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$part" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$part ;;
        btrfs) [ -z "$root" ] && root=$part ;;
    esac
done
m=/mnt/installed
doas mkdir -p "$m"
if ! doas mount -o subvol=@ "$root" "$m" || ! doas mount -o subvol=@home "$root" "$m/home" \
    || ! doas mount -o umask=0077 "$efi" "$m/boot"; then
    fail "the installed system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
for dir in proc sys dev; do doas mount --rbind "/$dir" "$m/$dir"; done
doas cp -L /etc/resolv.conf "$m/etc/resolv.conf"

# One command line inside the installed system, from the scripts' folder, as
# root or as the player. Kept in $out and $code like lib.sh's b.
in_root() {
    out=$(doas chroot "$m" sh -c "cd /home/tester/fortnite && $1" 2>&1 </dev/null); code=$?
}
as_player() {
    out=$(doas chroot "$m" su - tester -c "$1" 2>&1 </dev/null); code=$?
}

as_player "git clone -q https://github.com/firesand/Gentoo-EAC-v2-Fortnite.git ~/fortnite && cd ~/fortnite && git checkout -q $commit"
status_is "the scripts arrive, at the page's version" 0
if [ "$code" != 0 ]; then show; finish; fi

boot_before=$(doas find "$m/boot" -type f -exec sha256sum {} + | sort)
modules_before=$(doas ls "$m/lib/modules")
in_root "./eac-boot/install-eac-boot"
failed_with_error "installing before downloading stops"
expect "it says what to do first" "Run ./fetch-cachyos-eac first"
if [ "$(doas find "$m/boot" -type f -exec sha256sum {} + | sort)" = "$boot_before" ] \
    && [ "$(doas ls "$m/lib/modules")" = "$modules_before" ]; then
    pass "and nothing in /boot or the kernels' drivers changed"
else
    fail "and nothing in /boot or the kernels' drivers changed"
fi

in_root "./eac-openrc/install.sh"
status_is "the OpenRC helper installs" 0
expect "it links elogind's library" "libelogind.so.0"
in_root "rc-update add easyanticheat_eos default"
status_is "its service starts at boot" 0

as_player "cd ~/fortnite && ./eac-boot/fetch-cachyos-eac"
if [ "$code" != 0 ]; then
    show
    case "$out" in
        *"Could not download"* | *"Download of"*) look "NOT TESTED: CachyOS's server didn't answer"; finish ;;
    esac
fi
status_is "CachyOS's kernel downloads and its signatures check out" 0
if [ "$code" != 0 ]; then finish; fi

# On a real computer the entry copies the running system's start options;
# here the running system is the test VM's, so they come from Bunny's menu.
options=$(doas awk '$1 == "linux" { $1 = ""; $2 = ""; print; exit }' "$m/boot/grub/grub.cfg" | sed 's/^ *//')
in_root "EAC_CMDLINE_BASE='$options console=tty0 console=ttyS0,115200' ./eac-boot/install-eac-boot"
status_is "the Fortnite start installs" 0
expect "it uses Bunny's /boot" "/boot is $efi"
expect "it starts Bunny's system" "rootflags=subvol=@"
if [ "$code" != 0 ]; then show; finish; fi
doas find "$m/boot" -type f -exec sha256sum {} + | tee "$HOME/boot-after" >/dev/null
changed=$(printf '%s\n' "$boot_before" | grep -v -x -F -f "$HOME/boot-after")
if [ -z "$changed" ]; then pass "every file Bunny had in /boot is still there, unchanged"
else fail "every file Bunny had in /boot is still there, unchanged" "$changed"; fi

in_root "sbctl create-keys"
status_is "your own keys are made" 0
in_root "sbctl enroll-keys --microsoft --custom"
keys=in
case "$code:$out" in
    0:*) pass "your keys, Microsoft's and CachyOS's go into the firmware"
        in_root "sbctl list-enrolled-keys"
        expect "CachyOS's key is in the firmware" "CachyOS EAC CA" ;;
    # This VM's firmware refused the list on December 27, while a real laptop
    # took the same command. Probably the list is too long for it (not
    # proven): Microsoft's keys alone went in (secure-boot-vm.sh).
    *"invalid argument"*) keys=refused; show
        look "NOT TESTED: Secure Boot, because this VM's firmware refused the list of keys. Test it on a real computer" ;;
    *) keys=refused; show
        fail "your keys, Microsoft's and CachyOS's go into the firmware" "exit status $code" ;;
esac

# First in the firmware's order, and next: with only "next" the entry was
# gone after the restart on December 27, and Bunny's own kernel started.
in_root "./eac-boot/eac-entry add-to-order"
status_is "the Fortnite start joins the firmware's menu" 0
number=$(doas efibootmgr | sed -n 's/^Boot\([0-9A-F]\{4\}\).*Gentoo EAC.*/\1/p' | head -n 1)
others=$(doas efibootmgr | sed -n 's/^BootOrder: //p' | tr ',' '\n' | grep -v -x "$number" | paste -sd, -)
if [ -n "$number" ] && doas efibootmgr --quiet --bootorder "$number,$others" \
    && doas efibootmgr --quiet --bootnext "$number"; then
    pass "the firmware starts Gentoo EAC next (Boot$number)"
else
    fail "the firmware starts Gentoo EAC next" "$(doas efibootmgr 2>&1 | head -n 12)"
fi
echo "  The firmware's boot entries before the restart:"
doas efibootmgr -v 2>&1 | sed 's/^/      /' | head -n 20

uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
doas mkdir -p "$m/home/tester/.ssh"
doas cp "$HOME/.ssh/authorized_keys" "$m/home/tester/.ssh/authorized_keys"
doas chown -R "${uid:-1000:1000}" "$m/home/tester/.ssh"
doas chmod 700 "$m/home/tester/.ssh"
doas chmod 600 "$m/home/tester/.ssh/authorized_keys"
# eac-check needs root, and the installed system asks for a password, so it
# runs at the end of the start and leaves its report for the check below.
doas sh -c "cat > '$m/etc/local.d/eac-report.start'" <<'REPORT'
#!/bin/sh
/home/tester/fortnite/eac-boot/eac-check > /var/log/eac-report.new 2>&1
chmod 644 /var/log/eac-report.new
mv /var/log/eac-report.new /var/log/eac-report.txt
REPORT
doas chmod 755 "$m/etc/local.d/eac-report.start"
# Whether the keys went in, for the checks after the restart.
echo "$keys" | doas tee "$m/home/tester/keys" >/dev/null
for dir in proc sys dev; do doas umount -R "$m/$dir" 2>/dev/null; done
doas umount "$m/boot" "$m/home"
doas umount "$m"
start_report "$root"

cat >"$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && printf '%s\n' "$2" | sed 's/^/      /'; }
kernel=$(uname -r)
case "$kernel" in
    *-cachyos-eac) ok "Bunny Linux started with CachyOS's kernel ($kernel)" ;;
    *) no "Bunny Linux started with CachyOS's kernel" "it runs $kernel" ;;
esac
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is Bunny's own system" || no "/ is Bunny's own system"
tries=0
while [ ! -f /var/log/eac-report.txt ] && [ "$tries" -lt 30 ]; do sleep 2; tries=$((tries + 1)); done
report=$(cat /var/log/eac-report.txt 2>/dev/null)
wanted="Lockdown is in integrity mode
Module signatures are enforced
The Easy Anti-Cheat socket @easyanticheat_eos is listening"
# A VM has no IOMMU, and Epic's own program isn't downloaded here.
expected="IOMMU|Epic's service program is not installed"
if [ "$(cat "$HOME/keys" 2>/dev/null)" = in ]; then
    wanted="$wanted
Secure Boot is enabled
This boot was verified by the CachyOS EAC CA"
else
    expected="$expected|Secure Boot is disabled|Setup Mode|not enrolled in the firmware|recorded no certificate"
fi
printf '%s\n' "$wanted" >"$HOME/wanted"
while read -r want; do
    case "$report" in *"[ OK ] $want"*) ok "eac-check: $want" ;; *) no "eac-check: $want" ;; esac
done <"$HOME/wanted"
others=$(printf '%s\n' "$report" | grep '^\[FAIL\]' | grep -v -E "$expected")
if [ -n "$report" ] && [ -z "$others" ]; then ok "eac-check has nothing else to complain about"
else no "eac-check has nothing else to complain about" "${others:-no report}"; fi
echo "      The firmware's boot entries after the restart:"
PATH="$PATH:/usr/sbin:/sbin" efibootmgr -v 2>&1 | sed 's/^/      /' | head -n 20
bunny status 2>&1 | grep -A1 'new kernel' | sed 's/^/LOOK  bunny status: /'
CHECK
look "The runner now starts the installed system; the PASS/FAIL lines that follow come from CachyOS's kernel"
finish
