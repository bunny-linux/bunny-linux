#!/bin/sh
# Puts a test VM sent by tools/test-box/send-vm.sh into the runner's home on
# the test machine, so .github/workflows/pr-tests.yml can use it. send-vm.sh
# runs this for you; by hand, as root on the test machine:
#
#   sudo sh setup-vm.sh <folder send-vm.sh copied>     (or doas)
#
# It checks KVM, QEMU and swtpm are there, lets the runner use KVM (adds it
# to the kvm group, and restarts the runner service so that applies), moves
# the VM to ~runner/bunny-vm (an older one there becomes bunny-vm.old), and
# starts it once, without a window, to check it boots and answers.
set -eu

from="${1:?Say which folder send-vm.sh copied, like ~/bunny-vm-import}"
user="${RUNNER_USER:-runner}"
service="${RUNNER_SERVICE:-github-runner}"
mem="${MEM:-6G}"
cpus="${CPUS:-3}"
# The same name and port as .github/workflows/pr-tests.yml gives the VM.
vm_name="${VM_NAME:-bunny-runner-vm}"
port="${PORT:-2299}"

say() { printf '%s\n' "$*"; }
die() { say "✗ $*"; exit 1; }

[ "$(id -u)" = 0 ] || die "Run this as root: sudo sh $0 $from  (or doas)"
from=$(cd "$from" && pwd)
home=$(getent passwd "$user" | cut -d: -f6)
[ -n "$home" ] || die "There's no user called $user here. (RUNNER_USER=<name> if the runner uses another.)"
for f in disk.qcow2 OVMF_CODE.fd OVMF_VARS.fd tpm test-key test-key.pub user bunny-vm.sh; do
    [ -e "$from/$f" ] || die "$from/$f is missing. Run tools/test-box/send-vm.sh again."
done

say "→ Checking this machine can run the VM"
[ -e /dev/kvm ] || die "/dev/kvm is missing, so VMs can't run fast here. Turn on
  virtualisation (Intel VT-x) in the BIOS, then run this again."
missing=""
command -v qemu-system-x86_64 >/dev/null 2>&1 && command -v qemu-img >/dev/null 2>&1 || missing="app-emulation/qemu"
command -v swtpm >/dev/null 2>&1 || missing="$missing app-crypt/swtpm"
if [ -n "$missing" ]; then
    say "✗ This machine needs QEMU and swtpm to run the VM. In /etc/bunny/bunny.toml,"
    say "  add to packages:"
    for p in $missing; do say "      \"$p\","; done
    say "  and, so QEMU can run 64-bit PCs (it builds none unless asked):"
    say "      [pkg.\"app-emulation/qemu\"]"
    say "      use = [\"qemu_softmmu_targets_x86_64\"]"
    say "  Then run  sudo bunny switch  (or doas) and this again."
    exit 1
fi
if ! qemu-system-x86_64 -netdev help 2>/dev/null | grep -qx user; then
    die "QEMU was built without its own networking (USE flag slirp), which the VM
  uses for SSH. Add \"slirp\" to the use list of [pkg.\"app-emulation/qemu\"] in
  /etc/bunny/bunny.toml, run  sudo bunny switch  (or doas), then this again."
fi
say "✓ KVM, QEMU and swtpm are here."

restart=no
if ! id -nG "$user" | tr ' ' '\n' | grep -qx kvm; then
    gpasswd -a "$user" kvm >/dev/null || die "Couldn't add $user to the kvm group."
    say "✓ $user can use KVM now (added to the kvm group)."
    restart=yes
fi

dest="$home/bunny-vm"
need=$(du -sk "$from/disk.qcow2" | cut -f1)
free=$(df -Pk "$home" | awk 'NR==2 {print $4}')
# Room for the VM, and for it to grow while tests run (about 20 GB more).
if [ "$free" -lt $((need + 20 * 1024 * 1024)) ]; then
    die "There's $((free / 1024 / 1024)) GB free in $home; the VM needs about
  $(( (need / 1024 / 1024) + 20 )) GB (its disk plus room to grow). Free some space
  (bunny clean --keep 3), then run this again."
fi
if [ -e "$dest" ]; then
    rm -rf "$dest.old"
    mv "$dest" "$dest.old"
    say "→ The VM that was there is now $dest.old (delete it once this one works)."
fi
mkdir -p "$dest"
for f in disk.qcow2 OVMF_CODE.fd OVMF_VARS.fd OVMF_VARS.blank.fd tpm test-key test-key.pub user known_hosts; do
    [ -e "$from/$f" ] && mv "$from/$f" "$dest/"
done
cp "$from/bunny-vm.sh" "$dest/.bunny-vm.sh"
chown -R "$user:$(id -gn "$user")" "$dest"
chmod 600 "$dest/test-key"

# Runs a command as the runner, with the VM's settings.
as_runner() {
    su -s /bin/sh "$user" -c "cd '$home' && HOME='$home' VM_DIR='$dest' VM_NAME='$vm_name' PORT='$port' HEADLESS=1 MEM='$mem' CPUS='$cpus' $1"
}
as_runner "qemu-img snapshot -c clean-install-auto '$dest/disk.qcow2'" \
    || die "Couldn't save the VM's starting point (snapshot clean-install-auto)."

say "→ Starting the VM once, without a window, to check it works ($cpus CPUs, $mem)"
as_runner "sh '$dest/.bunny-vm.sh' run >'$dest/first-start.log' 2>&1 &"
if ! as_runner "sh '$dest/.bunny-vm.sh' wait-ssh 300"; then
    as_runner "pkill -f 'qemu-system-x86_64 -name $vm_name '" || true
    die "The VM didn't answer within 5 minutes. What QEMU said is in
  $dest/first-start.log."
fi
check=$(as_runner "sh '$dest/.bunny-vm.sh' exec 'doas -n true && python3 -c \"print(1)\" && emerge --version'" 2>&1) || {
    as_runner "sh '$dest/.bunny-vm.sh' stop" >/dev/null 2>&1 || true
    say "✗ The VM started, but programs in it failed:"
    printf '%s\n' "$check" | tail -n 5 | sed 's/^/    /'
    say "  \"Illegal instruction\" means its programs were compiled for the other"
    say "  computer's processor. Then install a fresh test VM on this machine instead"
    say "  (docs/VM-TESTS.md, \"If the copied VM doesn't start\")."
    exit 1
}
as_runner "sh '$dest/.bunny-vm.sh' stop" >/dev/null 2>&1 || true
as_runner "qemu-img snapshot -a clean-install-auto '$dest/disk.qcow2'" || true
rm -f "$dest/.bunny-vm.sh"
say "✓ The VM starts and answers: $(printf '%s' "$check" | tail -n 1)"

if [ "$restart" = yes ]; then
    say "→ Restarting the runner so it can use KVM"
    rc-service "$service" restart >/dev/null || die "Couldn't restart $service. Restart it yourself:
  sudo rc-service $service restart  (or doas)"
fi
rm -rf "$from"
say "✓ Done. Open PRs are tested here every night at 12:30 AM (Toronto, in"
say "  winter). To try it now: the repository's Actions tab → \"PR tests in the"
say "  VM\" → Run workflow."
