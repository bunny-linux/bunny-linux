#!/bin/sh
# Copies the test VM to the test machine, so it can test every open PR on
# its own (.github/workflows/pr-tests.yml). Run it once, on the computer
# that has the VM, after `tools/test-prs.sh --setup`:
#
#   tools/test-box/send-vm.sh <test machine>      like  you@test-box
#   tools/test-box/send-vm.sh local               to a runner on this computer
#                                                 (tools/test-box/setup-runner.sh)
#
# It sends a compressed copy of the VM as it is in the clean-install-auto
# snapshot, with the firmware it was installed with (and its blank settings), its TPM, its SSH key
# and its user's name. Then it logs into the test machine and runs
# tools/test-box/setup-vm.sh there with sudo or doas, whichever it has (it
# asks for your password on the test machine), which puts the VM in the runner's home and starts it
# once to check it works. Your own VM isn't changed.
set -eu

here=$(cd "$(dirname "$0")/../.." && pwd)
vm="$here/tools/bunny-vm.sh"
vm_dir="${VM_DIR:-$HOME/bunny-vm}"
snapshot=clean-install-auto

say() { printf '%s\n' "$*"; }
die() { say "✗ $*"; exit 1; }

case "${1:-}" in
    ''|-h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
esac
host="$1"

for tool in qemu-img ssh tar python3; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool isn't installed, and this needs it."
done
[ -f "$vm_dir/disk.qcow2" ] || die "There's no test VM in $vm_dir."
qemu-img snapshot -l "$vm_dir/disk.qcow2" | grep -qw "$snapshot" \
    || die "The VM has no $snapshot snapshot yet. Run tools/test-prs.sh --setup first."
[ -f "$vm_dir/test-key" ] || die "The VM's test key is missing. Run tools/test-prs.sh --setup first."
if pgrep -f "qemu-system-x86_64 -name bunnyos-test " >/dev/null; then
    die "The test VM is running. Shut it down first: tools/bunny-vm.sh stop"
fi
code=$(VM_DIR="$vm_dir" "$vm" firmware | tail -n 1)
[ -f "$code" ] || die "Couldn't find the VM's UEFI firmware ($code)."
# The firmware's blank settings go along, so the test machine never has to
# guess them (it may not have the same firmware package, or any).
blank=$(VM_DIR="$vm_dir" "$vm" blank-settings) \
    || die "Couldn't find the firmware's blank settings (what bunny-vm.sh said is above)."

if [ "$host" != local ]; then
    say "→ Checking that I can log into $host"
    ssh -o ConnectTimeout=10 "$host" true \
        || die "Couldn't log into $host with ssh. Check the name, and that you can run: ssh $host"
fi

tmp=$(mktemp -d "${TMPDIR:-/var/tmp}/bunny-send-vm.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
size=$(qemu-img info --output=json "$vm_dir/disk.qcow2" | python3 -c 'import json,sys; print(json.load(sys.stdin)["actual-size"] // 2**30)')
say "→ Making a compressed copy of the VM's $snapshot state (the VM's file is"
say "  ${size} GB; the copy is smaller). This takes a few minutes."
qemu-img convert -p -c -O qcow2 -l "snapshot.name=$snapshot" "$vm_dir/disk.qcow2" "$tmp/disk.qcow2" \
    || die "Couldn't copy the VM's disk (is there room in ${TMPDIR:-/var/tmp}?)."
# The firmware settings saved with the snapshot, if it has them: the VM's
# own OVMF_VARS.fd holds whatever the last test wrote there.
if [ -f "$vm_dir/OVMF_VARS.$snapshot.fd" ]; then
    cp "$vm_dir/OVMF_VARS.$snapshot.fd" "$tmp/OVMF_VARS.fd"
else
    cp "$vm_dir/OVMF_VARS.fd" "$tmp/"
fi
cp "$blank" "$tmp/OVMF_VARS.blank.fd"
cp "$code" "$tmp/OVMF_CODE.fd"
cp -R "$vm_dir/tpm" "$tmp/tpm"
rm -f "$tmp/tpm/sock"
cp "$vm_dir/test-key" "$vm_dir/test-key.pub" "$tmp/"
[ -f "$vm_dir/known_hosts" ] && cp "$vm_dir/known_hosts" "$tmp/"
if [ -f "$vm_dir/user" ]; then cp "$vm_dir/user" "$tmp/"; else echo you >"$tmp/user"; fi
cp "$here/tools/test-box/setup-vm.sh" "$vm" "$tmp/"

if [ "$host" = local ]; then
    say "→ Setting it up for the runner on this computer (type your password for"
    say "  doas or sudo)"
    if command -v doas >/dev/null 2>&1; then as_root=doas; else as_root=sudo; fi
    chmod 755 "$tmp"
    $as_root env RUNNER_SERVICE=bunny-runner sh "$tmp/setup-vm.sh" "$tmp" \
        || die "Setting it up didn't finish. What it said above explains why; after fixing that, run this again."
    exit 0
fi

sent=$(du -sh "$tmp" | cut -f1)
say "→ Sending it to $host ($sent). On a home network this takes a few"
say "  minutes; over Wi-Fi or Tailscale from far away, longer."
tar -C "$tmp" -cf - . | ssh "$host" 'rm -rf ~/bunny-vm-import && mkdir ~/bunny-vm-import && tar -C ~/bunny-vm-import -xf -' \
    || die "Sending it stopped part-way. Nothing was set up on $host; run this again."

say "→ Setting it up on $host (type your password there for sudo or doas)"
# Bunny Linux uses sudo unless you chose doas; use whichever is there.
ssh -t "$host" 'if command -v sudo >/dev/null 2>&1; then sudo sh ~/bunny-vm-import/setup-vm.sh ~/bunny-vm-import; else doas sh ~/bunny-vm-import/setup-vm.sh ~/bunny-vm-import; fi' \
    || die "Setting it up on $host didn't finish. What it said above explains why; after fixing that, run this again."
