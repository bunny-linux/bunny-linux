#!/bin/sh
# Makes this computer a GitHub runner for the PR tests in the VM
# (.github/workflows/pr-tests.yml), label `bunny-vm`. Run as root:
#
#   doas sh tools/test-box/setup-runner.sh --home <folder for the runner>
#
# It asks for a runner token: on GitHub, the repository's Settings →
# Actions → Runners → New self-hosted runner, the long code after --token.
#
# What it does:
#   - makes a user `runner` (no doas or sudo, not in wheel) whose home is
#     the folder you name (put it where there's room: the VM needs ~30 GB)
#   - lets it use KVM (the kvm group)
#   - downloads GitHub's runner into that home and registers it with the
#     labels self-hosted and bunny-vm only, so no other job comes here
#   - adds an OpenRC service, bunny-runner, started now and at boot
# Then copy the test VM to it: tools/test-box/send-vm.sh local
#
# To undo: rc-service bunny-runner stop; rc-update del bunny-runner;
# rm /etc/init.d/bunny-runner; userdel runner; delete the folder, and remove
# the runner on GitHub (Settings → Actions → Runners).
set -eu

repo_url="https://github.com/bunny-linux/bunny-linux"
user=runner
service=bunny-runner

say() { printf '%s\n' "$*"; }
die() { say "✗ $*"; exit 1; }

home=""
while [ $# -gt 0 ]; do
    case "$1" in
        --home) home="${2:?--home needs a folder}"; shift 2 ;;
        -h|--help) sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "I don't know \"$1\". Usage: doas sh $0 --home <folder>" ;;
    esac
done
[ -n "$home" ] || die "Say where the runner's files go: --home <folder> (it needs ~30 GB)."
[ "$(id -u)" = 0 ] || die "Run this as root: doas sh $0 --home $home"
command -v rc-service >/dev/null 2>&1 || die "This needs OpenRC (rc-service isn't here)."

say "→ Checking this computer can run the test VM"
[ -e /dev/kvm ] || die "/dev/kvm is missing: turn on virtualisation (SVM/VT-x) in the firmware settings."
for cmd in qemu-system-x86_64 qemu-img swtpm git curl tar python3 ssh; do
    command -v "$cmd" >/dev/null 2>&1 || die "$cmd isn't installed, and the tests need it."
done
getent group kvm >/dev/null || die "There's no kvm group on this computer."

if getent passwd "$user" >/dev/null; then
    home=$(getent passwd "$user" | cut -d: -f6)
    say "✓ The user $user is already here (home $home)."
else
    mkdir -p "$(dirname "$home")"
    useradd --create-home --home-dir "$home" --shell /bin/sh --comment "GitHub runner for Bunny Linux PR tests" "$user" \
        || die "Couldn't make the user $user."
    passwd -l "$user" >/dev/null 2>&1 || true
    say "✓ Made the user $user (home $home; it can't log in with a password)."
fi
gpasswd -a "$user" kvm >/dev/null
chmod 750 "$home"

as_runner() { su -s /bin/sh "$user" -c "cd '$home' && HOME='$home' $1"; }

if [ ! -x "$home/actions-runner/run.sh" ]; then
    say "→ Downloading GitHub's runner"
    version=$(curl -fsSL https://api.github.com/repos/actions/runner/releases/latest \
        | python3 -c 'import json,sys; print(json.load(sys.stdin)["tag_name"].lstrip("v"))') \
        || die "Couldn't ask GitHub for the runner's newest version."
    as_runner "mkdir -p actions-runner && curl -fsSL https://github.com/actions/runner/releases/download/v$version/actions-runner-linux-x64-$version.tar.gz | tar -xz -C actions-runner" \
        || die "Couldn't download the runner."
    say "✓ Runner $version downloaded."
fi

# GitHub's runner (.NET) can use OpenSSL 1.1 or 3, not 4. On a system with
# only OpenSSL 4, the runner gets its own OpenSSL 3, built into its home and
# used by it alone (LD_LIBRARY_PATH); nothing on the system changes.
ssl_version=3.5.10
ssl_env=""
has_ssl3=no
for lib in /usr/lib64/libssl.so.3 /usr/lib/libssl.so.3 /lib64/libssl.so.3 /usr/lib64/libssl.so.1.1; do
    [ -e "$lib" ] && has_ssl3=yes
done
if [ "$has_ssl3" = no ]; then
    if [ ! -f "$home/openssl3/lib/libssl.so.3" ]; then
        for cmd in perl make cc; do
            command -v "$cmd" >/dev/null 2>&1 || die "$cmd isn't installed; it's needed to build OpenSSL 3 for the runner."
        done
        say "→ This computer has only OpenSSL 4, which GitHub's runner can't use yet."
        say "  Building OpenSSL $ssl_version for the runner alone, in $home/openssl3"
        say "  (a few minutes)"
        as_runner "rm -rf openssl3-src && mkdir openssl3-src && curl -fsSL https://github.com/openssl/openssl/releases/download/openssl-$ssl_version/openssl-$ssl_version.tar.gz | tar -xz -C openssl3-src --strip-components=1 && cd openssl3-src && ./Configure --prefix='$home/openssl3' --libdir=lib shared no-tests >/dev/null && make -j\$(nproc) >/dev/null 2>&1 && make install_sw >/dev/null && cd .. && rm -rf openssl3-src" \
            || die "Building OpenSSL $ssl_version didn't work; the folder $home/openssl3-src has what's left of it."
        say "✓ OpenSSL $ssl_version built for the runner."
    fi
    ssl_env="LD_LIBRARY_PATH='$home/openssl3/lib'"
fi

if [ ! -f "$home/actions-runner/.runner" ]; then
    say ""
    say "Paste the runner token from GitHub (Settings → Actions → Runners → New"
    say "self-hosted runner: the code after --token), then press Enter:"
    stty -echo 2>/dev/null || true
    read -r token
    stty echo 2>/dev/null || true
    say ""
    [ -n "$token" ] || die "No token was given, so nothing was registered."
    as_runner "cd actions-runner && $ssl_env ./config.sh --unattended --replace --url '$repo_url' --token '$token' --name '$(hostname)-vm' --labels bunny-vm" \
        || die "Registering didn't work; what it printed above says why. If it says the
  token isn't valid (they last an hour), get a new one and run this again."
    say "✓ Registered as $(hostname)-vm, label bunny-vm."
fi

cat > "/etc/init.d/$service" <<INIT
#!/sbin/openrc-run
# GitHub runner for Bunny Linux PR tests (tools/test-box/setup-runner.sh)
description="GitHub runner for Bunny Linux PR tests"
supervisor=supervise-daemon
command="$home/actions-runner/run.sh"
command_user="$user:$user"
directory="$home/actions-runner"
supervise_daemon_args="--env HOME=$home --env USER=$user${ssl_env:+ --env LD_LIBRARY_PATH=$home/openssl3/lib}"
depend() {
    need net
}
INIT
chmod 755 "/etc/init.d/$service"
rc-update add "$service" default >/dev/null
rc-service "$service" restart >/dev/null 2>&1 || rc-service "$service" start >/dev/null \
    || die "The service didn't start. Try: rc-service $service start"
say "✓ The runner is running (service $service, also at every boot)."
say ""
say "Next, as yourself (not root), copy the test VM to it:"
say "  TMPDIR=$(dirname "$home") tools/test-box/send-vm.sh local"
