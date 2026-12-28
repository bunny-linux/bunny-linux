#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/configs/flatpak.toml
# needs: file tests/vm/configs/hyprland.toml
# needs: file tests/vm/configs/limine-encrypted.toml
# needs: file tests/vm/configs/minimal.toml
# needs: file tests/vm/configs/use-flags-and-source.toml
# failure case: a config whose install doesn't finish its first switch (or leaves no bunny.lock) is a FAIL with bunny's own words, not a pass because "it's installed" was printed
# Different configs, one each night (fixes list, item 13). The bunny.toml
# files in tests/vm/configs/ are installed for real, one a night, taking
# turns by the day of the year, so the nightly run of main stays about the
# same length while every config is installed every few nights. First,
# every config is checked (`bunny check`, seconds); then tonight's is
# installed onto the spare disk, its result checked on the disk, and (for
# all but the encrypted one) the runner starts it and checks it from inside.
#
# By hand, in a test VM with a spare disk, pick a config by name:
#   CONFIG=hyprland sh configs-each-night.sh
# A new config: put it in tests/vm/configs/, add its "# needs: file" line
# above, and its own checks in config_checks and boot_checks below.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# Like b, as root: a real install needs it (bunny install doesn't ask for
# doas itself). Sets out and code, which lib.sh's checks read.
broot() {
    # shellcheck disable=SC2034
    out=$(printf '%s\n' "${ANSWERS:-}" | doas "$BUNNY" "$@" 2>&1)
    # shellcheck disable=SC2034
    code=$?
    ANSWERS=""
    return 0
}

password='bunny-test-pw-1'
m=/mnt/installed

# The configs, by name, from this script's own "# needs: file" lines (the
# runner puts those files in the home folder), so a new config is one line.
names=$(sed -n 's|^# needs: file tests/vm/configs/\(.*\)\.toml$|\1|p' "$0" | tr '\n' ' ')
if [ -z "$names" ]; then
    fail "this test lists its configs" "no \"# needs: file tests/vm/configs/…\" lines in $0"
    finish
fi

section "Every config is there and passes bunny check"
for name in $names; do
    if [ ! -s "$HOME/$name.toml" ]; then
        fail "$name.toml reached the VM" "it isn't in $HOME: the runner puts files named on \"# needs: file\" lines there"
        continue
    fi
    b check "$name.toml"
    if [ "$code" = 0 ]; then pass "$name.toml passes bunny check"
    else fail "$name.toml passes bunny check" "$out"; fi
done

# Tonight's: the day of the year picks one, so each is installed every few
# nights. %j is zero-padded ("008"), which sh would read as octal: strip it.
count=$(echo $names | wc -w)
day=$(date +%j | sed 's/^0*//')
index=$(( ${day:-0} % count + 1 ))
tonight=${CONFIG:-$(echo $names | cut -d' ' -f"$index")}
tomorrow=$(echo $names | cut -d' ' -f"$(( index % count + 1 ))")
if [ -n "${CONFIG:-}" ]; then
    look "Installed tonight: $tonight (picked by hand with CONFIG)"
else
    look "Installed tonight: $tonight (day $day of the year; tomorrow: $tomorrow). The configs are in tests/vm/configs/"
fi
case " $names " in
    *" $tonight "*) ;;
    *) fail "CONFIG names one of the configs" "\"$tonight\" isn't one of: $names"; finish ;;
esac

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was installed: run it with tools/test-prs.sh --main configs-each-night"
    finish
fi

# Encryption is chosen at install, not in the config: only the
# limine-encrypted config is installed encrypted.
encrypt="--no-encrypt"
if [ "$tonight" = limine-encrypted ]; then
    encrypt=""
    # The installer needs cryptsetup, which the test VM (an installed
    # Gentoo, not the live USB) doesn't have. It's a small ready-made
    # package.
    if ! doas sh -c 'command -v cryptsetup' >/dev/null 2>&1; then
        doas emerge --quiet --oneshot --getbinpkg sys-fs/cryptsetup >"$HOME/cryptsetup.out" 2>&1
    fi
    if ! doas sh -c 'command -v cryptsetup' >/dev/null 2>&1; then
        # Not bunny's fault, but installing it unencrypted would test
        # something else under this config's name.
        fail "cryptsetup is in the test VM (the encrypted install needs it)" \
            "emerge couldn't install it: $(tail -n 3 "$HOME/cryptsetup.out" | tr '\n' ' '). This is the test machine's problem, not bunny's."
        finish
    fi
fi

