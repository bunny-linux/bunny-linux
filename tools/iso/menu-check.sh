#!/bin/sh
# Checks the live USB's boot menu (tools/iso/grub.cfg, or the copy that
# tools/build-iso.sh puts in the image) before anyone has to boot it:
#
#   1. GRUB itself can read it (grub-script-check, when GRUB's tools are
#      installed).
#   2. Every entry ends with "}" before the next one starts.
#   3. Every title fits: GRUB cuts titles off at the edge of its menu box,
#      and on an 80-column screen (what many laptops show GRUB at) there's
#      room for about 70 characters; the limit here is 60, to be safe on
#      screens GRUB draws a little narrower.
#   4. No two entries have the same title.
#   5. Every entry that starts Linux finds the USB (root=live:CDLABEL=BUNNY
#      and rd.live.image) and loads the startup image (an initrd line).
#   6. The first entry (the one that starts by itself) starts Linux.
#   7. There's an entry that runs from memory (rd.live.ram=1): the Guide's
#      install page tells people to pick it to free the USB port.
#
#   tools/iso/menu-check.sh [FILE]     # default: tools/iso/grub.cfg
#   tools/iso/menu-check.sh --self-test
#
# Exit status: 0 the menu looks right, 1 something's wrong (each problem
# is printed in plain words), 2 wrong usage or the file can't be read.
set -u

max_title=60
here=$(cd "$(dirname "$0")" && pwd)

