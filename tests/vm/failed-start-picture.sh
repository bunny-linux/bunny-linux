#!/bin/sh
# failure case: a VM whose system has no network driver (so it never answers on SSH): `bunny-vm.sh drivers` says "network: no driver", asked from outside the VM
# needs: file tools/bunny-vm.sh
# needs: file tools/test-prs.sh
#
# When a fresh test VM doesn't answer on SSH, tools/test-prs.sh now keeps a
# picture of its screen and says which of its devices have a driver running
# (fix 48). This tests the second part inside the VM, against a made-up QEMU
# monitor. Nothing outside a temporary folder is touched.
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

t=$(mktemp -d)

# A made-up QEMU monitor on $t/sock that answers once. $1: "all" (every
# driver runs), "no-net" (the network's doesn't), "old" (a QEMU without
# "info virtio").
cat >"$t/monitor.py" <<'PY'
import os, socket, sys
path, mode = sys.argv[1:]
if os.path.exists(path):
    os.remove(path)
server = socket.socket(socket.AF_UNIX)
server.bind(path)
server.listen(1)
server.settimeout(30)
client, _ = server.accept()
client.sendall(b"QEMU 8.2.2 monitor - type 'help' for more information\r\n(qemu) ")
for line in client.makefile():
    command = line.strip()
    if command == "info virtio" and mode != "old":
        reply = ("/machine/unattached/device[20]/virtio-backend [virtio-net]\r\n"
                 "/machine/peripheral-anon/device[0]/virtio-backend [virtio-blk]\r\n"
                 "/machine/peripheral-anon/device[1]/virtio-backend [virtio-rng]\r\n")
    elif command.startswith("info virtio-status"):
        reply = "  status:\r\n    VIRTIO_CONFIG_S_ACKNOWLEDGE: Valid virtio device found\r\n"
        if mode == "all" or "unattached" not in command:
            reply += "    VIRTIO_CONFIG_S_DRIVER_OK: Driver setup and ready\r\n"
    else:
        reply = "unknown command\r\n"
    # QEMU repeats the command before its answer.
    client.sendall((command + "\r\n" + reply + "(qemu) ").encode())
PY

# `bunny-vm.sh drivers` against that monitor: $out and $code.
drivers() {
    python3 "$t/monitor.py" "$t/sock" "$1" &
    monitor=$!
    i=0
    until [ -S "$t/sock" ] || [ "$i" -ge 50 ]; do sleep 0.1; i=$((i + 1)); done
    out=$(MONITOR_SOCK="$t/sock" VM_DIR="$t/vm" sh "$HOME/bunny-vm.sh" drivers 2>&1)
    code=$?
    kill "$monitor" 2>/dev/null
    wait "$monitor" 2>/dev/null
    rm -f "$t/sock"
}

# check <what> <command...>: PASS when the command succeeds.
check() {
    what="$1"; shift
    if "$@"; then pass "$what"; else fail "$what"; show; fi
}

section "A system without its network driver"
drivers no-net
check "it says the network has no driver" test "$(printf '%s\n' "$out" | grep -c '^network: no driver$')" = 1
check "the disk's driver runs" test "$(printf '%s\n' "$out" | grep -c '^disk: driver running$')" = 1
check "devices that don't matter here aren't listed" test "$(printf '%s\n' "$out" | grep -c .)" = 2
check "it ends well" test "$code" = 0

section "A system with every driver"
drivers all
check "it says the network's driver runs" test "$(printf '%s\n' "$out" | grep -c '^network: driver running$')" = 1

section "When it can't tell, it says so"
drivers old
check "an old QEMU: it says which one is needed" test "$(printf '%s\n' "$out" | grep -c 'needs QEMU 7.2')" = 1
check "and fails" test "$code" != 0
out=$(MONITOR_SOCK="$t/none" VM_DIR="$t/vm" sh "$HOME/bunny-vm.sh" drivers 2>&1); code=$?
check "no monitor: it says how to get one" test "$(printf '%s\n' "$out" | grep -c 'MONITOR_SOCK=')" = 1
check "and fails" test "$code" != 0

section "The runner"
check "test-prs.sh is still a valid script" sh -n "$HOME/test-prs.sh"
look "After the merge: the next \"it didn't answer on SSH\" says which drivers were running and names a picture"

rm -rf "$t"
finish
