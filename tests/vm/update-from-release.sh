#!/bin/sh
# needs: spare-disk
# failure case: the update's switch is stopped half-way (Ctrl+C to its whole process group), then run again
# Updating from the last release (the fixes-only week, item 11). Everyone on
# 0.1 alpha meets the next bunny by updating, not by installing fresh, so:
#   1. a real install onto the spare disk with the *released* bunny
#      (v0.2.0, downloaded from the release and checked against its
#      published checksum);
#   2. that installed system updated to this build's bunny, the way a 0.1
#      alpha system gets it (the installer's copy in /usr/local/bin replaced,
#      as "Getting bunny" says for downloading a release yourself), then this
#      bunny reads what the old one wrote (status, plan, generations) and
#      switches with one small change (Go), inside the new system;
#   3. the failure case: that switch stopped with Ctrl+C while it installs,
#      then the same command run again finishes it;
#   4. the runner then starts the updated system: it starts, this build's
#      bunny is the one that runs, `bunny status` has no ✗ and no unfinished
#      switch, and undo still goes back to before the update (a rollback to
#      the generation the update's switch saved, checked on the disk).
# The VM and its spare disk are thrown away afterwards, so nothing is tidied.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The released bunny and its published checksum (bunny-x86_64-linux.sha256
# in the v0.2.0 release). Pinned here, so a replaced download is a FAIL.
RELEASE=v0.2.0
RELEASE_SHA256=e7368308c7705f4deeb15a6f13040812e56c477b244459c7274e1177b0c2cdeb
RELEASE_URL="https://github.com/bunny-linux/bunny-linux/releases/download/$RELEASE/bunny-x86_64-linux"

m=/mnt/installed

# Runs a command inside the installed system as root, keeping its output in
# $out and its status in $code (like b).
inside() {
    # shellcheck disable=SC2034
    out=$(doas chroot "$m" "$@" 2>&1 </dev/null)
    # shellcheck disable=SC2034
    code=$?
    return 0
}

snapshots() { doas ls "$m/.snapshots" 2>/dev/null | grep '^bunny-[0-9-]*$' | sort; }
emerge_log_lines() { doas sh -c "wc -l < '$m/var/log/emerge.log'" 2>/dev/null || echo 0; }

if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so nothing was installed: run it with tools/test-prs.sh"
    finish
fi

# ---------------------------------------------------------------------------
section "The released bunny ($RELEASE)"
if wget -q -O "$HOME/bunny-release" "$RELEASE_URL"; then
    pass "the $RELEASE release's bunny downloads"
else
    fail "the $RELEASE release's bunny downloads" "wget $RELEASE_URL failed"
    finish
fi
got=$(sha256sum "$HOME/bunny-release" | cut -d' ' -f1)
if [ "$got" = "$RELEASE_SHA256" ]; then
    pass "it matches the release's published checksum"
else
    fail "it matches the release's published checksum" "got $got"
    finish
fi
chmod +x "$HOME/bunny-release"
old_version=$("$HOME/bunny-release" --version 2>&1)
new_version=$("$BUNNY" --version 2>&1)
echo "      (released: $old_version; this build: $new_version)"

# ---------------------------------------------------------------------------
section "A real install with the released bunny"
started=$(date +%s)
out=$(printf 'bunny-test-pw-1\n' | doas "$HOME/bunny-release" install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname updated --timezone UTC --keymap us --ssh --password-stdin 2>&1)
code=$?
status_is "the $RELEASE install finishes" 0
expect "it says it's installed" "Bunny Linux is installed on /dev/vdb"
refuse "no panic" "panicked at"
echo "      (the install took $((($(date +%s) - started) / 60)) minutes)"
# The released installer still shares /run with the new system, so a newer
# OpenSSH in it can end this VM's SSH server (own-run.sh tests the fix). The
# runner needs it to start the installed system: started again here.
doas rc-service sshd restart >/dev/null 2>&1
[ "$code" = 0 ] || finish

doas udevadm settle 2>/dev/null || true
efi=""; root=""
for p in /dev/vdb?*; do
    case "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" in
        vfat) [ -z "$efi" ] && efi=$p ;;
        btrfs) [ -z "$root" ] && root=$p ;;
    esac
