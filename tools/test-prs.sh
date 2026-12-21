#!/bin/sh
# Runs the automated VM test of each open pull request, one after another,
# and writes one report, so a pile of PRs can be checked in one sitting.
#
#   tools/test-prs.sh --setup     once: prepare the test VM (asks the VM
#                                 user's password 3 times, then never again;
#                                 HEADLESS=0 shows the VM's window)
#   tools/test-prs.sh             every open daily PR that has a test
#   tools/test-prs.sh 335 337     just these PRs
#   tools/test-prs.sh main        the main branch (the smoke test only)
#   tools/test-prs.sh --main      every test in tests/vm against main, each
#                                 in a fresh VM (the merged PRs' tests, on
#                                 the combined build)
#   tools/test-prs.sh --main limine flatpak-apps
#                                 just these tests against main
#   tools/test-prs.sh --main --list
#                                 only say which tests --main would run
#
# For each PR: builds its bunny, restores the VM to a fresh install, copies
# bunny and the tests in, runs tests/vm/smoke.sh and the PR's own
# tests/vm/<branch name>.sh, and shuts the VM down. The VM runs without a
# window. The report goes to ~/bunny-test-report.md; each PR's full output
# to ~/.cache/bunny-test-prs/<number>.txt.
#
# Needs: the main test VM with its clean-install snapshot, git, cargo, curl
# and python3. Nothing outside the VM and ~/.cache/bunny-test-prs is changed.
#
# On the test machine (.github/workflows/pr-tests.yml) two settings change
# where things come from and go:
#   BUNNY_BUILDS=dir  bunny already built for each PR, in dir/bunny-<number>/
#                     (bunny, and info: branch, title and commit, one line
#                     separated by tabs), so nothing is compiled here and no
#                     PR's code runs outside the VM
#   TEST_OUT=dir      the report (report.md) and each PR's result
#                     (<number>.md, <number>.txt, <number>.sha) go here
#   JOBS=3            test 3 PRs side by side, each in its own VM (a fresh
#                     layer over one copy of clean-install-auto, with its
#                     own SSH port); MEM and CPUS are then per VM
# With --main, BUNNY_BUILDS has one build, dir/bunny-main/, used for every
# test, and each test's results are named main-<test> (main-limine.md, …).
# .github/workflows/main-tests.yml runs it that way.
# Only PRs from branches in bunny-linux/bunny-linux are tested, never from
# forks.

set -u

here=$(cd "$(dirname "$0")/.." && pwd)
vm="$here/tools/bunny-vm.sh"
work="$HOME/.cache/bunny-test-prs"
builds="${BUNNY_BUILDS:-}"
results="${TEST_OUT:-$work}"
if [ -n "${TEST_OUT:-}" ]; then report="$TEST_OUT/report.md"; else report="$HOME/bunny-test-report.md"; fi
api="https://api.github.com/repos/bunny-linux/bunny-linux"
vm_dir="${VM_DIR:-$HOME/bunny-vm}"
snapshot="clean-install-auto"
# No window, unless HEADLESS=0 (for --setup, when the VM's boot menu waits
# for a key).
export HEADLESS="${HEADLESS:-1}"
# The commit of main a --main run tests (prepare sets it).
main_sha=""

say() { printf '%s\n' "$*"; }
die() { say "✗ $*"; exit 1; }

# A --main run's tests are named main-<test>; PRs are numbers.
is_main_test() { case "$1" in main-?*) return 0 ;; *) return 1 ;; esac; }

