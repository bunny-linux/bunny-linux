#!/bin/sh
# needs: spare-disk
# needs: file tools/test-prs.sh
# failure case: a VM that stops answering after its test is a FAIL in the report, not a quiet ✓
#
# An install leaves the system it runs from alone (fix 56). The new system
# used to share /run with it, so a newer OpenSSH going into the new system
# restarted "the" SSH server: the outside one stopped, and nobody could log
# in any more. That also hid itself: the runner couldn't ask the VM what the
# test wanted started, took that as "nothing", and wrote ✓.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

section "The runner says so when the VM doesn't answer (made-up VM)"
t=$(mktemp -d)
sed -n '/^test_left() {/,/^}/p' "$HOME/test-prs.sh" >"$t/test_left.sh"
[ -s "$t/test_left.sh" ] && pass "the runner's test_left is there" || fail "the runner's test_left is there"
# asks <the made-up VM's answer>: its exit status in $code, the report in $out.
asks() {
    printf '#!/bin/sh\necho "ssh: connect to host localhost port 2222: Connection refused" >&2\nexit %s\n' "$1" >"$t/vm"
    chmod +x "$t/vm"
    : >"$t/report"
    vm="$t/vm" out_file="$t/report" TEST_LEFT_TRIES=1 \
        sh -c ". '$t/test_left.sh'; test_left boot-check.sh"
    code=$?
    out=$(cat "$t/report")
}
asks 0; status_is "a test that left its file: yes" 0
asks 1; status_is "a test that left none: no" 1
refuse "and that's no FAIL" "FAIL"
asks 255
expect "no answer: a FAIL" "FAIL  the VM still answers after the test"
expect "with what ssh said" "Connection refused"
rm -rf "$t"

section "A real install leaves this system's SSH server alone"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the real install was skipped: run it with tools/test-prs.sh"
    finish
fi
sshd_pid() { doas cat /run/sshd.pid 2>/dev/null; }
before=$(sshd_pid)
started_before=$(find /run/openrc/started -mindepth 1 2>/dev/null | sort)
out=$(echo 'bunny-test-pw-1' | doas "$BUNNY" install --disk /dev/vdb --yes --no-encrypt \
    --user tester --hostname ownrun --timezone UTC --keymap us \
    --licenses free --ssh --password-stdin 2>&1)
code=$?
status_is "the install finishes" 0
expect "it says it's installed" "✓ Bunny Linux is installed on /dev/vdb."
refuse "no service is said to have failed to start" "didn't start now"
refuse "the first switch finished too" "The first bunny switch didn't finish"
[ -n "$before" ] && [ "$(sshd_pid)" = "$before" ] && doas kill -0 "$before" 2>/dev/null \
    && pass "the same SSH server still runs here (process $before)" \
    || fail "the same SSH server still runs here" "before: ${before:-none}, now: $(sshd_pid)"
ssh-keyscan 127.0.0.1 2>/dev/null | grep -q . && pass "it still answers" || fail "it still answers"
started_after=$(find /run/openrc/started -mindepth 1 2>/dev/null | sort)
[ "$started_before" = "$started_after" ] && pass "the same services run here as before" \
    || fail "the same services run here as before" "now: $(echo "$started_after" | tr '\n' ' ')"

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
# Its emerge log is on the @log subvolume. stage3 comes without one, so a line
# for OpenSSH means this install put a newer one in: the case that broke.
doas mkdir -p /mnt/log
updated=""
if doas mount -o ro,subvol=@log "$root" /mnt/log; then
    updated=$(doas grep -o '::: completed emerge.*net-misc/openssh-[^ ]*' /mnt/log/emerge.log | tail -n 1 | sed 's/.* //')
    doas test -s /mnt/log/emerge.log && pass "the install's emerge log can be read" \
        || fail "the install's emerge log can be read" "$(doas ls /mnt/log 2>&1 | tr '\n' ' ')"
    doas umount /mnt/log
else
    fail "the install's emerge log can be read" "the @log subvolume doesn't mount"
fi
if [ -n "$updated" ]; then pass "the install put a newer OpenSSH in ($updated), so the problem was really tried"
else look "stage3's OpenSSH was new enough this time, so the problem itself wasn't tried"; fi
[ -z "$(doas ls -A /mnt/installed/run)" ] && pass "nothing was left in the new system's /run on the disk" \
    || look "in the new system's /run on the disk (stage3's own, usually): $(doas ls -A /mnt/installed/run | tr '\n' ' ')"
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
rc-service sshd status >/dev/null 2>&1 && echo "PASS  the new system started its own SSH server" \
    || echo "FAIL  the new system started its own SSH server"
crashed=$(rc-status --crashed 2>/dev/null)
[ -z "$crashed" ] && echo "PASS  no service crashed at its first start" \
    || echo "FAIL  no service crashed at its first start: $crashed"
CHECK
look "The runner starts the installed system next (its PASS/FAIL lines follow)"
finish
