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

set -u

here=$(cd "$(dirname "$0")/.." && pwd)
vm="$here/tools/bunny-vm.sh"
work="$HOME/.cache/bunny-test-prs"
report="$HOME/bunny-test-report.md"
api="https://api.github.com/repos/bunny-linux/bunny-linux"
vm_dir="${VM_DIR:-$HOME/bunny-vm}"
snapshot="clean-install-auto"
export HEADLESS=1

say() { printf '%s\n' "$*"; }
die() { say "✗ $*"; exit 1; }

for tool in git cargo curl python3 qemu-img ssh; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool isn't installed, and this needs it."
done
[ -x "$vm" ] || die "tools/bunny-vm.sh isn't here; run this from the bunny repository."
mkdir -p "$work"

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

# PR number → "branch<TAB>title", from GitHub.
pr_info() {
    curl -fsS "$api/pulls/$1" | python3 -c '
import json, sys
p = json.load(sys.stdin)
print(p["head"]["ref"] + "\t" + p["title"] + "\t" + p["state"])'
}

open_prs() {
    curl -fsS "$api/pulls?state=open&per_page=50" | python3 -c '
import json, sys
for p in json.load(sys.stdin):
    if p["head"]["ref"].startswith("daily/"):
        print(p["number"])' | sort -n
}

# Runs one test file in the VM and adds its lines to $out_file.
run_test() {
    name="$1"
    "$vm" exec "BUNNY=\$HOME/bunny sh \$HOME/$name.sh" >>"$out_file" 2>&1
}

test_one() {
    pr="$1"
    if [ "$pr" = main ]; then
        branch=main; title="main branch"
    else
        info=$(pr_info "$pr") || { say "✗ #$pr: couldn't read it from GitHub."; return 1; }
        branch=$(printf '%s' "$info" | cut -f1)
        title=$(printf '%s' "$info" | cut -f2)
    fi
    name=${branch#daily/}
    out_file="$work/$pr.txt"
    : >"$out_file"
    say ""
    say "── #$pr $title ($branch)"

    git -C "$here" fetch -q origin "$branch" || { say "  ✗ couldn't fetch $branch"; return 1; }
    rm -rf "$work/src"
    git -C "$here" worktree prune
    git -C "$here" worktree add -q --force --detach "$work/src" FETCH_HEAD || return 1
    own_test="$work/src/tests/vm/$name.sh"
    [ -f "$own_test" ] || own_test=""

    say "  → building bunny"
    if ! (cd "$work/src" && CARGO_TARGET_DIR="$work/target" cargo build -q --release -p bunny) >>"$out_file" 2>&1; then
        say "  ✗ it didn't build (see $out_file)"
        result="didn't build"; return 0
    fi
    say "  → fresh VM"
    start_vm "$snapshot" || { say "  ✗ the VM didn't start"; result="VM didn't start"; return 0; }
    # The helpers and smoke test come from this checkout, so PRs made before
    # they existed are tested the same way.
    "$vm" put "$work/target/release/bunny" "$here/tests/vm/lib.sh" "$here/tests/vm/smoke.sh" >/dev/null \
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
    test_one "$pr"
    {
        echo "## #$pr $title"
        echo
        echo "$result"
        echo
        grep -E '^(FAIL|LOOK)|^      ' "$out_file" 2>/dev/null | sed 's/^/    /'
        echo
    } >>"$report"
done
git -C "$here" worktree remove --force "$work/src" 2>/dev/null

say ""
say "✓ Done. The report is in $report"
