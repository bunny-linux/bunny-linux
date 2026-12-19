#!/bin/sh
# needs: spare-disk
# schedule: daytime
# failure case: the second install of the same bunny.toml differs from the first: the packages, their USE flags or the settings bunny writes are listed side by side
# Same config, same system: Bunny's NixOS-like promise, tested (the
# maintainer, December 19). The same bunny.toml installed twice on the
# spare disk, one after the other, and what each install made compared:
#   - the packages and each one's USE flags
#   - what bunny writes: make.conf, package.use, package.accept_keywords,
#     package.license, the world file, the services that start, the users,
#     the host name, fstab (with the disk's IDs left out: those differ on
#     purpose)
# A difference there is a FAIL. Only newer versions of the same packages
# (Gentoo's tree moved on between the two installs, which bunny doesn't pin
# yet) is a LOOK line, with the versions that changed.
# A daytime test (# schedule: daytime): two installs take an hour or more,
# so the nightly run of main leaves it out unless it's named.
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

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was installed: run it with tools/test-prs.sh --main same-config-twice"
    finish
fi

section "One config"
rm -f same.toml
# Answer 1 to "How should programs be installed?" (ready-made).
ANSWERS='1' b install --new-config same.toml --user tester --hostname same --licenses firmware
status_is "the config is written" 0

m=/mnt/installed

mount_installed() {
    doas udevadm settle 2>/dev/null || true
    efi=""; root=""
    for p in /dev/vdb?*; do
        case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
            vfat) [ -z "$efi" ] && efi=$p ;;
            btrfs) [ -z "$root" ] && root=$p ;;
        esac
    done
    doas mkdir -p "$m"
    doas mount -o subvol=@ "$root" "$m" && doas mount "$efi" "$m/boot"
}

unmount_installed() {
    doas umount "$m/boot" 2>/dev/null
    doas umount "$m" 2>/dev/null
}

# What an install made, one line per thing, sorted, in $1 (packages with
# versions) and $2 (everything else, packages without versions).
manifest() {
    doas sh -c '
        m=$1
        cd "$m/var/db/pkg" || exit 1
        for d in */*/; do
            d=${d%/}
            printf "%s %s\n" "$d" "$(tr " " "\n" <"$d/USE" 2>/dev/null | grep -v "^$" | sort | tr "\n" " ")"
        done
    ' sh "$m" | sort >"$1"
    {
        # The same packages without their versions, and their USE flags.
        sed 's|^\([^/]*/[^ ]*\)-[0-9][^ ]* |\1 |' "$1" | sed 's/^/package /'
        for f in make.conf package.use package.accept_keywords package.license package.mask package.unmask; do
            p="$m/etc/portage/$f"
            if doas test -d "$p"; then
                doas find "$p" -type f | sort | while read -r file; do
                    doas sed "s|^|portage ${file#"$m"/etc/portage/}: |" "$file"
                done
            elif doas test -f "$p"; then
                doas sed "s|^|portage $f: |" "$p"
            fi
        done
        doas sed 's/^/world /' "$m/var/lib/portage/world"
        for level in boot default sysinit; do
            doas ls "$m/etc/runlevels/$level" 2>/dev/null | sed "s/^/service $level: /"
        done
        doas cut -d: -f1,6,7 "$m/etc/passwd" | sed 's/^/user /'
        doas cat "$m/etc/hostname" 2>/dev/null | sed 's/^/hostname /'
        # The disk's IDs differ on purpose between two installs.
        doas grep -v '^[[:space:]]*#' "$m/etc/fstab" | grep -v '^[[:space:]]*$' |
            sed -e 's/UUID=[^[:space:]]*/UUID=…/g' -e 's/^/fstab /'
    } | sort >"$2"
}

install_once() {
    unmount_installed
    started=$(date +%s)
    ANSWERS='bunny-test-pw-1' broot install --config same.toml --disk /dev/vdb --yes --no-encrypt \
        --user tester --hostname same --timezone UTC --keymap us --password-stdin
    status_is "install $1 finishes" 0
    expect "install $1 says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
    refuse "install $1: no panic" "panicked at"
    [ "$code" = 0 ] || { show; finish; }
    echo "      (install $1 took $((($(date +%s) - started) / 60)) minutes)"
    if ! mount_installed; then
        fail "install $1 mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
        finish
    fi
    manifest "$HOME/versions-$1.txt" "$HOME/system-$1.txt"
    [ -s "$HOME/system-$1.txt" ] && pass "what install $1 made is written down ($(grep -c '^package ' "$HOME/system-$1.txt") packages)" ||
        fail "what install $1 made is written down"
    unmount_installed
}

section "Install it once"
install_once 1
section "Install it again, on the same disk"
install_once 2

section "The two systems are the same"
if diff -u "$HOME/system-1.txt" "$HOME/system-2.txt" >"$HOME/system.diff"; then
    pass "the same packages, USE flags, settings, services and users"
else
    fail "the same packages, USE flags, settings, services and users" \
        "$(grep '^[-+][^-+]' "$HOME/system.diff" | head -n 40 | sed 's/^-/first:  /; s/^+/second: /')"
fi
if diff "$HOME/versions-1.txt" "$HOME/versions-2.txt" >/dev/null; then
    pass "the same versions too"
else
    look "Some versions differ (Gentoo's tree moved on between the installs; bunny doesn't pin it yet): $(diff "$HOME/versions-1.txt" "$HOME/versions-2.txt" | grep '^[<>]' | cut -d' ' -f1,2 | head -n 10 | tr '\n' ' ')"
fi
finish