section "Installing $tonight.toml onto the spare disk"
cp "$HOME/$tonight.toml" "$HOME/tonight.toml"
# A mark of our own, to find on the installed system.
printf '\n# nightly-config: %s\n' "$tonight" >>"$HOME/tonight.toml"
started=$(date +%s)
# shellcheck disable=SC2086 # $encrypt is one option or none
ANSWERS="$password" broot install --config tonight.toml --disk /dev/vdb --yes $encrypt \
    --user tester --hostname nightly --timezone UTC --keymap us --ssh --password-stdin
minutes=$(( ($(date +%s) - started + 59) / 60 ))
printf '%s\n' "$out" >"$HOME/install.out"
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
# A repository's server answering with an error (codeberg.org gave
# hyproverlay a 504 on December 28) stops the first switch, after bunny has
# tried three times. That's the server's moment, not bunny's: nothing this
# test is for could be checked, so it says NOT TESTED instead of failing
# eleven checks it never got to. Only that message counts; any other reason
# the first switch stopped still fails below.
if printf '%s' "$out" | grep -q "The first bunny switch didn't finish" \
    && printf '%s' "$out" | grep -q "on the server's side, not this computer's connection"; then
    look "NOT TESTED: $tonight.toml. A repository's server answered with an error on all of bunny's tries, so the first switch stopped (rightly, with a message saying so) and nothing after it could be checked. The next run will try again. What bunny said:"
    printf '%s\n' "$out" | grep -B12 -A3 "on the server's side, not this computer's connection" | sed 's/^/      | /'
    finish
fi
# The install says "installed" even when its first switch didn't apply the
# config (the system still starts): for this test that's the failure.
refuse "the first switch applied the config" "The first bunny switch didn't finish"
# refuse shows the end of the output, but the reason is printed before the
# switch stops, a page further up. Without it the report can't say why.
if printf '%s' "$out" | grep -q "The first bunny switch didn't finish"; then
    echo "      What bunny printed before it stopped:"
    printf '%s\n' "$out" | sed "/The first bunny switch didn't finish/q" | tail -n 45 | sed 's/^/      | /'
    log=$(doas sh -c 'ls -t /var/log/bunny/*-install.log 2>/dev/null' | head -n 1)
    echo "      The end of what the tools printed (${log:-no install log}):"
    [ -z "$log" ] || doas tail -n 45 "$log" | sed 's/^/      | /'
fi
refuse "the config lists what this computer needs to start" "Your config doesn't list some packages this computer needs to start"
refuse "bunny.lock was written" "Couldn't write bunny.lock"
refuse "no panic" "panicked at"
look "The install took about $minutes minutes"
if [ "$code" != 0 ] || ! printf '%s' "$out" | grep -q "is installed on /dev/vdb"; then
    look "The end of what the install printed: $(tail -n 15 "$HOME/install.out" | tr '\n' ' ')"
    finish
fi

section "The installed system, on the disk"
doas udevadm settle 2>/dev/null || true
efi=""; root=""; luks=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
        crypto_LUKS) [ -z "$luks" ] && luks=$p ;;
    esac
done
if [ -n "$luks" ]; then
    # What the startup image does when the person types the password.
    if printf '%s' "$password" | doas cryptsetup open --key-file=- "$luks" bunny-nightly; then
        pass "the encrypted partition unlocks with the password ($luks)"
        root=/dev/mapper/bunny-nightly
    else
        fail "the encrypted partition unlocks with the password" "cryptsetup open $luks refused it"
        finish
    fi
elif [ -z "$encrypt" ]; then
    fail "the disk is encrypted" "no LUKS partition on /dev/vdb: $(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
fi
doas mkdir -p "$m"
if [ -z "$root" ] || ! doas mount -o subvol=@ "$root" "$m"; then
    fail "the new system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
if [ -z "$efi" ] || ! doas mount "$efi" "$m/boot"; then
    fail "the EFI partition mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    doas umount "$m"
    finish
fi
pass "the new system and its EFI partition mount"

# Checks on the disk, as root. Each prints its own PASS or FAIL.
has() {  # has "what" <file> <text>
    if doas grep -q -- "$3" "$m/$2" 2>/dev/null; then pass "$1"
    else fail "$1" "$2: $(doas grep -m 3 -i -- "${4:-$3}" "$m/$2" 2>&1 | tr '\n' ' ')"; fi
}
installed() {  # installed <category/name>: prints its /var/db/pkg folder
    doas sh -c "ls -d $m/var/db/pkg/$1-[0-9]* 2>/dev/null" | head -n 1
}
package() {  # package "what" <category/name>
    if [ -n "$(installed "$2")" ]; then pass "$1 ($2)"
    else fail "$1 ($2)" "not in /var/db/pkg"; fi
}
use_of() {  # use_of <category/name>: the USE flags it was built with
    dir=$(installed "$1")
    [ -n "$dir" ] && doas cat "$dir/USE" 2>/dev/null
}

