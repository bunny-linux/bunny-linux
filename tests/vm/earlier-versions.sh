#!/bin/sh
# Earlier versions of your files ([backup] earlier_versions, roadmap 19
# part 1): a switch sets up the bunny-earlier-versions service, which takes
# a snapshot of /home at once; a file saved over and then deleted is listed
# and brought back, first where it was, then as a copy next to it; status
# says how old the newest is; turning it off keeps what was taken.
# failure case: a nearly full drive takes no new version and lets the oldest go; a /home that isn't its own subvolume (as on this test VM, if so) is refused before anything changes
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

FOLDER=/home/.earlier-versions
SERVICE=bunny-earlier-versions
fill=/home/.bunny-test-fill
stand_in=""
cleanup() {
    doas rm -f "$fill"
    if [ -n "$stand_in" ]; then
        cd / && doas umount -l /home
    fi
}
trap cleanup EXIT

versions() { doas ls "$FOLDER" 2>/dev/null | grep -c '^[0-9]\{8\}-[0-9]\{6\}$'; }
is_subvolume() { [ "$(stat -f -c %T "$1")" = btrfs ] && [ "$(stat -c %i "$1")" = 256 ]; }

config

# ---------------------------------------------------------------------------
section "A /home that isn't its own subvolume is refused"
if is_subvolume /home; then
    # The refusal itself is checked by bunny's unit tests here, and by
    # the nearly full drive below as this test's failure case.
    look "this VM's /home is its own btrfs subvolume, as on a Bunny install, so the refusal isn't tried here"
else
    look "this VM's /home isn't its own btrfs subvolume (a Bunny install makes it one): this is the real refusal"
    config_add backup 'earlier_versions = true'
    b plan bunny.toml
    refuse "no panic" "panicked at"
    expect "the plan says they can't be kept here" "✗ Earlier versions of your files ([backup] earlier_versions): can't be kept"
    expect "it says why" "/home isn't"
    expect "and how to go on" "Take \`earlier_versions\` out of [backup]"
    ANSWERS='y' b switch bunny.toml
    failed_with_error "bunny switch stops"
    expect "it says nothing was changed" "Nothing was changed. Take \`earlier_versions\` out of [backup]"
    if [ -e /etc/init.d/$SERVICE ]; then
        fail "no service was set up" "/etc/init.d/$SERVICE is there"
    else
        pass "no service was set up"
    fi
    b diff bunny.toml
    expect "bunny diff lists it" "can't be kept here"
    sed -i '/^earlier_versions = true$/d' "$HOME/bunny.toml"

    # A stand-in for the rest: /home as a subvolume of its own, on the same
    # btrfs as the system (a copy of /home, mounted over it until the end).
    stand_in=/bunny-test-home
    doas btrfs subvolume delete "$stand_in" >/dev/null 2>&1
    if doas btrfs subvolume create "$stand_in" >/dev/null &&
        doas cp -a /home/. "$stand_in/" && doas mount --bind "$stand_in" /home; then
        cd "$HOME" || exit 1
        look "for the rest of the test, /home is a subvolume of its own made for it ($stand_in, mounted over /home)"
    else
        fail "a subvolume for /home could be made for the test" "btrfs subvolume create or the bind mount failed"
        stand_in=""
        finish
    fi
fi
if is_subvolume /home; then pass "/home is the top of a btrfs subvolume now"; else
    fail "/home is the top of a btrfs subvolume now" "$(stat -f -c %T /home) $(stat -c %i /home)"
    finish
fi

# ---------------------------------------------------------------------------
section "Turning them on"
# The service runs /usr/bin/bunny or /usr/local/bin/bunny: put this build there.
if [ -x /usr/bin/bunny ]; then
    look "/usr/bin/bunny exists, so the service runs that one, not this build"
fi
doas install -m 755 "$HOME/bunny" /usr/local/bin/bunny
echo "the first version" > "$HOME/notes.txt"
config_add backup 'earlier_versions = true'
b plan bunny.toml
refuse "no panic" "panicked at"
expect "the plan names the service" "+ the bunny-earlier-versions service"
expect "it says what's kept" "one an hour for a day, one a day for a month,"
expect "and that a dead drive takes them too" "a dead drive takes them too"
ANSWERS='y' b switch bunny.toml
status_is "bunny switch works" 0
expect "it says the first one is taken now" "the first one is taken now, then one every hour"
if [ -L /etc/runlevels/default/$SERVICE ]; then pass "the service starts at boot (default runlevel)"; else
    fail "the service starts at boot (default runlevel)" "$(ls /etc/runlevels/default | tr '\n' ' ')"
fi
if doas rc-service $SERVICE status 2>&1 | grep -q started; then pass "the service is running"; else
    fail "the service is running" "$(doas rc-service $SERVICE status 2>&1 | tail -n 3)"
