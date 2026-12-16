#!/usr/bin/env bash
# The review gate for the risky parts of bunny (docs/ROOT-PATHS.md, "Review
# gates"). Given the files a pull request changes, it says which hotspots
# (tools/root-paths.list) it touches and, if any, checks that the PR has:
#   - the label `root-path`,
#   - for code hotspots, a VM test (tests/vm/<branch without daily/>.sh)
#     with a "# failure case:" line: it tests what happens when it goes
#     wrong, not only the happy path,
#   - the reviewer checklist from docs/ROOT-PATHS.md, every item ticked.
#
#   tools/root-path-check.sh --changed FILE --body FILE --labels "a,b" --branch NAME
#   tools/root-path-check.sh --touched --changed FILE   # just list the hotspots touched
#   tools/root-path-check.sh --checklist                # the checklist to paste into a PR
#   tools/root-path-check.sh --self-test
#
# --changed is a file with one changed path per line (`git diff --name-only`).
# --repo DIR (default: this checkout) is where tests/vm/ is looked for.
# Exit status: 0 fine, 1 something's missing, 2 wrong usage.
set -u

here=$(cd "$(dirname "$0")/.." && pwd)
list="$here/tools/root-paths.list"
repo="$here"
changed=""
body=""
labels=""
branch=""
mode=check

# The checklist. Each label must appear ticked in the PR's
# "Root-path checklist" section, as `- [x] **<label>:** <your answer>`.
# docs/ROOT-PATHS.md shows the same items (--self-test checks it does).
checklist_labels=(
    "Runner and --root"
    "Preview"
    "Failure case"
    "Outside the snapshot"
    "Outside input"
    "This map"
)
checklist_texts=(
    "every external command goes through the Runner, and every write stays inside --root."
    "the change is shown before anything destructive happens, and answering no changes nothing."
    "what happens when it stops halfway (a tool fails, the disk is full, Ctrl+C), and the test that shows it."
    "anything written outside the btrfs snapshot (/boot, the EFI partition, a disk, firmware) has its own backup and put-back."
    "paths and names that come from outside bunny (the config, a network name, a disk name) are checked before root uses them."
    "docs/ROOT-PATHS.md still describes this code, or this PR updates it."
)

usage() {
    sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
}

# Prints "<kind> <pattern>" for every line of the list.
patterns() {
    sed -e 's/#.*//' "$list" | awk 'NF >= 2 { print $1, $2 }'
}

# Prints "<kind> <file>" for each changed file that's a hotspot.
touched() {
    local f kind pat
    while IFS= read -r f; do
        [ -n "$f" ] || continue
        while read -r kind pat; do
            # shellcheck disable=SC2053 # the pattern is a glob on purpose
            if [[ $f == $pat ]]; then
                printf '%s %s\n' "$kind" "$f"
                break
            fi
        done < <(patterns)
    done <"$1"
}

# The lines of the PR body's "Root-path checklist" section.
checklist_section() {
    awk '
        /^#+[ \t]*Root-path checklist/ { inside = 1; next }
        inside && /^#/ { inside = 0 }
        inside { print }
    ' "$1" | tr -d '\r'
}

print_checklist() {
    local i
    echo "## Root-path checklist"
    echo ""
    for i in "${!checklist_labels[@]}"; do
        echo "- [ ] **${checklist_labels[$i]}:** ${checklist_texts[$i]}"
    done
}