done
doas mkdir -p "$m"
if [ -z "$root" ] || ! doas mount -o subvol=@ "$root" "$m"; then
    fail "the installed system mounts" "$(doas blkid /dev/vdb?* 2>&1 | tr '\n' ' ')"
    finish
fi
# As the installer does: the network's settings, then /proc, /sys, /dev and
# /run, then the installed system's own fstab (the snapshots, /home, /boot).
doas cp --dereference /etc/resolv.conf "$m/etc/"
doas mount --types proc /proc "$m/proc"
for d in sys dev; do doas mount --rbind "/$d" "$m/$d" && doas mount --make-rslave "$m/$d"; done
doas mount -t tmpfs -o mode=0755,nosuid,nodev tmpfs "$m/run" && doas mkdir -p "$m/run/lock" "$m/run/udev" \
    && doas mount --bind /run/udev "$m/run/udev"
inside mount -a -t btrfs,vfat
if [ "$code" = 0 ] && doas mountpoint -q "$m/.snapshots" && doas mountpoint -q "$m/boot"; then
    pass "the installed system's own mounts are in place (snapshots, /boot)"
else
    fail "the installed system's own mounts are in place (snapshots, /boot)" "$out"
    finish
fi

# Where the old bunny is: 0.1 alpha's installer leaves its copy in
# /usr/local/bin; a system that already has bunny's package has /usr/bin.
if doas test -x "$m/usr/local/bin/bunny"; then
    where=/usr/local/bin/bunny
elif doas test -x "$m/usr/bin/bunny"; then
    where=/usr/bin/bunny
else
    fail "the installed system has a bunny" "neither /usr/local/bin/bunny nor /usr/bin/bunny"
    finish
fi
inside "$where" --version
pass "the installed system has bunny at $where ($out)"
before_snaps=$(snapshots)
old_gen=$(printf '%s\n' "$before_snaps" | tail -n 1)
echo "      (generations saved by $RELEASE: $(printf '%s\n' "$before_snaps" | grep -c . ), the newest: ${old_gen:-none})"

# ---------------------------------------------------------------------------
section "Updated to this build's bunny"
doas install -m 755 "$BUNNY" "$m$where"
build_sum=$(sha256sum "$BUNNY" | cut -d' ' -f1)
[ "$(doas sha256sum "$m$where" | cut -d' ' -f1)" = "$build_sum" ] &&
    pass "this build is now $where in the installed system" ||
    fail "this build is now $where in the installed system"

inside bunny status
refuse "bunny status reads what $RELEASE wrote (no panic)" "panicked at"
echo "$out" | sed 's/^/      | /'
look "bunny status on the $RELEASE system, right after the update (above): does every line make sense for an older system?"
inside bunny plan /etc/bunny/bunny.toml
refuse "bunny plan reads the $RELEASE config (no panic)" "panicked at"
[ "$code" -le 1 ] && pass "bunny plan works on the $RELEASE config (exit $code)" ||
    { fail "bunny plan works on the $RELEASE config" "exit $code"; show; }
inside bunny generations
status_is "bunny generations works" 0
refuse "bunny generations: no panic" "panicked at"
listed=$(printf '%s\n' "$out" | grep -cE '^ *[0-9]+\. ')
saved=$(printf '%s\n' "$before_snaps" | grep -c .)
if [ "$listed" -ge "$saved" ]; then
    pass "it lists every generation $RELEASE saved ($saved)"
else
    fail "it lists every generation $RELEASE saved" "$saved saved, $listed listed"
    show
fi

# ---------------------------------------------------------------------------
section "The update's switch, stopped with Ctrl+C"
cfg="$m/etc/bunny/bunny.toml"
if doas grep -q '^packages = \[' "$cfg"; then
    doas sed -i '/^packages = \[/a\  "dev-lang/go",' "$cfg"
fi
doas grep -q '"dev-lang/go"' "$cfg" && pass "the config now lists Go" ||
    { fail "the config now lists Go" "no 'packages = [' line in /etc/bunny/bunny.toml"; finish; }
