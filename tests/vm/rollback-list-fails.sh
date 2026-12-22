#!/bin/sh
# Rollback (fix 29): a failed look for separate subvolumes inside @ stops
# the rollback before anything changes, and a failed unmount of bunny's
# temporary mount is said, not hidden.
# failure case: `btrfs subvolume list` fails (a fake btrfs first on PATH);
# bunny must stop with nothing changed, then a real rollback with a fake
# umount that fails must still carry the subvolume over and say the note
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# Runs the build as root with a PATH that puts the fake tools first (doas
# would otherwise reset PATH). Output in $out, status in $code.
broot_fake() {
    # shellcheck disable=SC2034
    out=$(doas env PATH="/var/tmp/bunny-fake:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" \
        "$BUNNY" "$@" 2>&1 </dev/null)
    # shellcheck disable=SC2034
    code=$?
    return 0
}
before_rollbacks() { doas find /.snapshots -mindepth 1 -maxdepth 1 -type d -name 'bunny-*-before-rollback' | wc -l; }
leftovers() { doas btrfs subvolume list / 2>/dev/null | grep -c -E 'path (<FS_TREE>/)?@(replaced|restoring)-'; }
top_mounted() { grep -q ' /run/bunny/top ' /proc/mounts; }

real_btrfs=$(doas sh -c 'command -v btrfs')
real_umount=$(command -v umount)
nested=/var/lib/bunny-nested-test

section "A generation to go back to"
if [ "$(findmnt -no FSTYPE /)" != btrfs ] || [ -z "$real_btrfs" ]; then
    look "/ isn't on btrfs in this VM (or btrfs isn't installed), so there's nothing to roll back: skipped"
    finish
    exit 0
fi
case ",$(findmnt -no OPTIONS /)," in
    *,subvol=/@,*) ;;
    *) look "/ isn't the @ subvolume in this VM ($(findmnt -no OPTIONS /)), so bunny can't roll back here: skipped"
       finish
       exit 0 ;;
esac
config
mkdir -p files
echo "before the rollback test" > files/list-fails.conf
printf '\n[files]\n"/etc/bunny-list-fails.conf" = "files/list-fails.conf"\n' >> bunny.toml
ANSWERS='y' b switch bunny.toml
status_is "a switch saves a generation" 0

section "A separate subvolume inside @"
if doas btrfs subvolume create "$nested" >/dev/null; then
    doas sh -c "echo 'kept across the rollback' > $nested/marker"
    pass "$nested is a subvolume with a marker file in it"
else
    fail "$nested is a subvolume" "btrfs subvolume create failed"
fi

section "The look fails: nothing changes"
doas mkdir -p /var/tmp/bunny-fake
doas sh -c "cat > /var/tmp/bunny-fake/btrfs" <<EOF
#!/bin/sh
if [ "\$1" = subvolume ] && [ "\$2" = list ]; then
    echo "ERROR: can't perform the search: Input/output error (a fake failure for the test)" >&2
    exit 1
fi
exec $real_btrfs "\$@"
EOF
doas chmod 755 /var/tmp/bunny-fake/btrfs
gens_before=$(before_rollbacks)
left_before=$(leftovers)
broot_fake rollback --yes
failed_with_error "the rollback stops"
expect "it says it stopped and nothing changed" "Bunny stopped, and didn't go back. Nothing was changed."
expect "it says what happened, in its own part" "What happened:"
expect "it says what to do, in its own part" "What to do:"
expect "it says why, in plain words" "like Docker"
expect "it says what failed" "btrfs couldn't list the subvolumes inside @"
expect "it gives the command that shows btrfs's words" "btrfs subvolume list -o /"
refuse "no panic" "panicked at"
refuse "it never says done" "✓ Done"
[ "$(before_rollbacks)" = "$gens_before" ] && pass "no before-rollback snapshot was taken" \
    || fail "no before-rollback snapshot was taken" "$gens_before before, $(before_rollbacks) now"
[ "$(leftovers)" = "$left_before" ] && pass "no @replaced- or @restoring- subvolume was made" \
    || fail "no @replaced- or @restoring- subvolume was made" "$(doas btrfs subvolume list / | grep -E '@(replaced|restoring)-')"
if top_mounted; then fail "the temporary mount is gone" "/run/bunny/top is still mounted"
else pass "the temporary mount is gone"; fi
if doas grep -q 'last = "rollback"' /.snapshots/bunny-state.toml 2>/dev/null; then
    fail "bunny's notes don't say a rollback happened" "$(doas cat /.snapshots/bunny-state.toml)"
else pass "bunny's notes don't say a rollback happened"; fi
look "what it said: $(printf '%s' "$out" | tail -n 5 | tr '\n' ' ')"
doas rm -f /var/tmp/bunny-fake/btrfs

section "A real rollback, with an unmount that fails"
doas sh -c "cat > /var/tmp/bunny-fake/umount" <<EOF
#!/bin/sh
for a in "\$@"; do
    case "\$a" in */run/bunny/top) echo "umount: /run/bunny/top: target is busy (a fake failure for the test)" >&2; exit 32 ;; esac
done
exec $real_umount "\$@"
EOF
doas chmod 755 /var/tmp/bunny-fake/umount
broot_fake rollback --yes
status_is "the rollback itself works" 0
expect "it says it's done" "✓ Done"
expect "the subvolume is carried over" "$nested"
expect "it says the unmount failed" "couldn't close a temporary folder it used (/run/bunny/top)"
expect "it says that's harmless" "Nothing is wrong with your system"
refuse "no panic" "panicked at"
if top_mounted; then
    pass "the note is true: /run/bunny/top is still mounted"
    if doas test -f /run/bunny/top/@$nested/marker; then
        pass "the restored @ has $nested with its marker"
    else
        fail "the restored @ has $nested with its marker" "no /run/bunny/top/@$nested/marker"
    fi
    doas "$real_umount" /run/bunny/top && pass "the command it suggests unmounts it" \
        || fail "the command it suggests unmounts it" "umount failed"
else
    fail "the note is true: /run/bunny/top is still mounted" "it isn't"
fi
doas rm -rf /var/tmp/bunny-fake
finish