check() {
    local hits code_hits problems=0 name test section i label
    hits=$(touched "$changed")
    if [ -z "$hits" ]; then
        echo "✓ This pull request doesn't touch any of the hotspots in tools/root-paths.list."
        return 0
    fi
    echo "This pull request touches the risky parts of bunny (docs/ROOT-PATHS.md):"
    printf '%s\n' "$hits" | sed 's/^code /  • /; s/^ci /  • (runs on GitHub) /'
    echo ""
    code_hits=$(printf '%s\n' "$hits" | grep -c '^code ' || true)

    case ",$labels," in
        *,root-path,*) echo "✓ It has the label root-path." ;;
        *)
            echo "✗ It needs the label root-path, so the morning review reads it line by line."
            problems=$((problems + 1))
            ;;
    esac

    if [ "$code_hits" -gt 0 ]; then
        name=${branch#daily/}
        test="tests/vm/$name.sh"
        if [ -z "$branch" ]; then
            echo "✗ The branch name wasn't given, so its VM test can't be found."
            problems=$((problems + 1))
        elif [ ! -f "$repo/$test" ]; then
            echo "✗ It needs a VM test, $test, that tests the failure case (see docs/VM-TESTS.md)."
            problems=$((problems + 1))
        elif ! grep -Eq '^#[ \t]*failure case:[ \t]*[^ \t]' "$repo/$test"; then
            echo "✗ $test needs a line \"# failure case: <what it breaks on purpose>\","
            echo "  and checks for it: what happens when this goes wrong, not only when it works."
            problems=$((problems + 1))
        else
            echo "✓ $test tests a failure case: $(grep -Em1 '^#[ \t]*failure case:' "$repo/$test" | sed 's/^#[ \t]*failure case:[ \t]*//')"
        fi
    else
        echo "✓ Only files that run on GitHub: no VM test needed; the checklist's \"Failure case\" says how it was shown."
    fi

    section=$(checklist_section "$body")
    if [ -z "$section" ]; then
        echo "✗ The description needs the reviewer checklist, under a heading \"Root-path checklist\"."
        echo "  Copy it from docs/ROOT-PATHS.md (or run tools/root-path-check.sh --checklist), tick each item"
        echo "  and answer it in a few words."
        problems=$((problems + 1))
    else
        for i in "${!checklist_labels[@]}"; do
            label=${checklist_labels[$i]}
            if printf '%s\n' "$section" | grep -Fq -- "- [x] **$label:**" ||
                printf '%s\n' "$section" | grep -Fq -- "- [X] **$label:**"; then
                :
            elif printf '%s\n' "$section" | grep -Fq -- "**$label:**"; then
                echo "✗ The checklist's \"$label\" isn't ticked yet: answer it, then tick it."
                problems=$((problems + 1))
            else
                echo "✗ The checklist is missing \"$label\"."
                problems=$((problems + 1))
            fi
        done
        [ "$problems" -eq 0 ] && echo "✓ The reviewer checklist is there and every item is answered."
    fi

    echo ""
    if [ "$problems" -gt 0 ]; then
        echo "Not ready for review yet: $problems thing(s) above. This is about the PR's description,"
        echo "label and test, not the code itself; fix them and this check runs again."
        return 1
    fi
    echo "✓ Ready for a line-by-line review."
    return 0
}