lines=$(emerge_log_lines)
# As in a terminal, the signal goes to the switch's whole process group:
# setsid gives it one of its own.
rm -f /tmp/update-ctrlc.out /tmp/update-ctrlc.code
(
    setsid doas chroot "$m" bunny switch --yes /etc/bunny/bunny.toml </dev/null >/tmp/update-ctrlc.out 2>&1
    echo $? >/tmp/update-ctrlc.code
) &
i=0; emerging=""
while [ $i -lt 900 ] && [ ! -s /tmp/update-ctrlc.code ]; do
    [ "$(emerge_log_lines)" -gt "$lines" ] && { emerging=1; break; }
    sleep 1
    i=$((i + 1))
done
pid=$(pgrep -o -f "chroot $m bunny switch" || true)
if [ -n "$emerging" ] && [ -n "$pid" ]; then
    pgid=$(ps -o pgid= -p "$pid" | tr -d ' ')
    sleep 2
    doas kill -INT -- "-$pgid"
    pass "Ctrl+C was pressed once emerge had started"
else
    fail "Ctrl+C was pressed once emerge had started" "emerge didn't start within 15 minutes"
fi
i=0
while [ ! -s /tmp/update-ctrlc.code ] && [ $i -lt 300 ]; do
    sleep 1
    i=$((i + 1))
done
out=$(cat /tmp/update-ctrlc.out)
code=$(cat /tmp/update-ctrlc.code 2>/dev/null || echo "still running")
failed_with_error "the switch stops with an error"
expect "it says it was stopped with Ctrl+C" "Stopped with Ctrl+C"
refuse "it doesn't claim it finished" "This system now matches"
refuse "no panic" "panicked at"
inside bunny status
expect "bunny status says the switch didn't finish" "Unfinished"
refuse "bunny status: no panic" "panicked at"

# ---------------------------------------------------------------------------
section "The same command, run again"
inside bunny switch --yes /etc/bunny/bunny.toml
status_is "the switch finishes" 0
expect "it says the system matches the config" "This system now matches"
refuse "no panic" "panicked at"
[ "$code" = 0 ] || show
doas test -x "$m/usr/bin/go" && pass "Go is installed" || fail "Go is installed" "no /usr/bin/go"
inside bunny status
refuse "bunny status no longer says Unfinished" "Unfinished"
# Inside the new system (not started yet) the start's own lines can't be
# right; the ✗ check that counts is on the started system, below.
# Status lines start with their mark; the footer ("Things marked ⚠ or ✗
# need a look") isn't one.
x=$(printf '%s\n' "$out" | grep '^✗')
[ -z "$x" ] || look "bunny status inside the not-yet-started system has ✗ lines: $x"
if doas test -x "$m$where" && [ "$(doas sha256sum "$m$where" | cut -d' ' -f1)" = "$build_sum" ]; then
    pass "this build is still $where after the switch"
elif doas test -x "$m/usr/bin/bunny"; then
    look "The switch replaced $where (now: $(doas chroot "$m" /usr/bin/bunny --version 2>&1)); this build was put back for the start"
    doas install -m 755 "$BUNNY" "$m$where"
else
    fail "bunny is still there after the switch" "no $where and no /usr/bin/bunny"
fi
new_snaps=$(snapshots)
back_to=$(printf '%s\n' "$new_snaps" | while read -r s; do
    printf '%s\n' "$before_snaps" | grep -qxF "$s" || echo "$s"
done | head -n 1)
if [ -n "$back_to" ]; then
    pass "the update's switch saved a generation to go back to ($back_to)"
else
    fail "the update's switch saved a generation to go back to" "snapshots: $(printf '%s\n' "$new_snaps" | tr '\n' ' ')"
