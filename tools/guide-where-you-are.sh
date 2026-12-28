#!/bin/sh
# The Guide's "where you are" rule (CLAUDE.md, "Every page starts with where
# you are"): every page in Start here, Your desktop, Everyday tasks and
# Computer Hardware opens,
# right under its title, with one italic line that starts "*For" and says
# who the page is for, what comes before it ("Before this:") and what comes
# after it ("After this:").
#
#   tools/guide-where-you-are.sh [guide src folder]
#
# Prints each page that breaks the rule and exits 1, or exits 0.
set -eu
src=${1:-docs/guide/src}
bad=0
for page in "$src"/start/*.md "$src"/desktops/*.md "$src"/tasks/*.md "$src"/hardware/*.md; do
	[ -e "$page" ] || continue
	# The paragraph right after the "# Title" line, joined into one line.
	para=$(awk '
		NR == 1 { next }
		!started && NF == 0 { next }
		NF == 0 { exit }
		{ started = 1; printf "%s ", $0 }
	' "$page")
	case $para in
	"*For "*"Before this"*"After this"*"* ") ;;
	*)
		echo "$page: needs a \"where you are\" line under its title:"
		echo "  *For <who>. Before this: <page>. After this: <page>.*"
		bad=1
		;;
	esac
done
if [ "$bad" = 0 ]; then
	echo "Every page in Start here, Your desktop, Everyday tasks and Computer Hardware says where you are."
fi
exit "$bad"