self_test() {
    local tmp fails=0 out status kind pat
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' RETURN
    mkdir -p "$tmp/tests/vm"
    good_body="$tmp/good.md"
    {
        echo "What it does."
        echo ""
        print_checklist | sed 's/- \[ \]/- [x]/'
        echo ""
        echo "## How to test in the VM"
        echo "- [ ] not part of the checklist"
    } >"$good_body"
    printf '#!/bin/sh\n# failure case: the disk is full halfway\n' >"$tmp/tests/vm/safe.sh"
    printf '#!/bin/sh\n# only the happy path\n' >"$tmp/tests/vm/happy.sh"
    echo "README.md" >"$tmp/none"
    printf 'README.md\ncrates/bunny/src/rollback.rs\n' >"$tmp/code"
    echo "crates/bunny/src/boot/limine.rs" >"$tmp/nested"
    echo ".github/workflows/release.yml" >"$tmp/ci"

    # expect <name> <want status> <text the output must contain> -- args…
    expect() {
        local name=$1 want=$2 text=$3
        shift 4
        out=$("$0" --list "$list" --repo "$tmp" "$@" 2>&1)
        status=$?
        if [ "$status" -ne "$want" ] || ! printf '%s' "$out" | grep -Fq -- "$text"; then
            echo "FAIL $name (status $status, wanted $want; looked for \"$text\")"
            printf '%s\n' "$out" | sed 's/^/     /'
            fails=$((fails + 1))
        else
            echo "ok   $name"
        fi
    }

    expect "no hotspot touched" 0 "doesn't touch any" -- \
        --changed "$tmp/none" --body /dev/null --labels "" --branch daily/x
    expect "everything there" 0 "Ready for a line-by-line review" -- \
        --changed "$tmp/code" --body "$good_body" --labels "guide,root-path" --branch daily/safe
    expect "a folder pattern covers files under it" 0 "crates/bunny/src/boot/limine.rs" -- \
        --changed "$tmp/nested" --body "$good_body" --labels root-path --branch daily/safe
    expect "label missing" 1 "needs the label root-path" -- \
        --changed "$tmp/code" --body "$good_body" --labels "guide" --branch daily/safe
    expect "VM test missing" 1 "tests/vm/nothing.sh" -- \
        --changed "$tmp/code" --body "$good_body" --labels root-path --branch daily/nothing
    expect "VM test without a failure case" 1 "# failure case:" -- \
        --changed "$tmp/code" --body "$good_body" --labels root-path --branch daily/happy
    sed 's/- \[x\] \*\*Preview/- [ ] **Preview/' "$good_body" >"$tmp/unticked.md"
    expect "an item not ticked" 1 "\"Preview\" isn't ticked" -- \
        --changed "$tmp/code" --body "$tmp/unticked.md" --labels root-path --branch daily/safe
    grep -v 'This map' "$good_body" >"$tmp/short.md"
    expect "an item missing" 1 "missing \"This map\"" -- \
        --changed "$tmp/code" --body "$tmp/short.md" --labels root-path --branch daily/safe
    expect "no checklist at all" 1 "needs the reviewer checklist" -- \
        --changed "$tmp/code" --body /dev/null --labels root-path --branch daily/safe
    expect "GitHub-only files need no VM test" 0 "no VM test needed" -- \
        --changed "$tmp/ci" --body "$good_body" --labels root-path --branch daily/none-here
    expect "--touched lists them" 0 "code crates/bunny/src/rollback.rs" -- \
        --touched --changed "$tmp/code"

    # The real list: every pattern still matches a file, and kinds are known.
    local before=$fails
    while read -r kind pat; do
        case "$kind" in
            code | ci) ;;
            *)
                echo "FAIL tools/root-paths.list: unknown kind \"$kind\" (code or ci)"
                fails=$((fails + 1))
                ;;
        esac
        # shellcheck disable=SC2053
        if ! git -C "$here" ls-files | while IFS= read -r f; do [[ $f == $pat ]] && exit 0; done; then
            if [ ! -e "$here/$pat" ]; then
                echo "FAIL tools/root-paths.list: \"$pat\" matches no file (renamed or moved?)"
                fails=$((fails + 1))
            fi
        fi
    done < <(patterns)
    [ "$fails" -eq "$before" ] && echo "ok   every pattern in tools/root-paths.list matches a file"

    # docs/ROOT-PATHS.md shows the same checklist.
    local i
    before=$fails
    for i in "${!checklist_labels[@]}"; do
        if ! grep -Fq -- "**${checklist_labels[$i]}:** ${checklist_texts[$i]}" "$here/docs/ROOT-PATHS.md"; then
            echo "FAIL docs/ROOT-PATHS.md's checklist doesn't have \"${checklist_labels[$i]}\" as this script says it"
            fails=$((fails + 1))
        fi
    done
    [ "$fails" -eq "$before" ] && echo "ok   docs/ROOT-PATHS.md shows the same checklist"

    if [ "$fails" -gt 0 ]; then
        echo "$fails self-test(s) failed."
        return 1
    fi
    echo "All self-tests passed."
}

while [ $# -gt 0 ]; do
    case "$1" in
        --changed) changed=$2; shift 2 ;;
        --body) body=$2; shift 2 ;;
        --labels) labels=$2; shift 2 ;;
        --branch) branch=$2; shift 2 ;;
        --repo) repo=$2; shift 2 ;;
        --list) list=$2; shift 2 ;;
        --touched) mode=touched; shift ;;
        --checklist) mode=checklist; shift ;;
        --self-test) mode=self-test; shift ;;
        -h | --help) usage ;;
        *) echo "Unknown option: $1 (see --help)" >&2; exit 2 ;;
    esac
done

case "$mode" in
    checklist) print_checklist ;;
    self-test) self_test ;;
    touched)
        [ -n "$changed" ] || { echo "--touched needs --changed FILE" >&2; exit 2; }
        touched "$changed"
        ;;
    check)
        [ -n "$changed" ] && [ -n "$body" ] || { echo "Needs --changed FILE and --body FILE (see --help)" >&2; exit 2; }
        labels=$(printf '%s' "$labels" | tr -d ' ')
        check
        ;;
esac
