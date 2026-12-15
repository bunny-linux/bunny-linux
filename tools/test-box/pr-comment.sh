#!/bin/sh
# Prints the comment the nightly VM test leaves on a PR, from the files
# tools/test-prs.sh wrote with TEST_OUT=<folder>:
#
#   tools/test-box/pr-comment.sh <folder> <PR number> [link to the run]
#
# The first line marks it, so the next run updates the same comment instead
# of adding another.
set -eu
dir="$1"
pr="$2"
run="${3:-}"

sha=$(cat "$dir/$pr.sha" 2>/dev/null || true)
echo "<!-- bunny-vm-test -->"
printf '**Automated VM test** on the test machine'
[ -n "$sha" ] && printf ', commit %s' "$(printf '%s' "$sha" | cut -c1-7)"
printf ', %s UTC' "$(date -u '+%B %-d, %H:%M')"
[ -n "$run" ] && printf ' ([the run](%s))' "$run"
printf '\n\n'
# The result line and any FAIL/LOOK lines, without the "## #n title" heading.
sed '1{/^## /d;}' "$dir/$pr.md" | sed '/./,$!d'
if [ -s "$dir/$pr.txt" ]; then
    echo
    echo "<details><summary>Everything the test printed</summary>"
    echo
    echo '```'
    # GitHub comments hold up to 65536 characters; keep the end.
    tail -c 50000 "$dir/$pr.txt"
    echo '```'
    echo
    echo "</details>"
fi
echo
echo "This comment is updated each time the PR is tested (every night, and after"
echo "each push to its branch). Things a script can't judge are marked LOOK."
