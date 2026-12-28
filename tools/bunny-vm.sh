#!/bin/sh
# bunny-vm.sh: Bunny Linux test VM (UEFI + Secure Boot + TPM 2.0 + KVM + 3D)
#
# Usage:
#   ./bunny-vm.sh run [file.iso]   start the VM (boots the ISO if given;
#                                  ISO=file.iso does the same)
#   ./bunny-vm.sh stop             shut the running VM down (asks for its password;
#                                  if it can't log in, asks you to power off
#                                  from the VM window)
#   ./bunny-vm.sh snap <name>      save a snapshot (VM must be off), with a
#                                  copy of the firmware's settings
#   ./bunny-vm.sh restore <name>   go back to a snapshot (VM must be off), and
#                                  to the firmware settings saved with it
#   ./bunny-vm.sh snaps            list snapshots
#   ./bunny-vm.sh reset-keys       wipe Secure Boot keys (back to Setup Mode)
#   ./bunny-vm.sh ssh [user]       SSH into the running VM (default: the VM's user)
#   ./bunny-vm.sh put <file>...    Copy files into the running VM (to the user's
#                                  home), one after another
#   ./bunny-vm.sh exec <command>   run one command in the VM over SSH, without
#                                  a terminal (for scripts like test-prs.sh);
#                                  INTERACTIVE=1 gives it one, for passwords
#   ./bunny-vm.sh wait-ssh [secs]  wait until the VM answers on SSH (default 240)
#   ./bunny-vm.sh forget-key       forget the VM's SSH key (after reinstalling it)
#   ./bunny-vm.sh port             show the VM's SSH port
#   ./bunny-vm.sh firmware         show the UEFI firmware file the VM starts with
#   ./bunny-vm.sh blank-settings   show the file of the firmware's blank settings
#                                  (what reset-keys copies; never the VM's own)
#   ./bunny-vm.sh screenshot <png> save a picture of the VM's screen (MONITOR_SOCK)
#   ./bunny-vm.sh drivers          say which of the VM's devices (disks, network,
#                                  screen) its system has a driver running for
#                                  (MONITOR_SOCK); needs no SSH, so it works on
#                                  a VM that doesn't answer
#   ./bunny-vm.sh start-tpm        start only the VM's software TPM and wait until
#                                  it's ready (run does this first)
#
# Options (environment variables):
#   MEM=8G CPUS=4 DISK_SIZE=60G GL=1   (GL=0 if 3D graphics won't start)
#   HEADLESS=1  no window (for test-prs.sh); log in with ssh
#   VM_DIR=...  where the VM's files are (default ~/bunny-vm); a file
#               OVMF_CODE.fd there is used instead of the system's firmware
#   VM=laptop   a second, separate VM (its own disk, snapshots and SSH
#               port), for testing with the laptop's disk layout:
#               VM=laptop ./bunny-vm.sh run
#   PORT=2230   use this SSH port instead (just this once)
#   VM_USER=test    the VM's user for ssh, put and stop. Remembered for this
#                   VM (in $VM_DIR/user) once given, so later commands
#                   don't need it. Without one: "you".
#   HOME_DISK=20G   also attach a second disk of this size (made once, kept
#                   in the VM's folder), for testing /home on another disk
#   SERIAL_LOG=file  also save everything the VM writes to its serial port
#                    (the firmware, GRUB, and the kernel with console=ttyS0)
#   MONITOR_SOCK=file  a QEMU monitor socket, for screenshots and drivers:
#                    ./bunny-vm.sh screenshot out.png
#
# SSH ports: the main VM uses 2222. Each named VM gets its own port the
# first time it's used, the lowest from 2223 up that no other named VM has,
# kept in $VM_DIR/port, so several VMs can run at once. Each VM also keeps
# its SSH key in its own file ($VM_DIR/known_hosts), so SSH never mixes up
# two VMs ("REMOTE HOST IDENTIFICATION HAS CHANGED").

set -eu

VM="${VM:-}"
if [ -n "$VM" ]; then
    case "$VM" in *[!a-z0-9-]*) echo "✗ VM names use a-z, 0-9 and -"; exit 1 ;; esac
    VM_DIR="${VM_DIR:-$HOME/bunny-vm-$VM}"
    NAME="bunny-$VM"
