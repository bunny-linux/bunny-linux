#!/bin/sh
# Runs the automated VM test of each open pull request, one after another,
# and writes one report, so a pile of PRs can be checked in one sitting.
#
#   tools/test-prs.sh --setup     once: prepare the test VM (asks the VM
#                                 user's password twice, then never again)
#   tools/test-prs.sh             every open daily PR that has a test
#   tools/test-prs.sh 335 337     just these PRs
#   tools/test-prs.sh main        the main branch (the smoke test only)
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
export HEADLESS=1

say() { printf '%s\n' "$*"; }
die() { say "✗ $*"; exit 1; }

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
    "$vm" restore "$1" >/dev/null || return 1
    "$vm" run >"$work/vm.log" 2>&1 &
    "$vm" wait-ssh 300
}

# Once: a snapshot of the fresh install where the VM's user can use doas
# without a password and log in with a key, so tests never stop to ask.
setup() {
    has_snapshot clean-install || die "The VM has no clean-install snapshot yet. Install the test VM first (see tools/bunny-vm.sh)."
    [ -f "$vm_dir/test-key" ] || ssh-keygen -q -t ed25519 -N '' -C bunny-vm-test -f "$vm_dir/test-key" \
        || die "couldn't make an SSH key for the VM."
    say "→ Starting the VM from clean-install (no window)"
    "$vm" stop >/dev/null 2>&1
    "$vm" restore clean-install >/dev/null || die "couldn't restore clean-install."
    "$vm" run >"$work/vm.log" 2>&1 &
    # wait-ssh can't log in yet (no key), so wait for the port instead.
    i=0
    until ssh-keyscan -p "$("$vm" port)" localhost >/dev/null 2>&1; do
        i=$((i + 3)); [ "$i" -lt 300 ] || die "The VM didn't start SSH within 5 minutes."
        sleep 3
    done
    sleep 5
    say "→ Copying the test key into the VM (type the VM user's password)"
    "$vm" put "$vm_dir/test-key.pub" || die "couldn't copy the key in."
    say "→ Trusting that key and letting the VM user use doas without a"
    say "  password, in this snapshot only (type the VM user's password for SSH,"
    say "  then for doas)"
    INTERACTIVE=1 "$vm" exec 'mkdir -p ~/.ssh && cat ~/test-key.pub >> ~/.ssh/authorized_keys && chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys && rm ~/test-key.pub && u=$(id -un) && doas sh -c "echo permit nopass $u >> /etc/doas.conf"' \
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
    sha=""
    if [ "$pr" = main ]; then
        branch=main; title="main branch"
    else
        if [ -n "$builds" ] && [ -f "$builds/bunny-$pr/info" ]; then
            info=$(head -n 1 "$builds/bunny-$pr/info")
        else
            info=$(pr_info "$pr") || { title="(couldn't read it from GitHub)"; result="✗ couldn't read #$pr from GitHub"; return 0; }
        fi
        [ -n "$info" ] || { title="(from a fork)"; result="not tested: PRs from forks are never tested on the test machine"; return 0; }
        branch=$(printf '%s' "$info" | cut -f1)
        title=$(printf '%s' "$info" | cut -f2)
        sha=$(printf '%s' "$info" | cut -f3)
    fi
    name=${branch#daily/}
    out_file="$results/$pr.txt"
    : >"$out_file"
    say ""
    say "── #$pr $title ($branch)"

    # The exact commit that was built, when it's known. A checkout made by
    # GitHub Actions is shallow, so it only fetches that one commit.
    depth=""
    [ "$(git -C "$here" rev-parse --is-shallow-repository)" = true ] && depth="--depth=1"
    # shellcheck disable=SC2086 # $depth is empty or one word
    git -C "$here" fetch -q $depth origin "${sha:-$branch}" || { say "  ✗ couldn't fetch $branch"; result="✗ couldn't fetch $branch"; return 0; }
    git -C "$here" rev-parse FETCH_HEAD >"$results/$pr.sha"
    rm -rf "$work/src"
    git -C "$here" worktree prune
    git -C "$here" worktree add -q --force --detach "$work/src" FETCH_HEAD || return 1
    own_test="$work/src/tests/vm/$name.sh"
    [ -f "$own_test" ] || own_test=""

    if [ -n "$builds" ]; then
        bin="$builds/bunny-$pr/bunny"
        if [ ! -f "$bin" ]; then
            say "  ✗ it didn't build (see the workflow's build step for #$pr)"
            result="✗ didn't build (the workflow's build step for #$pr says why)"; return 0
        fi
        chmod +x "$bin"
    else
        bin="$work/target/release/bunny"
        say "  → building bunny"
        if ! (cd "$work/src" && CARGO_TARGET_DIR="$work/target" cargo build -q --release -p bunny) >>"$out_file" 2>&1; then
            say "  ✗ it didn't build (see $out_file)"
            result="✗ didn't build"; return 0
        fi
    fi
    say "  → fresh VM"
    start_vm "$snapshot" || { say "  ✗ the VM didn't start"; result="VM didn't start"; return 0; }
    # The helpers and smoke test come from this checkout, so PRs made before
    # they existed are tested the same way.
    "$vm" put "$bin" "$here/tests/vm/lib.sh" "$here/tests/vm/smoke.sh" >/dev/null \
        || { result="couldn't copy files into the VM"; return 0; }
    [ -n "$own_test" ] && "$vm" put "$own_test" >/dev/null
    say "  → smoke test"
    run_test smoke
    if [ -n "$own_test" ]; then
        say "  → its own test ($name.sh)"
        echo "" >>"$out_file"
        run_test "$name"
    fi
    "$vm" stop >/dev/null 2>&1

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
    -h|--help) sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit ;;
esac

has_snapshot "$snapshot" || die "Run tools/test-prs.sh --setup first (once)."

if [ $# -gt 0 ]; then prs="$*"; else prs=$(open_prs) || die "couldn't list the open PRs from GitHub."; fi
[ -n "$prs" ] || { say "No open daily PRs."; exit 0; }

{
    echo "# Bunny test report, $(date '+%B %-d, %Y %H:%M')"
    echo
} >"$report"

for pr in $prs; do
    result="not run"
    title=""
    out_file=/dev/null
    rm -f "$results/$pr.sha"
    test_one "$pr"
    {
        echo "## #$pr $title"
        echo
        echo "$result"
        echo
        grep -E '^(FAIL|LOOK)|^      ' "$out_file" 2>/dev/null | sed 's/^/    /'
        echo
    } >"$results/$pr.md"
    cat "$results/$pr.md" >>"$report"
done
git -C "$here" worktree remove --force "$work/src" 2>/dev/null

say ""
say "✓ Done. The report is in $report"
