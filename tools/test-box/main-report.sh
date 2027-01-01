#!/bin/sh
# Prints the comment the VM test of main leaves on its issue ("Automated VM
# tests of main"), from the files `tools/test-prs.sh --main` wrote with
# TEST_OUT=<folder>:
#
#   tools/test-box/main-report.sh <folder> [link to the run]
#
# What failed comes first, each with the end of what its test printed; then
# the tests that have no result (tests.txt says what the run was meant to
# test); then the things to look at; then every test's result. GitHub
# comments hold up to 65536 characters, so each failed test's output is cut
# to fit.
set -eu
dir="$1"
run="${2:-}"

count=0 failed=0 looks=0 sha=""
for md in "$dir"/main-*.md; do
    [ -f "$md" ] || continue
    count=$((count + 1))
    name=$(basename "$md" .md)
    [ -n "$sha" ] || sha=$(cat "$dir/$name.sha" 2>/dev/null || true)
    sed -n 3p "$md" | grep -q '^✗' && failed=$((failed + 1))
    looks=$((looks + $(grep -c '^    LOOK' "$md" || true)))
done

# A run that ran out of time leaves tests without a result.
untested=""
for name in $(cat "$dir/tests.txt" 2>/dev/null || true); do
    [ -f "$dir/$name.md" ] || untested="$untested $name"
done
missing=$(printf '%s' "$untested" | wc -w)

echo "<!-- bunny-main-test -->"
printf '**Automated VM tests of main** on the test machine'
[ -n "$sha" ] && printf ', commit %s' "$(printf '%s' "$sha" | cut -c1-7)"
printf ', %s UTC' "$(date -u '+%B %-d, %H:%M')"
[ -n "$run" ] && printf ' ([the run](%s))' "$run"
printf '\n\n'

if [ "$count" -eq 0 ]; then
    echo "✗ No test ran: the run left no results. Its log on GitHub says why."
    exit 0
fi
if [ "$failed" -gt 0 ]; then
    printf '✗ %s of %s tests failed' "$failed" "$count"
elif [ "$missing" -gt 0 ]; then
    printf '⚠ %s tests passed' "$count"
else
    printf '✓ All %s tests passed' "$count"
fi
[ "$missing" -gt 0 ] && printf ', %s not tested' "$missing"
[ "$looks" -gt 0 ] && printf ' (%s things to look at)' "$looks"
printf '\n'

# The heading of a result file is "## main: <test>"; the result is line 3.
test_name() { sed -n '1s/^## main: //p' "$1"; }

if [ "$failed" -gt 0 ]; then
    # About 40,000 characters for all the failed tests' output together.
    each=$((40000 / failed))
    [ "$each" -gt 8000 ] && each=8000
    echo
    echo "### What failed"
    for md in "$dir"/main-*.md; do
        sed -n 3p "$md" | grep -q '^✗' || continue
        name=$(basename "$md" .md)
        echo
        printf '**%s**: %s\n' "$(test_name "$md")" "$(sed -n 3p "$md" | sed 's/^✗ //')"
        echo
        # Its FAIL lines and why (already indented, so they show as code).
        grep -E '^    (FAIL|      )' "$md" || true
        if [ -s "$dir/$name.txt" ]; then
            echo
            echo "<details><summary>The end of what it printed</summary>"
            echo
            echo '```'
            tail -c "$each" "$dir/$name.txt"
            echo '```'
            echo
            echo "</details>"
        fi
    done
fi

if [ "$missing" -gt 0 ]; then
    echo
    echo "### Not tested"
    echo
    echo "The run stopped before these had a result, most likely because its time ran out. Nothing is known about them:"
    echo
    for name in $untested; do
        # A test that was cut off has printed something already.
        half=""
        [ -s "$dir/$name.txt" ] && half=" (started, not finished)"
        printf -- '- %s%s\n' "${name#main-}" "$half"
    done
fi

if [ "$looks" -gt 0 ]; then
    # Folded: most are from older tests, the same every night.
    echo
    echo "<details><summary>To look at ($looks, mostly the same every night)</summary>"
    echo
    for md in "$dir"/main-*.md; do
        grep '^    LOOK' "$md" | sed "s/^    LOOK  /- $(test_name "$md" | sed 's/[\/&]/\\&/g'): /" || true
    done
    echo
    echo "</details>"
fi

echo
echo "<details><summary>Every test's result</summary>"
echo
for md in "$dir"/main-*.md; do
    printf -- '- %s: %s\n' "$(test_name "$md")" "$(sed -n 3p "$md")"
done
echo
echo "</details>"
echo
echo "Each test ran in a fresh VM, on one build of main, after the smoke test."
echo "A FAIL here gets fixed before new work (CLAUDE.md, \"Daily work sessions\")."