else
    VM_DIR="${VM_DIR:-$HOME/bunny-vm}"
    # VM_NAME: another name for the main VM's process, so a second copy (the
    # PR-test runner's, with its own PORT) can run beside yours.
    NAME="${VM_NAME:-bunnyos-test}"
    PORT="${PORT:-2222}"
fi
DISK="$VM_DIR/disk.qcow2"
VARS="$VM_DIR/OVMF_VARS.fd"
TPM_DIR="$VM_DIR/tpm"
MEM="${MEM:-8G}"
CPUS="${CPUS:-4}"
DISK_SIZE="${DISK_SIZE:-60G}"
GL="${GL:-1}"
USER_FILE="$VM_DIR/user"
KNOWN_HOSTS="$VM_DIR/known_hosts"
HOME_DISK_FILE="$VM_DIR/home.qcow2"

# Prints the SSH port this named VM keeps in $VM_DIR/port. A VM without one
# gets the lowest port from 2223 up that no other VM's port file names (and
# that nothing is listening on, when ss is there to check). It's saved once
# the VM's folder exists, so it stays the same from then on.
named_vm_port() {
    if [ -f "$VM_DIR/port" ]; then
        read -r saved < "$VM_DIR/port" || true
        case "$saved" in
            ''|*[!0-9]*) ;;
            *) echo "$saved"; return ;;
        esac
    fi
    taken=" "
    for file in "$HOME"/bunny-vm-*/port; do
        [ -f "$file" ] && [ "$file" != "$VM_DIR/port" ] || continue
        read -r other < "$file" || true
        taken="$taken$other "
    done
    candidate=2223
    while :; do
        case "$taken" in
            *" $candidate "*) ;;
            *)
                if ! command -v ss >/dev/null 2>&1 \
                    || ! ss -Hltn "sport = :$candidate" 2>/dev/null | grep -q .; then
                    break
                fi
                ;;
        esac
        candidate=$((candidate + 1))
    done
    if [ -d "$VM_DIR" ]; then
        echo "$candidate" > "$VM_DIR/port"
    fi
    echo "$candidate"
}

# The VM's user: VM_USER if given (and remembered in $VM_DIR/user for next
# time), else the remembered one, else "you".
if [ -n "${VM_USER:-}" ]; then
    case "$VM_USER" in
        *[!a-z0-9_-]*|-*) echo "✗ VM_USER should be a plain user name, like test"; exit 1 ;;
    esac
    saved_user=""
    if [ -f "$USER_FILE" ]; then
        read -r saved_user < "$USER_FILE" || true
    fi
    if [ "$saved_user" != "$VM_USER" ]; then
        mkdir -p "$VM_DIR"
        echo "$VM_USER" > "$USER_FILE"
        echo "→ Remembering $VM_USER as the ${VM:-main} VM's user (in $USER_FILE)"
    fi
else
    VM_USER=you
    if [ -f "$USER_FILE" ]; then
        read -r saved_user < "$USER_FILE" || true
        case "${saved_user:-}" in
            ''|*[!a-z0-9_-]*|-*) ;;
            *) VM_USER="$saved_user" ;;
        esac
    fi
fi

PORT_GIVEN="${PORT:+yes}"
if [ -n "$VM" ]; then
    PORT="${PORT:-$(named_vm_port)}"
else
    PORT="${PORT:-2222}"
fi

# The Secure Boot firmware sets this computer has, one per line: the code
# and its blank settings (code and settings must come from the same set).
# FIRMWARE_ROOT: look under this folder instead of / (for tests).
system_firmware() {
    for pair in \
        "/usr/share/edk2/OvmfX64/OVMF_CODE.secboot.4m.fd /usr/share/edk2/OvmfX64/OVMF_VARS.4m.fd" \
        "/usr/share/edk2/OvmfX64/OVMF_CODE.secboot.fd /usr/share/edk2/OvmfX64/OVMF_VARS.fd" \
        "/usr/share/edk2-ovmf/OVMF_CODE.secboot.fd /usr/share/edk2-ovmf/OVMF_VARS.fd" \
        "/usr/share/edk2/ovmf/OVMF_CODE.secboot.fd /usr/share/edk2/ovmf/OVMF_VARS.fd" \
        "/usr/share/qemu/edk2-x86_64-secure-code.fd /usr/share/qemu/edk2-i386-vars.fd"
    do
        # shellcheck disable=SC2086  # two paths, split on purpose
        set -- $pair
        code="${FIRMWARE_ROOT:-}$1" vars="${FIRMWARE_ROOT:-}$2"
        if [ -f "$code" ] && [ -f "$vars" ]; then echo "$code $vars"; fi
    done
}