check() {
    file="$1"
    if [ ! -r "$file" ]; then
        echo "✗ Can't read the boot menu $file." >&2
        return 2
    fi
    problems=0

    # 1. GRUB's own syntax check (the same parser the USB's GRUB uses).
    gsc=""
    for tool in grub-script-check grub2-script-check; do
        if command -v "$tool" >/dev/null 2>&1; then gsc="$tool"; break; fi
    done
    if [ -n "$gsc" ]; then
        if ! said=$("$gsc" "$file" 2>&1); then
            echo "✗ GRUB can't read the boot menu ($gsc says: ${said:-nothing})."
            problems=$((problems + 1))
        fi
    else
        echo "  (GRUB's tools aren't installed here, so GRUB's own syntax check was skipped.)"
    fi

    # 2 to 7, in one pass over the file.
    report=$(awk -v max="$max_title" '
        function problem(text) { print "✗ " text; bad++ }
        function close_entry() {
            if (!inside) return
            if (linux && !initrd)
                problem("The entry \"" title "\" starts Linux without the startup image (no initrd line).")
            inside = 0
        }
        /^[ \t]*menuentry[ \t]/ {
            if (inside) {
                problem("The entry \"" title "\" has no closing } before the next entry (line " NR ").")
                close_entry()
            }
            line = $0
            if (match(line, /"[^"]*"/)) {
                title = substr(line, RSTART + 1, RLENGTH - 2)
            } else {
                title = "(no title)"
                problem("The entry on line " NR " has no title in double quotes.")
            }
            entries++
            if (length(title) > max)
                problem("The entry \"" title "\" is " length(title) " characters long; GRUB cuts titles off past about " max " on an 80-column screen. Shorten it and put the rest in the Guide.")
            if (title in seen)
                problem("Two entries are called \"" title "\" (lines " seen[title] " and " NR ").")
            seen[title] = NR
            if (length(title) > longest) longest = length(title)
            inside = 1; linux = 0; initrd = 0
            if (entries == 1) first = title
            next
        }
        inside && /^[ \t]*linux[ \t]/ {
            linux = 1
            if (entries == 1) first_linux = 1
            if ($0 !~ /root=live:CDLABEL=BUNNY/ || $0 !~ /rd\.live\.image/)
                problem("The entry \"" title "\" does not point Linux at the USB (it needs root=live:CDLABEL=BUNNY and rd.live.image).")
            if ($0 ~ /rd\.live\.ram=1/) from_memory = title
            next
        }
        inside && /^[ \t]*initrd[ \t]/ { initrd = 1; next }
        inside && /^[ \t]*}[ \t]*$/ { close_entry(); next }
        END {
            if (inside) problem("The entry \"" title "\" has no closing } at the end of the file.")
            close_entry()
            if (entries == 0) problem("The menu has no entries.")
            else if (!first_linux) problem("The first entry, \"" first "\", starts by itself after the timeout but does not start Linux.")
            if (entries > 0 && from_memory == "")
                problem("No entry runs from memory (rd.live.ram=1); the Guide tells people to pick one to free the USB port.")
            printf "SUMMARY %d %d %s\n", entries, longest, from_memory
            exit (bad > 0)
        }
    ' "$file")
    awk_status=$?
    printf '%s\n' "$report" | grep -v '^SUMMARY ' || true
    [ "$awk_status" -eq 0 ] || problems=$((problems + 1))

    if [ "$problems" -gt 0 ]; then
        echo "✗ The boot menu $file has problems (above)."
        return 1
    fi
    summary=$(printf '%s\n' "$report" | sed -n 's/^SUMMARY //p')
    entries=${summary%% *}
    rest=${summary#* }
    longest=${rest%% *}
    echo "✓ The boot menu looks right: $entries entries, the longest title is $longest characters (at most $max_title)."
    return 0
}

# Breaks a copy of the real menu in each way the check should catch, and
# makes sure it does: the check's own failure case.
self_test() {
    menu="$here/grub.cfg"
    tmp=$(mktemp -d) || exit 2
    trap 'rm -rf "$tmp"' EXIT
    failures=0
    expect() { # expect <0|1> <what> <file> [text it must print]
        out=$(check "$3" 2>&1); status=$?
        if [ "$status" -ne "$1" ]; then
            echo "✗ self-test: $2: exit status $status, expected $1"
            printf '%s\n' "$out" | sed 's/^/    /'
            failures=$((failures + 1))
        elif [ -n "${4:-}" ] && ! printf '%s\n' "$out" | grep -qF -- "$4"; then
            echo "✗ self-test: $2: the message doesn't say \"$4\""
            printf '%s\n' "$out" | sed 's/^/    /'
            failures=$((failures + 1))
        else
            echo "✓ self-test: $2"
        fi
    }

    expect 0 "the real menu passes" "$menu" "looks right"

    sed 's/^menuentry "Bunny Linux live USB (run from memory)"/menuentry "Bunny Linux live USB (load everything into memory, then the USB can be removed)"/' \
        "$menu" >"$tmp/long"
    expect 1 "a title that's cut off is refused" "$tmp/long" "characters long"

    # The run-from-memory entry loses its closing brace.
    awk '/run from memory/ { m = 1 } m && /^}/ { m = 0; next } { print }' \
        "$menu" >"$tmp/unclosed"
    expect 1 "an entry without its } is refused" "$tmp/unclosed" "no closing }"

    sed 's/ rd\.live\.ram=1//' "$menu" >"$tmp/no-ram"
    expect 1 "a menu without the run-from-memory entry is refused" "$tmp/no-ram" "runs from memory"

    sed '0,/root=live:CDLABEL=BUNNY /s///' "$menu" >"$tmp/no-root"
    expect 1 "an entry that doesn't find the USB is refused" "$tmp/no-root" "point Linux at the USB"

    sed '0,/^[ \t]*initrd /{/^[ \t]*initrd /d}' "$menu" >"$tmp/no-initrd"
    expect 1 "an entry without the startup image is refused" "$tmp/no-initrd" "without the startup image"

    sed 's/^menuentry "Bunny Linux live USB (terminal)"/menuentry "Install Bunny Linux"/' \
        "$menu" >"$tmp/twice"
    expect 1 "two entries with the same title are refused" "$tmp/twice" "Two entries"

    # The firmware-settings entry moved to the top: it would start by itself.
    { awk '/^menuentry "Restart into/ { m = 1 } m { print } m && /^}/ { m = 0 }' "$menu"
      awk '/^menuentry "Restart into/ { m = 1 } !m { print } m && /^}/ { m = 0 }' "$menu"; } >"$tmp/first"
    expect 1 "a first entry that doesn't start Linux is refused" "$tmp/first" "does not start Linux"

    # The menu without its "(terminal)" twin, as tools/build-iso.sh writes it
    # when the graphical installer isn't on the USB.
    sed '/^menuentry "Bunny Linux live USB (terminal)"/,/^}/d' "$menu" >"$tmp/no-installer"
    expect 0 "the menu without the installer's terminal twin passes" "$tmp/no-installer" "looks right"

    expect 2 "a missing file is a usage problem" "$tmp/does-not-exist" "Can't read"

    if [ "$failures" -gt 0 ]; then
        echo "✗ The menu check's self-test failed $failures time(s)."
        exit 1
    fi
    echo "✓ The menu check catches every broken menu it was shown."
}

case "${1:-}" in
    --self-test) self_test ;;
    -h|--help) sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//' ;;
    -*) echo "Unknown option $1 (try --help)." >&2; exit 2 ;;
    *) check "${1:-$here/grub.cfg}" ;;
esac