has "the installed bunny.toml is tonight's config" etc/bunny/bunny.toml "# nightly-config: $tonight" nightly-config
doas test -s "$m/etc/bunny/bunny.lock" && pass "bunny.lock is there" || fail "bunny.lock is there" "missing or empty"
has "it says Bunny Linux" etc/os-release "Bunny Linux" NAME
has "make.conf has the config's licences" etc/portage/make.conf 'ACCEPT_LICENSE="-\* @FREE @BINARY-REDISTRIBUTABLE"' ACCEPT_LICENSE

# What only tonight's config asks for.
config_checks() {
    case "$tonight" in
        minimal)
            package "git is installed" dev-vcs/git
            package "bunny is installed as a package" app-admin/bunny-bin
            ;;
        hyprland)
            package "Hyprland is installed" gui-wm/hyprland
            package "kitty is installed" x11-terms/kitty
            package "the font is installed" media-fonts/dejavu
            package "elogind came with [desktop] (it hands the screen to Hyprland)" sys-auth/elogind
            has "the wayland USE flag is on for everything" etc/portage/make.conf '^USE=".*wayland' '^USE='
            doas sh -c "grep -rqs hyproverlay $m/etc/portage/repos.conf" \
                && pass "hyproverlay is set up as a repository" \
                || fail "hyproverlay is set up as a repository" "not in /etc/portage/repos.conf"
            if doas grep -q 'gui-libs/aquamarine' "$m/etc/bunny/bunny.toml"; then
                pass "the first switch added Hyprland's libraries' testing versions to bunny.toml"
            else
                look "bunny.toml has no gui-libs/aquamarine line: hyproverlay may have marked it stable, or the switch found another way"
            fi
            ;;
        limine-encrypted)
            doas test -s "$m/boot/EFI/limine/BOOTX64.EFI" && pass "Limine is on the EFI partition" \
                || fail "Limine is on the EFI partition" "no /boot/EFI/limine/BOOTX64.EFI"
            doas test -e "$m/boot/grub" && fail "no GRUB on the EFI partition" "/boot/grub exists" \
                || pass "no GRUB on the EFI partition"
            uuid=$(doas blkid -s UUID -o value "$luks")
            has "Limine's menu unlocks this disk (rd.luks.uuid)" boot/limine/limine.conf "rd.luks.uuid=$uuid" cmdline
            has "the host file says the disk is encrypted" etc/bunny/hosts/nightly.toml "encrypted = true" encrypt
            # The startup image must be able to ask for the password.
            kernel=$(doas sh -c "ls $m/boot/vmlinuz-* 2>/dev/null" | head -n 1 | sed 's|.*/vmlinuz-||')
            if [ -z "$kernel" ]; then
                fail "there's a kernel in /boot" "none"
            elif listing=$(doas chroot "$m" lsinitrd "/boot/initramfs-$kernel.img" 2>/dev/null) \
                && [ -n "$listing" ]; then
                printf '%s' "$listing" | grep -q 'cryptsetup' \
                    && pass "the startup image has cryptsetup (it asks for the password)" \
                    || fail "the startup image has cryptsetup (it asks for the password)" "lsinitrd lists no cryptsetup in initramfs-$kernel.img"
            else
                look "Couldn't list the startup image with lsinitrd, so whether it has cryptsetup wasn't checked"
            fi
            ;;
        use-flags-and-source)
            case " $(use_of app-misc/tmux) " in *" vim-syntax "*) pass "tmux was built with vim-syntax" ;;
                *) fail "tmux was built with vim-syntax" "USE: $(use_of app-misc/tmux)" ;; esac
            # Portage notes BINPKGMD5 for a package it installed from a
            # prebuilt copy; one compiled here has none.
            dir=$(installed app-misc/tmux)
            if [ -z "$dir" ]; then fail "tmux was compiled here (prebuilt = false)" "tmux isn't installed"
            elif doas test -e "$dir/BINPKGMD5"; then fail "tmux was compiled here (prebuilt = false)" "$dir has BINPKGMD5: it came prebuilt"
            else pass "tmux was compiled here (prebuilt = false)"; fi
            if [ -z "$(installed app-editors/nano)" ]; then
                fail "nano was built without spell" "nano isn't installed"
            else
                case " $(use_of app-editors/nano) " in
                    *" spell "*) fail "nano was built without spell" "USE: $(use_of app-editors/nano)" ;;
                    *) pass "nano was built without spell" ;;
                esac
            fi
            case " $(use_of sys-process/htop) " in *" lm-sensors "*) pass "htop was built with lm-sensors" ;;
                *) fail "htop was built with lm-sensors" "USE: $(use_of sys-process/htop)" ;; esac
            package "lm-sensors came with it" sys-apps/lm-sensors
            ;;
        flatpak)
            package "Flatpak came with [flatpak]" sys-apps/flatpak
            doas test -d "$m/var/lib/flatpak/app/io.mpv.Mpv" \
                && pass "mpv is installed system-wide (Flatpak)" \
                || fail "mpv is installed system-wide (Flatpak)" "no /var/lib/flatpak/app/io.mpv.Mpv: $(grep -i -m 3 'flatpak' "$HOME/install.out" | tr '\n' ' ')"
            ;;
    esac
}
config_checks
doas umount "$m/boot"