no_firmware() {
    echo "✗ Couldn't find Secure Boot UEFI firmware." >&2
    echo "  Run this and send me the output:" >&2
    echo "  ls -R /usr/share/edk2* /usr/share/qemu 2>/dev/null | grep -i '\.fd'" >&2
    exit 1
}

# Sets CODE: the firmware the VM starts with.
find_firmware() {
    # A VM copied from another computer (tools/test-box/send-vm.sh) brings
    # the firmware it was installed with, so its saved settings still match.
    if [ -f "$VM_DIR/OVMF_CODE.fd" ] && [ -f "$VARS" ]; then
        CODE="$VM_DIR/OVMF_CODE.fd"; return 0
    fi
    first=$(system_firmware | head -n 1)
    [ -n "$first" ] || no_firmware
    CODE="${first%% *}"
}

# Sets BLANK: the firmware's blank settings, as they come in the firmware
# package (no boot entries, no keys, Setup Mode). A new VM starts with a
# copy, reset-keys puts one back, and test-prs.sh starts every test from
# one. Never the VM's own OVMF_VARS.fd: that is the used copy, with every
# boot entry and key the tests before wrote there. (Until December 24 a VM
# with its own OVMF_CODE.fd got exactly that, so the test machine's "blank"
# settings were full: Boot0007 and 9 KB free.)
blank_settings() {
    # send-vm.sh sends the blank file with the VM.
    if [ -f "$VM_DIR/OVMF_VARS.blank.fd" ]; then
        BLANK="$VM_DIR/OVMF_VARS.blank.fd"; return 0
    fi
    if [ ! -f "$VM_DIR/OVMF_CODE.fd" ]; then
        first=$(system_firmware | head -n 1)
        [ -n "$first" ] || no_firmware
        BLANK="${first#* }"; return 0
    fi
    # The VM brought its own firmware: the blank settings are the ones from
    # the same set, so first look for this computer's copy of that very
    # firmware file.
    BLANK=$(system_firmware | while read -r code vars; do
        if cmp -s "$code" "$VM_DIR/OVMF_CODE.fd"; then echo "$vars"; break; fi
    done)
    [ -z "$BLANK" ] || return 0
    # Not the same file (another version of the package): a set whose code
    # and settings are the same sizes as the VM's has the same layout.
    code_size=$(wc -c <"$VM_DIR/OVMF_CODE.fd")
    vars_size=$(wc -c 2>/dev/null <"$VARS" || echo none)
    BLANK=$(system_firmware | while read -r code vars; do
        if [ "$(wc -c <"$code")" = "$code_size" ] && [ "$(wc -c <"$vars")" = "$vars_size" ]; then
            echo "$vars"; break
        fi
    done)
    [ -z "$BLANK" ] || return 0
    echo "✗ Couldn't find the blank firmware settings that go with this VM's own" >&2
    echo "  firmware ($VM_DIR/OVMF_CODE.fd). None of this computer's firmware" >&2
    echo "  sets is the same, and the VM's own OVMF_VARS.fd is the used copy, so" >&2
    echo "  it can't stand in for the blank one." >&2
    echo "  To fix it: on the computer the VM came from, run" >&2
    echo "    tools/bunny-vm.sh blank-settings" >&2
    echo "  and copy the file it names to $VM_DIR/OVMF_VARS.blank.fd here" >&2
    echo "  (or send the VM again with tools/test-box/send-vm.sh, which sends it)." >&2
    exit 1
}

