#!/bin/sh
# failure case: swtpm stops as it starts, or never makes its socket: bunny-vm.sh says so in plain words, shows what swtpm said, and doesn't start QEMU
# needs: file tools/bunny-vm.sh
#
# tools/bunny-vm.sh starts a software TPM (swtpm) before each VM, and QEMU
# gives up at once if swtpm's socket isn't there yet. Until fix 45 it waited
# a fixed second, and six runs of main up to December 25 lost a test with
# "Failed to connect to …/tpm/sock: No such file or directory" on a busy
# test machine. Now it waits until the socket is there (up to TPM_WAIT
# seconds), and says what went wrong when it doesn't come.
#
# This runs the PR's bunny-vm.sh inside the VM with made-up swtpm programs
# first on PATH (`start-tpm`, the part `run` does before QEMU). The real
# swtpm isn't needed and nothing outside a temporary folder is touched.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

vm_sh="$HOME/bunny-vm.sh"
t=$(mktemp -d)
mkdir -p "$t/bin"

# A made-up swtpm: waits $SWTPM_DELAY seconds, then makes the socket named
# in --ctrl ...,path=<socket> and keeps it open, as the real one does.
# SWTPM_MODE=die prints an error and stops; SWTPM_MODE=never never makes it.
cat >"$t/bin/swtpm" <<'EOF'
#!/bin/sh
sock=""
for arg in "$@"; do
    case "$arg" in *path=*) sock="${arg#*path=}" ;; esac
done
if [ "${SWTPM_MODE:-ok}" = die ]; then
    echo "swtpm: Could not open the TPM's state: made up by the test" >&2
    exit 1
fi
# Not exec: this shell keeps "swtpm socket ... path=..." as its command
# line, which is how bunny-vm.sh finds an swtpm left running.
if [ "${SWTPM_MODE:-ok}" = never ]; then
    sleep 60 &
else
    sleep "${SWTPM_DELAY:-0}"
    python3 -c 'import socket, sys, time
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1])
s.listen(1)
time.sleep(60)' "$sock" &
fi
child=$!
trap 'kill $child; exit 0' TERM
wait
EOF
chmod +x "$t/bin/swtpm"

# Runs bunny-vm.sh for a VM in $t/$1, output in $out, exit status in $code.
vm() {
    dir="$1"; shift
    out=$(PATH="$t/bin:$PATH" VM_DIR="$t/$dir" VM_NAME="swtpm-test-$dir" sh "$vm_sh" "$@" 2>&1)
    code=$?
}
# Ends the made-up swtpm of the VM in $t/$1, if it's still running.
end_fake() {
    pkill -f "swtpm socket .*path=$t/$1/tpm/sock" 2>/dev/null || true
}

section "swtpm takes 3 seconds to get ready (it used to get one)"
SWTPM_DELAY=3 vm slow start-tpm
status_is "start-tpm works" 0
expect "it says the TPM is ready" "software TPM is ready"
if [ -S "$t/slow/tpm/sock" ]; then
    pass "the socket QEMU connects to is there"
else
    fail "the socket QEMU connects to is there" "no $t/slow/tpm/sock"
fi
end_fake slow

section "swtpm stops as it starts"
SWTPM_MODE=die vm dies start-tpm
failed_with_error "start-tpm stops"
expect "it says swtpm stopped" "software TPM (swtpm) stopped as it started, so the VM wasn't started"
expect "it shows what swtpm said" "Could not open the TPM's state: made up by the test"
expect "it says how to try again" "To try again: tools/bunny-vm.sh run"

section "swtpm never makes its socket"
SWTPM_MODE=never TPM_WAIT=2 vm never start-tpm
failed_with_error "start-tpm stops"
expect "it says how long it waited" "wasn't ready after 2 seconds, so the VM wasn't started"
sleep 1
if pgrep -f "swtpm socket .*path=$t/never/tpm/sock" >/dev/null; then
    fail "the swtpm that never got ready was ended" "it's still running"
    end_fake never
else
    pass "the swtpm that never got ready was ended"
fi

section "An swtpm left from the VM's last start"
# Its QEMU never connected (it stopped at once), so it never ended.
mkdir -p "$t/left/tpm"
SWTPM_MODE=never PATH="$t/bin:$PATH" swtpm socket --tpm2 --tpmstate dir="$t/left/tpm" \
    --ctrl type=unixio,path="$t/left/tpm/sock" --terminate >/dev/null 2>&1 &
old=$!
sleep 1
vm left start-tpm
status_is "start-tpm works" 0
expect "it says it ended the old one" "Ending a software TPM (swtpm) left from this VM's last start"
if kill -0 "$old" 2>/dev/null; then
    fail "the old swtpm was ended" "it's still running"
    kill "$old" 2>/dev/null
else
    pass "the old swtpm was ended"
fi
end_fake left

section "Another VM's swtpm is left alone"
mkdir -p "$t/other/tpm"
SWTPM_MODE=never PATH="$t/bin:$PATH" swtpm socket --tpm2 --tpmstate dir="$t/other/tpm" \
    --ctrl type=unixio,path="$t/other/tpm/sock" --terminate >/dev/null 2>&1 &
other=$!
vm mine start-tpm
status_is "start-tpm works" 0
refuse "it ends nothing" "Ending a software TPM"
if kill -0 "$other" 2>/dev/null; then
    pass "the other VM's swtpm still runs"
else
    fail "the other VM's swtpm still runs" "it was ended"
fi
kill "$other" 2>/dev/null
end_fake mine

look "After the merge: no run of main or of a PR says \"Failed to connect to …/tpm/sock\" (the runner uses main's tools/bunny-vm.sh, so this PR's own run still starts its VM the old way)"
rm -rf "$t"
finish