# The runner starts the installed system after this test when it finds
# ~/boot-check.sh; it can't type a disk password, so not the encrypted one.
if [ -n "$luks" ]; then
    doas umount "$m"
    doas cryptsetup close bunny-nightly
    look "The encrypted install isn't started: the runner can't type the disk password at start yet (Bunny has no TPM unlock yet). Its disk was checked above, unlocked with the password"
    finish
fi

# Let the runner log in to the installed system (the test key into
# tester's home, on @home) and check it from inside.
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
doas umount "$m"
if ! doas mount -o subvol=@home "$root" "$m"; then
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
    finish
fi
doas mkdir -p "$m/tester/.ssh"
doas cp "$HOME/.ssh/authorized_keys" "$m/tester/.ssh/authorized_keys"
doas chown -R "${uid:-1000:1000}" "$m/tester/.ssh"
doas chmod 700 "$m/tester/.ssh"
doas chmod 600 "$m/tester/.ssh/authorized_keys"
doas umount "$m"

# The checks the runner runs on the started system, as tester. bunny
# status: a ✗ line on a fresh install of a tested config is a FAIL; ⚠ lines
# are shown to look at.
{
    cat <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
grep -q 'Bunny Linux' /etc/os-release && ok "it says Bunny Linux (/etc/os-release)" || no "it says Bunny Linux" "$(head -2 /etc/os-release)"
grep -q ' / btrfs .*subvol=/@' /proc/mounts && ok "/ is the @ subvolume" || no "/ is the @ subvolume" "$(grep ' / ' /proc/mounts)"
out=$(bunny status 2>&1)
if echo "$out" | grep -q 'Last change'; then ok "bunny status works"; else no "bunny status works" "$(echo "$out" | tail -3)"; fi
# (status's last line explains the marks, so it has a ✗ of its own.)
bad=$(echo "$out" | grep '✗' | grep -v '^Things marked')
if [ -z "$bad" ]; then ok "bunny status has no ✗ line"; else no "bunny status has no ✗ line" "$(echo "$bad" | head -n 5)"; fi
echo "$out" | grep '⚠' | head -n 5 | sed 's/^ */LOOK  bunny status: /'
CHECK
    case "$tonight" in
        hyprland) cat <<'CHECK'
if command -v Hyprland >/dev/null 2>&1 || command -v hyprland >/dev/null 2>&1; then ok "Hyprland is on the PATH"; else no "Hyprland is on the PATH" "neither Hyprland nor hyprland"; fi
rc-service elogind status >/dev/null 2>&1 && ok "elogind is running" || no "elogind is running" "$(rc-service elogind status 2>&1 | tail -1)"
CHECK
        ;;
        flatpak) cat <<'CHECK'
flatpak list --system --app --columns=application 2>/dev/null | grep -qx io.mpv.Mpv && ok "flatpak lists mpv system-wide" || no "flatpak lists mpv system-wide" "$(flatpak list --system --app 2>&1 | head -3)"
CHECK
        ;;
        use-flags-and-source) cat <<'CHECK'
tmux -V >/dev/null 2>&1 && ok "tmux runs ($(tmux -V))" || no "tmux runs" "$(tmux -V 2>&1)"
CHECK
        ;;
    esac
} >"$HOME/boot-check.sh"
pass "the installed system is ready to be started by the runner"
look "The runner starts the installed system after this test (its PASS/FAIL lines follow)"
finish