setup() {
    find_firmware
    mkdir -p "$VM_DIR" "$TPM_DIR"
    # A new named VM keeps the port it was just given (not a PORT=… one).
    if [ -n "$VM" ] && [ -z "$PORT_GIVEN" ] && [ ! -f "$VM_DIR/port" ]; then
        echo "$PORT" > "$VM_DIR/port"
    fi
    if [ ! -f "$DISK" ]; then
        echo "→ Creating $DISK_SIZE virtual disk"
        qemu-img create -f qcow2 "$DISK" "$DISK_SIZE" >/dev/null
    fi
    if [ -n "${HOME_DISK:-}" ] && [ ! -f "$HOME_DISK_FILE" ]; then
        echo "→ Creating a second $HOME_DISK virtual disk (for /home)"
        qemu-img create -f qcow2 "$HOME_DISK_FILE" "$HOME_DISK" >/dev/null
    fi
    if [ ! -f "$VARS" ]; then
        echo "→ Creating fresh UEFI settings (Secure Boot in Setup Mode)"
        blank_settings
        cp "$BLANK" "$VARS"
    fi
}

check_off() {
    if pgrep -f "qemu-system-x86_64 -name $NAME " >/dev/null; then
        echo "✗ The VM is running. Shut it down first."
        exit 1
    fi
}

# The VM's software TPM 2.0. QEMU gives up at once when swtpm's socket isn't
# there yet ("Failed to connect to …/tpm/sock: No such file or directory"),
# so this waits until the socket is there instead of a fixed second: on a
# busy test machine one second wasn't always enough (fix 45 in the roadmap).
# swtpm ends by itself when the VM shuts down (--terminate).
TPM_WAIT="${TPM_WAIT:-30}"
start_tpm() {
    sock="$TPM_DIR/sock"
    tpm_log="$VM_DIR/swtpm.log"
    mkdir -p "$TPM_DIR"
    end_lone_tpm "$sock"
    rm -f "$sock"
    swtpm socket --tpm2 --tpmstate dir="$TPM_DIR" \
        --ctrl type=unixio,path="$sock" --terminate >"$tpm_log" 2>&1 &
    tpm_pid=$!
    tenths=0
    until [ -S "$sock" ]; do
        if ! kill -0 "$tpm_pid" 2>/dev/null; then
            echo "✗ The VM's software TPM (swtpm) stopped as it started, so the VM wasn't started."
            if [ -s "$tpm_log" ]; then
                echo "  What swtpm said:"
                sed 's/^/    /' "$tpm_log"
            fi
            echo "  To try again: tools/bunny-vm.sh run"
            exit 1
        fi
        if [ "$tenths" -ge $((TPM_WAIT * 10)) ]; then
            kill "$tpm_pid" 2>/dev/null || true
            echo "✗ The VM's software TPM (swtpm) wasn't ready after $TPM_WAIT seconds, so the VM wasn't started."
            echo "  The computer may be very busy. To try again: tools/bunny-vm.sh run"
            exit 1
        fi
        sleep 0.1
        tenths=$((tenths + 1))
    done
}

# An swtpm left from this VM's last start keeps running when its QEMU never
# connected (QEMU stopped at once), and it may still hold the TPM's files.
# It gets a few seconds to end by itself, then it's ended, but only while no
# QEMU of this VM is running: a running VM still needs its swtpm.
end_lone_tpm() {
    pgrep -f "qemu-system-x86_64 -name $NAME " >/dev/null && return 0
    for _ in 1 2 3 4 5; do
        pgrep -f "swtpm socket .*path=$1( |$)" >/dev/null || return 0
        sleep 1
    done
    echo "→ Ending a software TPM (swtpm) left from this VM's last start"
    pkill -f "swtpm socket .*path=$1( |$)" || true
    sleep 1
}