# The tests --main runs when none are named: every tests/vm/*.sh in this
# checkout but the helpers, the smoke test (which runs with each anyway) and
# the daytime tests (# schedule: daytime).
# Real installs (# needs: spare-disk) first: they take 20–40 minutes, so
# starting them first spreads them over the lanes and the run ends sooner.
main_tests() {
    for f in "$here"/tests/vm/*.sh; do
        name=$(basename "$f" .sh)
        case "$name" in lib|smoke) continue ;; esac
        # Daytime tests (an hour or more each) run only when named: the
        # daytime runs name them (tools/test-box/daytime.sh).
        grep -q '^# schedule: daytime' "$f" && continue
        if grep -q '^# needs: spare-disk' "$f"; then echo "0 $name"; else echo "1 $name"; fi
    done | sort | cut -d' ' -f2
}

# Which tests --main runs: the ones named after it (a name or a path, like
# limine or tests/vm/limine.sh), or all of them.
main_list() {
    if [ $# -gt 0 ]; then
        for t in "$@"; do t=$(basename "$t" .sh); echo "$t"; done
    else
        main_tests
    fi
}

# Help needs nothing installed: the comment at the top of this file.
case "${1:-}" in
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit ;;
esac

if [ "${1:-}" = --main ]; then
    shift
    list_only=0
    if [ "${1:-}" = --list ]; then list_only=1; shift; fi
    main_names=$(main_list "$@")
    [ -n "$main_names" ] || die "There are no tests in $here/tests/vm to run."
    if [ "$list_only" = 1 ]; then
        say "--main would run these against main, each in a fresh VM:"
        printf '%s\n' "$main_names" | sed 's/^/  /'
        exit 0
    fi
    # One word per test: main-<test>.
    # shellcheck disable=SC2046 # one word per test name
    set -- $(printf '%s\n' "$main_names" | sed 's/^/main-/')
fi

needs="git curl python3 qemu-img ssh"
[ -n "$builds" ] || needs="$needs cargo"
for tool in $needs; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool isn't installed, and this needs it."
done
[ -x "$vm" ] || die "tools/bunny-vm.sh isn't here; run this from the bunny repository."
mkdir -p "$work" "$results"

has_snapshot() { qemu-img snapshot -l "$vm_dir/disk.qcow2" 2>/dev/null | grep -qw "$1"; }

start_vm() {
    "$vm" stop >/dev/null 2>&1
    if [ "$jobs" -gt 1 ]; then
        # This lane's own VM: a fresh layer over the shared starting point
        # ($base), with its own copy of the firmware settings and TPM.
        mkdir -p "$VM_DIR"
        rm -rf "$VM_DIR/disk.qcow2" "$VM_DIR/tpm"
        for f in OVMF_VARS.fd OVMF_CODE.fd test-key test-key.pub user known_hosts; do
            [ -f "$vm_dir/$f" ] && cp "$vm_dir/$f" "$VM_DIR/"
        done
        cp -R "$vm_dir/tpm" "$VM_DIR/tpm" && rm -f "$VM_DIR/tpm/sock"
        qemu-img create -q -f qcow2 -b "$base" -F qcow2 "$VM_DIR/disk.qcow2" || return 1
    else
        "$vm" restore "$1" >/dev/null || return 1
    fi
    "$vm" run >"$lane_dir/vm.log" 2>&1 &
    "$vm" wait-ssh 300
}

# Starts the system a real install put on the spare disk, as its own VM, and
# runs the test's checks there (as the user the test made, with the test
# key it put in). Its result lines go into the PR's output.
boot_installed() {
    from="${VM_DIR:-$vm_dir}"
    boot="$lane_dir/installed"
    say "  → starting the installed system"
    echo "" >>"$out_file"
    if [ ! -f "$from/home.qcow2" ]; then
        printf 'FAIL  the installed system starts\n      the spare disk is gone\n' >>"$out_file"
        return 0
    fi
    rm -rf "$boot" && mkdir -p "$boot"
    mv "$from/home.qcow2" "$boot/disk.qcow2"
    # The firmware settings hold the boot entry the install wrote.
    for f in OVMF_VARS.fd OVMF_CODE.fd test-key test-key.pub; do
        [ -f "$from/$f" ] && cp "$from/$f" "$boot/"
    done
    cp -R "$from/tpm" "$boot/tpm" && rm -f "$boot/tpm/sock"
    head -n 1 "$1" | sed -n 's/^# user: //p' >"$boot/user"
    [ -s "$boot/user" ] || echo tester >"$boot/user"
    (
        # What the firmware, GRUB and (with console=ttyS0) the kernel write
        # to the serial port, and a monitor socket for a screenshot, so a
        # start that never answers can be seen afterwards.
        export VM_DIR="$boot" VM_NAME="${VM_NAME:-bunnyos-test}-installed" \
            PORT=$((${PORT:-2222} + 30 + ${lane:-0})) \
            SERIAL_LOG="$boot/serial.log" MONITOR_SOCK="$boot/monitor.sock"
        unset HOME_DISK
        "$vm" run >"$lane_dir/installed.log" 2>&1 &
        if "$vm" wait-ssh 420; then
            echo "PASS  the installed system starts and answers SSH" >>"$out_file"
            "$vm" put "$1" >/dev/null 2>&1
            "$vm" exec 'sh ~/boot-check.sh' >>"$out_file" 2>&1
        else
            shot="$results/${pr:-boot}-installed.png"
            "$vm" screenshot "$shot" >/dev/null 2>&1 || shot=""
            {
                echo "FAIL  the installed system starts and answers SSH"
                echo "      no answer within 7 minutes"
                [ -n "$shot" ] && echo "      the screen at that moment: $(basename "$shot") in the run's vm-test-results files"
                if [ -s "$boot/serial.log" ]; then
                    echo "      the last lines on its serial port (firmware, GRUB, kernel):"
                    # Without the colour and cursor codes, printable text only.
                    sed 's/\x1b\[[0-9;?]*[A-Za-z]//g; s/\r/\n/g' "$boot/serial.log" \
                        | tr -cd '[:print:]\n' | grep -v '^[[:space:]]*$' | tail -n 40 \
                        | sed 's/^/      | /'
                else
                    echo "      nothing came out of its serial port"
                fi
            } >>"$out_file"
        fi
        "$vm" stop >/dev/null 2>&1
    )
    rm -rf "$boot"
}

# Reads a PR's branch, title and commit, and fetches that commit as
# refs/bunny-test/<number>. Done for every PR before any test starts, one at
# a time: fetches running side by side in one repository trip over each
# other's locks. A problem goes to $work/pr-<number>.err (title, result).
prepare() {
    pr="$1"
    rm -f "$work/pr-$pr.info" "$work/pr-$pr.err" "$results/$pr.sha"
    if [ "$pr" = main ]; then
        info=$(printf 'main\tmain branch\t')
    elif is_main_test "$pr"; then
        # Every test of a --main run tests the same commit of main: the one
        # that was built, or the one the first test fetched.
        if [ -z "$main_sha" ] && [ -n "$builds" ] && [ -f "$builds/bunny-main/info" ]; then
            main_sha=$(head -n 1 "$builds/bunny-main/info" | cut -f3)
        fi
        info=$(printf 'main\tmain: %s\t%s' "${pr#main-}" "$main_sha")
    elif [ -n "$builds" ] && [ -f "$builds/bunny-$pr/info" ]; then
        info=$(head -n 1 "$builds/bunny-$pr/info")
    elif ! info=$(pr_info "$pr"); then
        printf '%s\n%s\n' "(couldn't read it from GitHub)" "✗ couldn't read #$pr from GitHub" >"$work/pr-$pr.err"
        return 0
    fi
    if [ -z "$info" ]; then
        printf '%s\n%s\n' "(from a fork)" "not tested: PRs from forks are never tested on the test machine" >"$work/pr-$pr.err"
        return 0
    fi
    branch=$(printf '%s' "$info" | cut -f1)
    sha=$(printf '%s' "$info" | cut -f3)
    # The exact commit that was built, when it's known. A checkout made by
    # GitHub Actions is shallow, so it only fetches that one commit.
    depth=""
    [ "$(git -C "$here" rev-parse --is-shallow-repository)" = true ] && depth="--depth=1"
    # shellcheck disable=SC2086 # $depth is empty or one word
    if ! git -C "$here" fetch -q $depth origin "+${sha:-$branch}:refs/bunny-test/$pr"; then
        printf '%s\n%s\n' "$(printf '%s' "$info" | cut -f2)" "✗ couldn't fetch $branch" >"$work/pr-$pr.err"
        return 0
    fi
    git -C "$here" rev-parse "refs/bunny-test/$pr" >"$results/$pr.sha"
    is_main_test "$pr" && [ -z "$main_sha" ] && main_sha=$(cat "$results/$pr.sha")
    printf '%s\n' "$info" >"$work/pr-$pr.info"
}

# Once: a snapshot of the fresh install where the VM's user can use doas
# without a password and log in with a key, so tests never stop to ask.
setup() {
    has_snapshot clean-install || die "The VM has no clean-install snapshot yet. Install the test VM first (see tools/bunny-vm.sh)."
    [ -f "$vm_dir/test-key" ] || ssh-keygen -q -t ed25519 -N '' -C bunny-vm-test -f "$vm_dir/test-key" \
        || die "couldn't make an SSH key for the VM."
    if [ "$HEADLESS" = 1 ]; then
        say "→ Starting the VM from clean-install (no window)"
    else
        say "→ Starting the VM from clean-install. If its boot menu waits, press"
        say "  Enter in the VM's window."
    fi
    "$vm" stop >/dev/null 2>&1
    "$vm" restore clean-install >/dev/null || die "couldn't restore clean-install."
    "$vm" run >"$work/vm.log" 2>&1 &
    # wait-ssh can't log in yet (no key), so wait for the port instead.
    i=0
    # 127.0.0.1, not localhost: ssh-keyscan tries only the first address
    # localhost has (often IPv6), and the VM's port is IPv4 only.
    until ssh-keyscan -p "$("$vm" port)" 127.0.0.1 2>/dev/null | grep -q .; do
        i=$((i + 3)); [ "$i" -lt 300 ] || die "The VM didn't start SSH within 5 minutes. If its boot menu
  waits for a key, run this with a window and press Enter there:
  HEADLESS=0 tools/test-prs.sh --setup"
        sleep 3
    done
    sleep 5
    # What changes in the VM, in this snapshot only.
    # One file, so its copy asks for the password only once.
    printf "key='%s'\n" "$(cat "$vm_dir/test-key.pub")" >"$work/bunny-test-setup.sh"
    cat >>"$work/bunny-test-setup.sh" <<'IN_VM'
set -e
mkdir -p ~/.ssh
echo "$key" >> ~/.ssh/authorized_keys
chmod 700 ~/.ssh
chmod 600 ~/.ssh/authorized_keys
rm ~/bunny-test-setup.sh
doas sh -s "$(id -un)" <<'AS_ROOT'
set -e
echo "permit nopass $1" >> /etc/doas.conf
# Tests run with no window, so the boot menu must never wait for a key.
if [ -f /etc/default/grub ]; then
    sed -i -e '/^#\{0,1\}GRUB_TIMEOUT=/d' -e '/^#\{0,1\}GRUB_TIMEOUT_STYLE=/d' /etc/default/grub
    printf 'GRUB_TIMEOUT=2\nGRUB_TIMEOUT_STYLE=menu\n' >> /etc/default/grub
    grub-mkconfig -o /boot/grub/grub.cfg >/dev/null 2>&1
fi
AS_ROOT
IN_VM
    say "→ Copying the test key into the VM (type the VM user's password)"
    "$vm" put "$work/bunny-test-setup.sh" || die "couldn't copy the key in."
    say "→ Trusting that key, letting the VM user use doas without a password,"
    say "  and making its boot menu go on by itself after 2 seconds, in this"
    say "  snapshot only (type the VM user's password for SSH, then for doas)"
    INTERACTIVE=1 "$vm" exec 'sh ~/bunny-test-setup.sh' \
        || die "couldn't set it up in the VM; nothing was saved."
    "$vm" exec 'doas -n true' >/dev/null 2>&1 || die "doas still asks for a password in the VM; nothing was saved."
    "$vm" stop >/dev/null 2>&1
    "$vm" snap "$snapshot" >/dev/null || die "couldn't save the snapshot."
    say "✓ Saved the $snapshot snapshot. tools/test-prs.sh can run now."
}

# PR number → "branch<TAB>title<TAB>commit", from GitHub. Nothing for a PR
# from a fork.
pr_info() {
    curl -fsS "$api/pulls/$1" | python3 -c '
import json, sys
p = json.load(sys.stdin)
if (p["head"]["repo"] or {}).get("full_name") == p["base"]["repo"]["full_name"]:
    title = " ".join(p["title"].split())
    print(p["head"]["ref"] + "\t" + title + "\t" + p["head"]["sha"])'
}

open_prs() {
    curl -fsS "$api/pulls?state=open&per_page=100" | python3 -c '
import json, sys
for p in json.load(sys.stdin):
    same = (p["head"]["repo"] or {}).get("full_name") == p["base"]["repo"]["full_name"]
    if same and p["head"]["ref"].startswith("daily/"):
        print(p["number"])' | sort -n
}

# Runs one test file in the VM and adds its lines to $out_file.
run_test() {
    "$vm" exec "BUNNY=\$HOME/bunny sh \$HOME/$1.sh" >>"$out_file" 2>&1
}

test_one() {
    pr="$1"
    if [ -f "$work/pr-$pr.err" ]; then
        title=$(sed -n 1p "$work/pr-$pr.err")
        result=$(sed -n 2p "$work/pr-$pr.err")
        return 0
    fi
    info=$(cat "$work/pr-$pr.info")
    branch=$(printf '%s' "$info" | cut -f1)
    title=$(printf '%s' "$info" | cut -f2)
    ref="refs/bunny-test/$pr"
    name=${branch#daily/}
    build_name="$pr"
    if is_main_test "$pr"; then
        name=${pr#main-}
        build_name=main
    fi
    out_file="$results/$pr.txt"
    : >"$out_file"
    say ""
    if is_main_test "$pr"; then say "── $title"; else say "── #$pr $title ($branch)"; fi

    # The PR's own test, straight from its commit.
    own_test="$lane_dir/$name.sh"
    git -C "$here" show "$ref:tests/vm/$name.sh" >"$own_test" 2>/dev/null || { rm -f "$own_test"; own_test=""; }
    if is_main_test "$pr" && [ -z "$own_test" ]; then
        say "  ✗ main has no tests/vm/$name.sh"
        result="✗ not run: main has no tests/vm/$name.sh (check the name: tools/test-prs.sh --main --list)"
        return 0
    fi

    if [ -n "$builds" ]; then
        bin="$builds/bunny-$build_name/bunny"
        if [ ! -f "$bin" ]; then
            say "  ✗ it didn't build (see the workflow's build step for $build_name)"
            result="✗ didn't build (the workflow's build step for $build_name says why)"; return 0
        fi
        chmod +x "$bin"
    else
        bin="$lane_target/release/bunny"
        commit=$(git -C "$here" rev-parse "$ref")
        # A --main run builds main once per lane, not once per test.
        if [ "$(cat "$lane_dir/built" 2>/dev/null)" = "$commit" ] && [ -x "$bin" ]; then
            say "  → bunny is already built from $(printf '%s' "$commit" | cut -c1-7)"
        else
            say "  → building bunny"
            rm -f "$lane_dir/built"
            rm -rf "$lane_dir/src" && mkdir -p "$lane_dir/src"
            if ! { git -C "$here" archive "$ref" | tar -x -C "$lane_dir/src"; } \
                || ! (cd "$lane_dir/src" && CARGO_TARGET_DIR="$lane_target" cargo build -q --release -p bunny) >>"$out_file" 2>&1; then
                say "  ✗ it didn't build (see $out_file)"
                result="✗ didn't build"; return 0
            fi
            printf '%s\n' "$commit" >"$lane_dir/built"
        fi
    fi
    say "  → fresh VM"
    # A test that starts with "# needs: spare-disk" gets a fresh, empty 40 GB
    # second disk (/dev/vdb in the VM), for real installs.
    rm -f "${VM_DIR:-$vm_dir}/home.qcow2"
    if [ -n "$own_test" ] && grep -q '^# needs: spare-disk' "$own_test"; then
        export HOME_DISK=40G
    else
        unset HOME_DISK
    fi
    start_vm "$snapshot" || { say "  ✗ the VM didn't start"; result="VM didn't start"; return 0; }
    # The helpers and smoke test come from this checkout, so PRs made before
    # they existed are tested the same way.
    "$vm" put "$bin" "$here/tests/vm/lib.sh" "$here/tests/vm/smoke.sh" >/dev/null \
        || { result="couldn't copy files into the VM"; return 0; }
    [ -n "$own_test" ] && "$vm" put "$own_test" >/dev/null
    # Installs made in this test keep the bunny being tested, instead of
    # swapping in the last released bunny at their first switch (only the
    # test VM has this file; bunny-package.sh removes it to test the swap).
    "$vm" exec 'doas touch /etc/bunny-test-build' >/dev/null 2>&1
    # Files from the same commit that the test names on a "# needs: file
    # <path>" line (a Guide page whose commands it runs, say) go into the
    # VM's home folder under their own name. Paths inside the repository only.
    if [ -n "$own_test" ]; then
        sed -n 's/^# needs: file //p' "$own_test" | while read -r path; do
            case "$path" in /*|*..*|"") continue ;; esac
            extra="$lane_dir/$(basename "$path")"
            git -C "$here" show "$ref:$path" >"$extra" 2>/dev/null && "$vm" put "$extra" >/dev/null </dev/null
        done
    fi
    say "  → smoke test"
    run_test smoke
    if [ -n "$own_test" ]; then
        say "  → its own test ($name.sh)"
        echo "" >>"$out_file"
        run_test "$name"
    fi
    # A real install's test can ask for the installed system to be started:
    # it leaves ~/boot-check.sh (checks to run there, printing PASS/FAIL).
    boot_check=""
    if [ -n "$own_test" ] && grep -q '^# needs: spare-disk' "$own_test" \
        && "$vm" exec 'test -s ~/boot-check.sh' >/dev/null 2>&1; then
        boot_check="$lane_dir/boot-check.sh"
        "$vm" exec 'cat ~/boot-check.sh' >"$boot_check" 2>/dev/null || boot_check=""
    fi
    "$vm" stop >/dev/null 2>&1
    [ -n "$boot_check" ] && boot_installed "$boot_check"

    passes=$(grep -c '^PASS' "$out_file")
    fails=$(grep -c '^FAIL' "$out_file")
    looks=$(grep -c '^LOOK' "$out_file")
    if [ "$fails" -gt 0 ]; then result="✗ $fails failed, $passes passed"
    else result="✓ $passes passed"; fi
    [ -z "$own_test" ] && result="$result (smoke test only: this PR has no test of its own yet; use its manual steps)"
    [ "$looks" -gt 0 ] && result="$result, $looks to look at"
    say "  $result"
}

case "${1:-}" in
    --setup) setup; exit ;;
esac

has_snapshot "$snapshot" || die "Run tools/test-prs.sh --setup first (once)."

if [ $# -gt 0 ]; then prs="$*"; else prs=$(open_prs) || die "couldn't list the open PRs from GitHub."; fi
[ -n "$prs" ] || { say "No open daily PRs."; exit 0; }

{
    echo "# Bunny test report, $(date '+%B %-d, %Y %H:%M')"
    echo
} >"$report"

jobs="${JOBS:-1}"
case "$jobs" in ''|*[!0-9]*|0) die "JOBS should be a number, like 3." ;; esac
git -C "$here" for-each-ref --format='%(refname)' refs/bunny-test/ | while read -r old; do
    git -C "$here" update-ref -d "$old"
done
for pr in $prs; do prepare "$pr"; done

# One PR: its test, and its part of the report in $results/<number>.md.
run_one() {
    result="not run"
    title=""
    out_file=/dev/null
    test_one "$1"
    if is_main_test "$1"; then heading="$title"; else heading="#$1 $title"; fi
    {
        echo "## $heading"
        echo
        echo "$result"
        echo
        grep -E '^(FAIL|LOOK)|^      ' "$out_file" 2>/dev/null | sed 's/^/    /'
        echo
    } >"$results/$1.md"
}

if [ "$jobs" -le 1 ]; then
    lane_dir="$work/lane-1"
    lane_target="$work/target"
    mkdir -p "$lane_dir"
    for pr in $prs; do run_one "$pr"; done
else
    base="$work/base.qcow2"
    say "→ $jobs VMs side by side: preparing their shared starting point"
    rm -f "$base"
    qemu-img convert -O qcow2 -l "snapshot.name=$snapshot" "$vm_dir/disk.qcow2" "$base" \
        || die "Couldn't copy the $snapshot snapshot to $base."
    port0="${PORT:-2222}"
    name0="${VM_NAME:-bunnyos-test}"
    exec 3>&1
    lane=1
    while [ "$lane" -le "$jobs" ]; do
        # Every jobs-th PR, starting with this lane's first.
        lane_prs=$(printf '%s\n' $prs | awk -v n="$jobs" -v l="$lane" '(NR - 1) % n == l - 1')
        (
            lane_dir="$work/lane-$lane"
            lane_target="$work/target-$lane"
            mkdir -p "$lane_dir"
            export VM_DIR="$lane_dir/vm" VM_NAME="$name0-$lane" PORT=$((port0 + 10 + lane))
            exec >"$results/lane-$lane.log" 2>&1
            for pr in $lane_prs; do
                run_one "$pr"
                printf '  %s: %s\n' "$heading" "$result" >&3
            done
            "$vm" stop >/dev/null 2>&1
            rm -rf "$VM_DIR"
        ) &
        say "  lane $lane: $(printf '%s ' $lane_prs)"
        lane=$((lane + 1))
    done
    wait
    exec 3>&-
    rm -f "$base"
fi

for pr in $prs; do cat "$results/$pr.md" >>"$report"; done
git -C "$here" for-each-ref --format='%(refname)' refs/bunny-test/ | while read -r old; do
    git -C "$here" update-ref -d "$old"
done
say ""
say "✓ Done. The report is in $report"
