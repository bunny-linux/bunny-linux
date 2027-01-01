#!/bin/sh
# failure case: the time runs out halfway through the tests of main: no new test starts, and the result never says "All passed" but names every test that wasn't run or didn't finish
# needs: file tools/test-prs.sh
# needs: file tools/test-box/main-report.sh
# needs: file tools/test-box/check-builds.sh
#
# The full test of main when its time runs out (fix 66). The real runner
# script runs here, inside the VM, in a made-up repository with four tests.
# Its VMs are made up too, and so is its clock: each test "takes" 30 minutes.
# Nothing outside a temporary folder is touched.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

t=$(mktemp -d)
mkdir -p "$t/repo/tools/test-box" "$t/repo/tests/vm" "$t/bin" "$t/vm/tpm" "$t/builds/bunny-main"
cp "$HOME/test-prs.sh" "$t/repo/tools/"
cp "$HOME/main-report.sh" "$HOME/check-builds.sh" "$t/repo/tools/test-box/"
chmod +x "$t/repo/tools/test-prs.sh" "$t/repo/tools/test-box/"*.sh

# Four tests: two quick ones and two real installs (install-a and install-b
# come first in the alphabet, but have to run last).
for name in lib smoke quick-a quick-b; do echo "# $name" >"$t/repo/tests/vm/$name.sh"; done
for name in install-a install-b; do echo "# needs: spare-disk" >"$t/repo/tests/vm/$name.sh"; done

echo "made up" >"$t/builds/bunny-main/bunny"
printf 'main\tmain branch\tabc1234\n' >"$t/builds/bunny-main/info"
(cd "$t/builds/bunny-main" && sha256sum bunny info >SHA256SUMS)
touch "$t/vm/OVMF_VARS.clean-install-auto.fd"

# The made-up VM. A test is a line in $FAKE/ran; quick-b fails when asked to.
cat >"$t/repo/tools/bunny-vm.sh" <<'VM'
#!/bin/sh
[ "$1" = exec ] || exit 0
case "$2" in
    "test -"*) exit 1 ;;             # the test left nothing for the runner
    *smoke.sh) echo "PASS  smoke" ;;
    BUNNY=*)
        name=${2##*/}; name=${name%.sh}
        echo "$name" >>"$FAKE/ran"
        if [ "$name" = "${FAILS:-}" ]; then echo "FAIL  $name"; else echo "PASS  $name"; fi ;;
esac
VM
# The clock: 30 minutes for every test that has run.
cat >"$t/bin/date" <<'DATE'
#!/bin/sh
[ "$1" = +%s ] || { echo "January 1, 05:00"; exit 0; }
echo $((1000000 + 1800 * $(wc -l <"$FAKE/ran")))
DATE
cat >"$t/bin/git" <<'GIT'
#!/bin/sh
shift 2 # -C <folder>
case "$1" in
    rev-parse) if [ "$2" = --is-shallow-repository ]; then echo false; else echo abc1234; fi ;;
    show) cat "$FAKE/repo/${2#*:}" ;;
esac
GIT
cat >"$t/bin/qemu-img" <<'QEMU'
#!/bin/sh
[ "$1" = snapshot ] && echo "1 clean-install-auto"
exit 0
QEMU
for name in curl python3 ssh; do printf '#!/bin/sh\nexit 0\n' >"$t/bin/$name"; done
printf '#!/bin/sh\nexit 1\n' >"$t/bin/pgrep" # no QEMU is running
chmod +x "$t/bin/"* "$t/repo/tools/bunny-vm.sh"

# run_main <setting=value>...: every test against the made-up main. What the
# issue's comment would say is in $out.
run_main() {
    : >"$t/ran"
    env HOME="$t" FAKE="$t" PATH="$t/bin:$PATH" VM_DIR="$t/vm" BUNNY_BUILDS="$t/builds" \
        TEST_OUT="$t/results" "$@" "$t/repo/tools/test-prs.sh" --main >"$t/log" 2>&1
    comment
}
comment() {
    out=$(PATH="$t/bin:$PATH" FAKE="$t" sh "$t/repo/tools/test-box/main-report.sh" "$t/results" 2>&1)
    code=$?
}
ran() {
    if [ "$(tr '\n' ' ' <"$t/ran")" = "$2 " ]; then pass "$1"
    else fail "$1" "ran: $(tr '\n' ' ' <"$t/ran")"; sed 's/^/      | /' "$t/log"; fi
}

section "Enough time"
run_main
ran "every test runs, the real installs last" "quick-a quick-b install-a install-b"
status_is "the comment gets written" 0
expect "it says all of them passed" "✓ All 4 tests passed"
refuse "nothing is called untested" "ot tested"

section "failure case: the time runs out after two tests"
# The same results folder, so the earlier run's results are still there.
run_main STOP_AFTER=60
ran "no new test starts after the limit" "quick-a quick-b"
expect "it says what passed, and how many are missing" "⚠ 2 tests passed, 2 not tested"
refuse "it doesn't say all passed" "All "
expect "it names the first missing test" "- install-a"
expect "and the second" "- install-b"
refuse "a test that never started isn't called half done" "started, not finished"
out=$(cat "$t/results/report.md")
expect "the run's own report names them too" "main-install-a main-install-b"

section "failure case: the time runs out, and a test failed"
run_main STOP_AFTER=60 FAILS=quick-b
expect "both are in the first line" "✗ 1 of 2 tests failed, 2 not tested"

section "Side by side"
run_main STOP_AFTER=30 JOBS=2
expect "each lane stops starting tests" " not tested"
refuse "it doesn't say all passed" "All "
expect "an install is missing" "- install-b"

section "failure case: GitHub stops the whole run in the middle of a test"
run_main
rm "$t/results/main-install-b.md" "$t/results/report.md"
comment
expect "it says so" "⚠ 3 tests passed, 1 not tested"
expect "it says that test had started" "- install-b (started, not finished)"

section "A limit that isn't a number"
run_main STOP_AFTER=8h
out=$(cat "$t/log")
expect "it says what it should be" "STOP_AFTER should be a number of minutes"

rm -rf "$t"
look "After the merge: the next full test of main has a comment on its issue, also when it ran out of time"
finish
