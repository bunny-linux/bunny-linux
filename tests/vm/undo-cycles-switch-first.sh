#!/bin/sh
# The daytime undo cycles begin with a `bunny switch`, so there is a system
# set up by bunny to go back to (fix 55). bunny is unchanged.
# failure case: when that switch fails, or leaves something out, the round says so once and starts no cycle
# needs: file tools/test-box/daytime.sh
#
# The round's own script runs here, inside the VM, with this VM as its test
# VM: what it would send over SSH runs right here, with the real bunny. Only
# the start of the round (MAX_CYCLES=0): a cycle restarts the VM, and this
# test with it.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

t=$(mktemp -d)
mkdir -p "$t/repo/tools/test-box" "$t/builds/bunny-main"
cp "$HOME/daytime.sh" "$t/repo/tools/test-box/"
chmod +x "$t/repo/tools/test-box/daytime.sh"
touch "$t/builds/bunny-main/bunny" # the round only checks that it's there

# In place of tools/bunny-vm.sh. BREAK makes one thing go wrong.
cat >"$t/repo/tools/bunny-vm.sh" <<'VM'
#!/bin/sh
[ "$1" = exec ] || exit 0
case "$BREAK:$2" in
    switch:*"bunny switch"*) echo "✗ made up: the switch failed"; echo "exit 1"; exit 0 ;;
    left-out:*"bunny diff"*)
        doas rc-update del bunny-boot-check default >/dev/null 2>&1
        doas rm -f /etc/init.d/bunny-boot-check ;;
esac
cd "$HOME" && exec sh -c "$2"
VM
chmod +x "$t/repo/tools/bunny-vm.sh"

# start_round <what goes wrong, or nothing> <cycles>
start_round() {
    rm -f bunny.toml bunny.toml.before bunny.lock bunny.lock.before
    out=$(BREAK="$1" MAX_CYCLES="$2" BUNNY_BUILDS="$t/builds" TEST_OUT="$t/out" \
        "$t/repo/tools/test-box/daytime.sh" --work undo-cycles 2>&1)
    code=$?
}

section "failure case: the first switch fails"
start_round switch 1
expect "the round says which step failed" "FAIL  bunny switch sets the system up"
expect "and shows what bunny said" "made up: the switch failed"
refuse "it starts no cycle" "== Cycle"

section "The start of a round"
start_round "" 0
expect "the switch works" "PASS  bunny switch sets the system up"
expect "bunny diff finds nothing before the first cycle" "PASS  before the first cycle, the system matches the config"
refuse "nothing failed" "FAIL"
if cmp -s bunny.lock bunny.lock.before; then
    pass "the lock put back after each undo is the one from after the switch"
else
    fail "the lock put back after each undo is the one from after the switch" "$(ls -l bunny.lock* 2>&1)"
fi
if rc-update show default | grep -q bunny-boot-check; then
    pass "the start check is set up, so an undo brings it back"
else
    fail "the start check is set up, so an undo brings it back"
fi

section "failure case: something is missing after the switch"
start_round left-out 1
expect "the round says the system doesn't match" "FAIL  before the first cycle, the system matches the config"
expect "and names what's missing" "bunny-boot-check"
refuse "it starts no cycle" "== Cycle"

rm -rf "$t"
finish
