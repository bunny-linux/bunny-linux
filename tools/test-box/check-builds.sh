#!/bin/sh
# Did the bunny built on GitHub arrive on the test machine whole?
#
#   tools/test-box/check-builds.sh <builds folder> <name>...
#   tools/test-box/check-builds.sh builds 547 551      (bunny-547, bunny-551)
#   tools/test-box/check-builds.sh builds main         (bunny-main)
#
# Each build comes with SHA256SUMS, written where it was built. On December
# 24 four of five downloads stopped halfway, the download step still said
# "success", and the tests ran the half files: every bunny command crashed
# ("Segmentation fault"), which looked like a bug in bunny.
#
# Says which builds aren't whole and ends with 1 if there are any.
set -u

folder="$1"
shift
bad=0
for name in "$@"; do
    build="$folder/bunny-$name"
    if [ ! -d "$build" ]; then
        echo "✗ bunny-$name isn't here: its build failed, or the download stopped before it."
        bad=1
    elif [ ! -s "$build/SHA256SUMS" ]; then
        echo "✗ bunny-$name came without its checksums, so the download stopped halfway."
        bad=1
    elif ! (cd "$build" && sha256sum --check --quiet SHA256SUMS) >/dev/null 2>&1; then
        echo "✗ bunny-$name isn't the file that was built: the download stopped halfway or was damaged."
        bad=1
    fi
done
[ "$bad" = 0 ] && echo "✓ Every build arrived whole: $*"
exit "$bad"