run() {
    setup
    [ -e /dev/kvm ] || { echo "✗ /dev/kvm missing: KVM isn't enabled in your kernel."; exit 1; }

    start_tpm

    if [ "${HEADLESS:-0}" = "1" ]; then
        GFX="-device virtio-vga -display none"
    elif [ "$GL" = "1" ]; then
        GFX="-device virtio-vga-gl -display gtk,gl=on"
    else
        GFX="-device virtio-vga -display gtk"
    fi

    CDROM=""
    if [ -n "${1:-}" ]; then
        [ -f "$1" ] || { echo "✗ ISO not found: $1"; exit 1; }
        CDROM="-cdrom $1"
    fi
    EXTRA=""
    [ -n "${SERIAL_LOG:-}" ] && EXTRA="$EXTRA -serial file:$SERIAL_LOG"
    [ -n "${MONITOR_SOCK:-}" ] && EXTRA="$EXTRA -monitor unix:$MONITOR_SOCK,server,nowait"
    SECOND=""
    if [ -n "${HOME_DISK:-}" ]; then
        SECOND="-drive file=$HOME_DISK_FILE,if=virtio,format=qcow2"
    fi

    echo "→ Starting the ${VM:-main} Bunny Linux test VM ($CPUS CPUs, $MEM RAM, SSH on port $PORT)"
    # shellcheck disable=SC2086
    exec qemu-system-x86_64 -name "$NAME" \
        -enable-kvm -cpu host -smp "$CPUS" -m "$MEM" \
        -machine q35,smm=on \
        -global driver=cfi.pflash01,property=secure,value=on \
        -drive if=pflash,format=raw,unit=0,file="$CODE",readonly=on \
        -drive if=pflash,format=raw,unit=1,file="$VARS" \
        -drive file="$DISK",if=virtio,format=qcow2 \
        $SECOND \
        -chardev socket,id=chrtpm,path="$TPM_DIR/sock" \
        -tpmdev emulator,id=tpm0,chardev=chrtpm \
        -device tpm-tis,tpmdev=tpm0 \
        $GFX \
        -nic user,model=virtio-net-pci,hostfwd=tcp::$PORT-:22 \
        -device virtio-rng-pci \
        -usb -device usb-tablet \
        $EXTRA \
        $CDROM
}

# A picture of the VM's screen as it is now (needs MONITOR_SOCK when it
# was started). QEMU writes the file itself, so the path is the host's.
screenshot() {
    [ -n "${MONITOR_SOCK:-}" ] && [ -S "$MONITOR_SOCK" ] \
        || { echo "✗ No monitor socket: start the VM with MONITOR_SOCK=..."; exit 1; }
    out=$(realpath -m "$1")
    python3 - "$MONITOR_SOCK" "$out" <<'PY'
import socket, sys, time
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
s.settimeout(5)
time.sleep(0.3)
s.sendall(("screendump %s -f png\n" % sys.argv[2]).encode())
time.sleep(2)
s.close()
PY
    if [ -s "$out" ]; then
        echo "→ Saved the screen to $out"
    else
        echo "✗ QEMU didn't save a screenshot"; exit 1
    fi
}

# Which of the VM's virtio devices its system runs a driver for, asked from
# QEMU, not from the VM. "network: no driver" on a VM that doesn't answer
# means its system started without its network driver (fix 42's kind).
drivers() {
    [ -n "${MONITOR_SOCK:-}" ] && [ -S "$MONITOR_SOCK" ] \
        || { echo "✗ No monitor socket: start the VM with MONITOR_SOCK=..."; exit 1; }
    python3 - "$MONITOR_SOCK" <<'PY'
import re, socket, sys

NAMES = {"virtio-net": "network", "virtio-blk": "disk", "virtio-gpu": "screen"}

monitor = socket.socket(socket.AF_UNIX)
monitor.settimeout(10)

def answer():
    text = b""
    while not text.endswith(b"(qemu) "):
        part = monitor.recv(4096)
        if not part:
            sys.exit("✗ QEMU closed its monitor, so the VM has ended.")
        text += part
    return text.decode(errors="replace")

def ask(command):
    monitor.sendall((command + "\n").encode())
    return answer()

found = 0
try:
    monitor.connect(sys.argv[1])
    answer()  # QEMU's greeting
    # One line per device: /machine/.../virtio-backend [virtio-net]
    for path, kind in re.findall(r"^(/machine\S+) \[(\S+)\]", ask("info virtio"), re.M):
        if kind in NAMES:
            found += 1
            running = "DRIVER_OK" in ask("info virtio-status " + path)
            print(NAMES[kind] + ": " + ("driver running" if running else "no driver"))
except OSError as error:
    sys.exit("✗ QEMU's monitor didn't answer: %s" % error)
if not found:
    sys.exit("✗ QEMU listed no devices to ask about (this needs QEMU 7.2 or newer).")
PY
}

# ssh and scp with this VM's own known_hosts file. A new key is saved the
# first time; a different one later is refused (see forget-key). The quotes
# inside the option keep a folder name with spaces in one piece.
vm_ssh() {
    mkdir -p "$VM_DIR"
    # shellcheck disable=SC2046 # key_option is empty or one -o word
    ssh -p "$PORT" -o "UserKnownHostsFile=\"$KNOWN_HOSTS\"" \
        -o StrictHostKeyChecking=accept-new $(key_option) "$@"
}