fi
n=0
while [ "$(versions)" -lt 1 ] && [ $n -lt 30 ]; do sleep 1; n=$((n + 1)); done
if [ "$(versions)" -ge 1 ]; then pass "the first earlier version was taken (after $n s)"; else
    fail "the first earlier version was taken" "none in $FOLDER after 30 s; the log: $(doas tail -n 5 /var/log/bunny/earlier-versions.log 2>&1)"
fi
if [ "$(stat -c %i "$FOLDER")" = 256 ]; then pass "$FOLDER is a subvolume of its own"; else
    fail "$FOLDER is a subvolume of its own" "inode $(stat -c %i "$FOLDER")"
fi
first=$(doas ls "$FOLDER" | head -n 1)
if doas btrfs property get -t s "$FOLDER/$first" ro 2>/dev/null | grep -q 'ro=true'; then
    pass "it's read-only"
else
    fail "it's read-only" "$(doas btrfs property get -t s "$FOLDER/$first" ro 2>&1)"
fi
b plan bunny.toml
refuse "the next plan has nothing more to do for it" "bunny-earlier-versions"
b status bunny.toml
expect "status says how old the newest is" "✓ File versions newest"
expect "and how many" "1 kept"

# ---------------------------------------------------------------------------
section "A file saved over, then deleted, comes back"
sleep 2
echo "the second version" > "$HOME/notes.txt"
out=$(doas "$HOME/bunny" earlier --now 2>&1); code=$?
status_is "bunny earlier --now works" 0
expect "it took one" "took "
rm "$HOME/notes.txt"
b earlier "$HOME/notes.txt"
status_is "bunny earlier works as your user" 0
expect "it lists both versions" "Earlier versions of $HOME/notes.txt (2):"
expect "and how to get one back" "--restore"
b earlier "$HOME/notes.txt" --restore 2
status_is "bringing back the first version works" 0
expect "it comes back where it was" "where it was:"
if [ "$(cat "$HOME/notes.txt" 2>&1)" = "the first version" ]; then pass "it's the first version"; else
    fail "it's the first version" "notes.txt says: $(cat "$HOME/notes.txt" 2>&1)"
fi
b earlier "$HOME/notes.txt" --restore 1
expect "the second comes back as a copy next to it" "as:"
expect "and yours stays" "Your notes.txt is as it was."
copy=$(find "$HOME" -maxdepth 1 -name 'notes (from *).txt' | head -n 1)
if [ -n "$copy" ] && [ "$(cat "$copy")" = "the second version" ]; then
    pass "the copy has the second version ($(basename "$copy"))"
else
    fail "the copy has the second version" "copy: '$copy'"
fi
if [ "$(cat "$HOME/notes.txt")" = "the first version" ]; then pass "notes.txt wasn't written over"; else
    fail "notes.txt wasn't written over" "it says: $(cat "$HOME/notes.txt")"
fi
b earlier /etc/fstab
failed_with_error "a file outside /home is refused"
expect "it says why" "isn't in /home"
b earlier "$HOME/notes.txt" --restore 9
failed_with_error "a number that isn't in the list is refused"
expect "it says how many there are" "the list has 2"

# ---------------------------------------------------------------------------
section "A nearly full drive"
# failure case: below 2 GB free, no new version and the oldest goes.
before=$(versions)
avail=$(df --output=avail -B1 /home | tail -1 | tr -dc '0-9')
leave=$((1024 * 1024 * 1024))
for extra in 0 100 300; do
    size=$((avail - leave - extra * 1024 * 1024))
    [ "$size" -gt 0 ] || break
    doas fallocate -l "$size" "$fill" 2>/dev/null && break
    doas rm -f "$fill"
done
left=$(df --output=avail -BM /home | tail -1 | tr -dc '0-9')
look "$left MB free on /home's drive after filling it"
sleep 1
out=$(doas "$HOME/bunny" earlier --now 2>&1); code=$?
status_is "bunny earlier --now still works" 0
expect "it says the drive is nearly full" "the disk is nearly full"
refuse "it took no new one" "took "
after=$(versions)
if [ "$after" -eq $((before - 1)) ]; then pass "the oldest went ($before → $after)"; else
    fail "the oldest went" "$before before, $after after"
fi
doas rm -f "$fill"

# ---------------------------------------------------------------------------
section "Turning them off keeps what was taken"
sed -i 's/^earlier_versions = true$/earlier_versions = false/' "$HOME/bunny.toml"
b plan bunny.toml
expect "the plan says the service goes" "- the bunny-earlier-versions service"
ANSWERS='y' b switch bunny.toml
status_is "bunny switch works" 0
expect "it says the ones kept stay" "The ones already kept stay"
if [ -e /etc/init.d/$SERVICE ]; then fail "the service is gone" "/etc/init.d/$SERVICE is still there"; else
    pass "the service is gone"
fi
if [ "$(versions)" -ge 1 ]; then pass "the earlier versions are still there"; else
    fail "the earlier versions are still there" "$FOLDER is empty"
fi
b earlier "$HOME/notes.txt"
expect "bunny earlier still finds them" "Earlier versions of $HOME/notes.txt"
b status bunny.toml
refuse "status has no File versions line any more" "File versions"

finish
