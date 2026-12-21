#!/bin/sh
# needs: spare-disk
# bunny itself as a package: a real install (ready-made programs) gets
# app-admin/bunny-bin, and the installer's copy in /usr/local/bin is gone
# once the package's bunny is there; the runner then starts the installed
# system and checks which bunny runs. Then the compiled release ebuild
# (app-admin/bunny-0.2.0, overlay PR #10) is built here with Portage.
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

# This test checks the real swap, so it turns off what keeps the tested
# bunny on other tests' installs (crate::bunny_copy::TEST_BUILD).
doas rm -f /etc/bunny-test-build

section "A real install: bunny comes as a package"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
else
    ANSWERS='bunny-test-pw-1' broot install --disk /dev/vdb --yes --no-encrypt \
        --user tester --hostname packaged --timezone UTC --keymap us \
        --licenses free --ssh --password-stdin
    status_is "the install finishes" 0
    expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
    expect "the first switch removes the installer's copy" "Removed the installer's copy of bunny"
    doas udevadm settle 2>/dev/null || true
    root=""
    for p in /dev/vdb?*; do
        [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = btrfs ] && { root=$p; break; }
    done
    doas mkdir -p /mnt/installed
    if [ -n "$root" ] && doas mount -o subvol=@ "$root" /mnt/installed; then
        cfg=$(doas cat /mnt/installed/etc/bunny/bunny.toml)
        case "$cfg" in *'"app-admin/bunny-bin"'*) pass "bunny.toml lists app-admin/bunny-bin" ;;
            *) fail "bunny.toml lists app-admin/bunny-bin" "$(printf '%s' "$cfg" | grep -n bunny)" ;; esac
        doas sh -c 'ls -d /mnt/installed/var/db/pkg/app-admin/bunny-bin-*' >/dev/null 2>&1 \
            && pass "app-admin/bunny-bin is installed" \
            || fail "app-admin/bunny-bin is installed" "$(doas ls /mnt/installed/var/db/pkg/app-admin 2>&1)"
        doas test -x /mnt/installed/usr/bin/bunny && pass "/usr/bin/bunny is there" || fail "/usr/bin/bunny is there" "missing"
        doas test -e /mnt/installed/usr/local/bin/bunny \
            && fail "the installer's copy is gone" "/usr/local/bin/bunny is still there" \
            || pass "the installer's copy is gone"
        lock=$(doas cat /mnt/installed/etc/bunny/bunny.lock 2>/dev/null)
        case "$lock" in *"app-admin/bunny-bin"*) pass "bunny.lock was written (by the package's bunny)" ;;
            *) fail "bunny.lock was written" "no app-admin/bunny-bin in it" ;; esac
        uid=$(doas grep '^tester:' /mnt/installed/etc/passwd | cut -d: -f3,4)
        doas umount /mnt/installed
        if doas mount -o subvol=@home "$root" /mnt/installed; then
            doas mkdir -p /mnt/installed/tester/.ssh
            doas cp "$HOME/.ssh/authorized_keys" /mnt/installed/tester/.ssh/authorized_keys
            doas chown -R "${uid:-1000:1000}" /mnt/installed/tester/.ssh
            doas chmod 700 /mnt/installed/tester/.ssh
            doas chmod 600 /mnt/installed/tester/.ssh/authorized_keys
            doas umount /mnt/installed
            cat > "$HOME/boot-check.sh" <<'CHECK'
# user: tester
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
w=$(command -v bunny)
[ "$w" = /usr/bin/bunny ] && ok "bunny runs from its package ($w)" || no "bunny runs from its package" "command -v bunny: ${w:-nothing}"
bunny --version >/dev/null 2>&1 && ok "bunny works ($(bunny --version))" || no "bunny works"
out=$(bunny status 2>&1)
echo "$out" | grep -q "not a package" && no "bunny status has no update warning" "$(echo "$out" | grep -A1 'not a package')" || ok "bunny status has no update warning"
CHECK
            pass "the installed system is ready to be started by the runner"
        fi
    else
        fail "the new system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    fi
fi

section "The compiled release ebuild builds (overlay PR #10)"
# The overlay's PR branch, as the bunny repository, for this one emerge.
ov=/var/db/repos/bunny-pr10
conf=/etc/portage/repos.conf/zz-bunny-pr10.conf
doas rm -rf "$ov"
if wget -q -O /tmp/ov.tar.gz https://github.com/bunny-linux/bunny-overlay/archive/refs/heads/app-admin-bunny-0.2.0.tar.gz \
    && doas mkdir -p "$ov" && doas tar -xzf /tmp/ov.tar.gz -C "$ov" --strip-components=1; then
    doas mkdir -p /etc/portage/repos.conf
    printf '[bunny]\nlocation = %s\npriority = 1000\n' "$ov" | doas tee "$conf" >/dev/null
    build=$(doas timeout 2400 emerge --oneshot --getbinpkg --quiet-build --color=n =app-admin/bunny-0.2.0 2>&1)
    if [ $? -eq 0 ] && /usr/bin/bunny --version 2>/dev/null | grep -q '0.2.0'; then
        pass "app-admin/bunny-0.2.0 compiles and installs ($(/usr/bin/bunny --version))"
    else
        fail "app-admin/bunny-0.2.0 compiles and installs" "$(printf '%s\n' "$build" | tail -15)"
    fi
    case "$build" in *"Fetching"*"crates.io"*|*"Downloading crates"*) fail "nothing is downloaded while it builds" "cargo downloaded crates" ;;
        *) pass "nothing is downloaded while it builds" ;; esac
    doas emerge --unmerge --quiet app-admin/bunny >/dev/null 2>&1 || true
    doas rm -f "$conf"
else
    fail "the overlay's PR branch downloads" "wget failed"
fi
look "The runner starts the installed system after this test (its PASS/FAIL lines follow)"
finish