# The VM's own SSH key, if test-prs.sh made one (tools/test-prs.sh --setup),
# so scripts can log in without a password. Interactive logins still work.
key_option() {
    [ -f "$VM_DIR/test-key" ] && printf '%s' "-o IdentityFile=$VM_DIR/test-key"
}
vm_scp() {
    mkdir -p "$VM_DIR"
    # shellcheck disable=SC2046 # key_option is empty or one -o word
    scp -P "$PORT" -o "UserKnownHostsFile=\"$KNOWN_HOSTS\"" \
        -o StrictHostKeyChecking=accept-new $(key_option) "$@"
}

# Runs ssh or scp; if it fails because of the key, says what to do.
with_key_hint() {
    errf=$(mktemp)
    # Show ssh's messages as they come, and keep a copy to explain them.
    # (|| keeps `set -e` from ending the script before the status is kept)
    { { st=0; "$@" 2>&1 1>&3 3>&- || st=$?; echo "$st" > "$errf.status"; } | tee "$errf" >&2; } 3>&1
    status=$(cat "$errf.status" 2>/dev/null || echo 1)
    if [ "$status" = 255 ]; then
        explain_ssh_failure "$errf"
    fi
    rm -f "$errf" "$errf.status"
    return "$status"
}

# Says why ssh or scp couldn't connect, from what it printed ($1).
explain_ssh_failure() {
    echo "✗ Couldn't connect to the ${VM:-main} VM."
    if ! vm_running; then
        echo "  It isn't running. Start it: ${VM:+VM=$VM }$0 run"
    elif grep -q "IDENTIFICATION HAS CHANGED\|Host key verification failed" "$1"; then
        echo "  Its SSH key changed: the VM was reinstalled (or is running a different"
        echo "  system). Forget the old key and try again:"
        echo "  ${VM:+VM=$VM }$0 forget-key"
    elif grep -q "Connection reset\|kex_exchange_identification\|Connection closed by" "$1"; then
        echo "  SSH isn't running in the VM yet. In the VM window, log in and run:"
        echo "  doas rc-service sshd start     (or sudo rc-service sshd start)"
    elif grep -q "Connection refused" "$1"; then
        echo "  The VM is still starting. Wait a few seconds and try again."
    elif grep -q "Permission denied" "$1"; then
        echo "  The password was wrong, or this VM's user isn't \"$VM_USER\". To use"
        echo "  another user: VM_USER=<name> ${VM:+VM=$VM }$0 $CMD"
    else
        echo "  If SSH said the host key changed, forget the old key and try again:"
        echo "  ${VM:+VM=$VM }$0 forget-key"
    fi
}

forget_key() {
    if [ -f "$KNOWN_HOSTS" ]; then
        ssh-keygen -R "[localhost]:$PORT" -f "$KNOWN_HOSTS" >/dev/null 2>&1 || true
        rm -f "$KNOWN_HOSTS.old"
    fi
    echo "✓ Forgot the ${VM:-main} VM's SSH key. The next ssh saves the new one."
}

# Whether this VM is running.
vm_running() {
    pgrep -f "qemu-system-x86_64 -name $NAME " >/dev/null
}

# Waits up to $1 seconds for the VM to be off. Returns 1 if it's still on.
wait_off() {
    i=0
    while vm_running; do
        i=$((i + 1))
        [ "$i" -le "$1" ] || return 1
        sleep 1
    done
}

stop() {
    if ! vm_running; then
        echo "✓ The VM is already off."
        return 0
    fi
    echo "→ Shutting the VM down as $VM_USER (it may ask for $VM_USER's password in the VM)"
    TERM=xterm-256color vm_ssh -o ConnectTimeout=5 -t "$VM_USER@localhost" \
        'if command -v doas >/dev/null; then doas poweroff; else sudo poweroff; fi' || true
    # ssh's exit status can't tell "logged in and powered off" (the
    # connection drops) from "couldn't log in", so look at the VM instead.
    if ! wait_off 15; then
        echo "  Couldn't shut it down over SSH (is sshd running in the VM, and is"
        echo "  $VM_USER its user? VM_USER=<name> sets it). In the VM window, run:"
        echo "  doas poweroff     (or sudo poweroff)"
        echo "→ Waiting for the VM to turn off…"
        if ! wait_off 180; then
            echo "✗ The VM is still running. Close its window, or shut it down from inside."
            exit 1
        fi
    fi
    echo "✓ The VM is off."
}