fi
# bunny's entries are in /boot/grub/bunny.cfg, which GRUB reads when the
# menu is shown.
if doas grep -q "Undo the last change" "$m/boot/grub/bunny.cfg" 2>/dev/null; then
    pass "the boot menu has \"Undo the last change\" ($(doas grep -o "Undo the last change[^']*" "$m/boot/grub/bunny.cfg" | head -n 1))"
else
    fail "the boot menu has \"Undo the last change\"" "not in /boot/grub/bunny.cfg"
fi

# ---------------------------------------------------------------------------
section "Ready for the runner to start the updated system"
uid=$(doas grep '^tester:' "$m/etc/passwd" | cut -d: -f3,4)
# The checks there need root without a password (the rollback): for this
# throwaway test disk only.
printf 'tester ALL=(ALL:ALL) NOPASSWD: ALL\n' | doas tee "$m/etc/sudoers.d/zz-bunny-test" >/dev/null
doas chmod 440 "$m/etc/sudoers.d/zz-bunny-test"
for d in proc sys dev run; do doas umount -R "$m/$d" 2>/dev/null; done
doas umount -R "$m" 2>/dev/null
if doas mount -o subvol=@home "$root" "$m"; then
    doas mkdir -p "$m/tester/.ssh"
    doas cp "$HOME/.ssh/authorized_keys" "$m/tester/.ssh/authorized_keys"
    doas chown -R "${uid:-1000:1000}" "$m/tester/.ssh"
    doas chmod 700 "$m/tester/.ssh"
    doas chmod 600 "$m/tester/.ssh/authorized_keys"
    doas umount "$m"
    # The values the checks need are written in; the rest stays as is.
    {
        echo '# user: tester'
        echo "build_sum=$build_sum"
        echo "back_to=$back_to"
        echo "old_gen=$old_gen"
        cat <<'CHECK'
ok() { echo "PASS  $1"; }
no() { echo "FAIL  $1"; [ -n "${2:-}" ] && echo "      $2"; }
w=$(command -v bunny)
sum=$(sha256sum "$w" 2>/dev/null | cut -d' ' -f1)
[ "$sum" = "$build_sum" ] && ok "the updated bunny is the one that runs ($w, $(bunny --version))" ||
    no "the updated bunny is the one that runs" "command -v bunny: ${w:-nothing}, $(bunny --version 2>&1)"
out=$(bunny status 2>&1)
echo "--- bunny status:"; echo "$out" | head -n 30
case "$out" in *"panicked at"*) no "bunny status: no panic" ;; *) ok "bunny status: no panic" ;; esac
x=$(echo "$out" | grep '^✗')
[ -z "$x" ] && ok "bunny status has no ✗" || no "bunny status has no ✗" "$x"
echo "$out" | grep -q 'Unfinished' && no "bunny status: no unfinished switch" "$(echo "$out" | grep -A2 Unfinished)" ||
    ok "bunny status: no unfinished switch"
echo "$out" | grep '^⚠' | grep -qv '^⚠ bunny ' && echo "LOOK  bunny status on the updated system has ⚠ lines other than \"bunny: not a package\" (expected on a 0.1 alpha system; above)"
command -v go >/dev/null 2>&1 && ok "Go, from the update's switch, is there" || no "Go, from the update's switch, is there"
gens=$(bunny generations 2>&1)
echo "--- bunny generations:"; echo "$gens" | head -n 12
said=$(sudo -n bunny rollback --yes "$back_to" 2>&1); rc=$?
echo "--- sudo bunny rollback --yes $back_to:"; echo "$said" | tail -n 12
[ "$rc" = 0 ] && ok "undo to before the update is ready for the restart" || no "undo to before the update is ready for the restart" "exit $rc"
dev=$(findmnt -n -o SOURCE / | sed 's/\[.*//')
sudo -n mkdir -p /mnt/top
if sudo -n mount -o ro,subvolid=5 "$dev" /mnt/top; then
    if sudo -n test -e /mnt/top/@/usr/bin/go; then
        no "the next start is the system from before the update (no Go)" "/@/usr/bin/go is still there"
    elif sudo -n test -d /mnt/top/@/etc/bunny; then
        ok "the next start is the system from before the update (no Go)"
    else
        no "the next start is the system from before the update" "no /@/etc/bunny on the disk's top level"
    fi
    sudo -n umount /mnt/top
else
    no "the disk's top level mounts to check the undo" "mount $dev failed"
fi
CHECK
    } >"$HOME/boot-check.sh"
    pass "the installed system is ready to be started by the runner"
else
    fail "the installed system is ready to be started by the runner" "couldn't mount @home"
fi
look "The runner starts the updated system after this test (its PASS/FAIL lines follow, with bunny status, generations and the undo)"
finish