# The firmware's settings (boot entries, Secure Boot keys, crash records the
# kernel keeps there) live in OVMF_VARS.fd, outside the disk, so a disk
# snapshot alone doesn't bring them back. Without this, everything a test
# writes there stays for every later test: boot entries from real installs,
# enrolled keys, and the leftovers of each write, until the firmware's
# small store is full ("no space left on device" from sbctl, December 22).
# So a snapshot keeps a copy of them, and restoring it puts that copy back.
snap_vars_file() { echo "$VM_DIR/OVMF_VARS.$1.fd"; }

snap() {
    check_off
    qemu-img snapshot -c "$1" "$DISK"
    [ ! -f "$VARS" ] || cp "$VARS" "$(snap_vars_file "$1")"
    echo "✓ Saved snapshot: $1"
}

restore() {
    check_off
    qemu-img snapshot -a "$1" "$DISK"
    if [ -f "$(snap_vars_file "$1")" ]; then
        cp "$(snap_vars_file "$1")" "$VARS"
        echo "✓ Restored: $1 (and its firmware settings)"
    else
        # Snapshots saved before December 23 have no copy: the firmware's
        # settings stay as they are, as they always did.
        echo "✓ Restored: $1 (the firmware's settings weren't saved with it, so they stay as they are)"
    fi
}

# Copies each file into the VM's home folder, one scp at a time, saying
# which went over. Stops at the first that fails.
put() {
    [ $# -gt 0 ] || { echo "✗ Name at least one file to copy."; exit 1; }
    for file in "$@"; do
        [ -e "$file" ] || { echo "✗ $file doesn't exist, so nothing was copied."; exit 1; }
    done
    for file in "$@"; do
        with_key_hint vm_scp "$file" "$VM_USER@localhost:" || exit $?
        echo "✓ Copied $file to $VM_USER's home folder in the ${VM:-main} VM."
    done
}

CMD="${1:-run}"
case "$CMD" in
    run)        shift 2>/dev/null || true; run "${1:-${ISO:-}}" ;;
    stop)       stop ;;
    snap)       snap "${2:?name needed}" ;;
    restore)    restore "${2:?name needed}" ;;
    snaps)      qemu-img snapshot -l "$DISK" ;;
    reset-keys) check_off; blank_settings; cp "$BLANK" "$VARS"; echo "✓ Secure Boot keys wiped (Setup Mode)" ;;
    put)        shift; put "$@" ;;
    exec)       shift; [ $# -gt 0 ] || { echo "✗ Say which command to run."; exit 1; }
                if [ "${INTERACTIVE:-0}" = 1 ]; then
                    TERM=xterm-256color vm_ssh -t "$VM_USER@localhost" "$*"
                else
                    vm_ssh -o BatchMode=yes -o ConnectTimeout=5 "$VM_USER@localhost" "$*"
                fi ;;
    wait-ssh)   secs="${2:-240}"; i=0
                until vm_ssh -o BatchMode=yes -o ConnectTimeout=3 "$VM_USER@localhost" true >/dev/null 2>&1; do
                    i=$((i + 3)); [ "$i" -lt "$secs" ] || { echo "✗ The VM didn't answer on SSH within ${secs}s."; exit 1; }
                    sleep 3
                done ;;
    # TERM: the VM may not know your terminal (e.g. kitty), so use a common one
    ssh)        TERM=xterm-256color with_key_hint vm_ssh "${2:-$VM_USER}@localhost" ;;
    forget-key) forget_key ;;
    port)       echo "$PORT" ;;
    firmware)   find_firmware; echo "$CODE" ;;
    blank-settings) blank_settings; echo "$BLANK" ;;
    screenshot) screenshot "${2:?say where to save it, e.g. screen.png}" ;;
    drivers)    drivers ;;
    start-tpm)  start_tpm; echo "✓ The VM's software TPM is ready: $TPM_DIR/sock" ;;
    *)          sed -n '2,59p' "$0" ;;
esac
