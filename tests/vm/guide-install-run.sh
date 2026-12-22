#!/bin/sh
# needs: spare-disk
# needs: file docs/guide/src/start/installing.md
# The Guide's install page, run as written: the commands in its code blocks,
# taken from the Markdown in order. "On the live USB" blocks run here, as
# root, with the answers the page gives; the install goes onto the spare
# disk. "On your new system" blocks run on the installed system after the
# runner starts it. A page that has drifted from what bunny does fails here,
# not on a newcomer's computer.
#
# Each sh block on the page has a note right above it:
#   <!-- vm-test: live-usb | answers: Enter, you, <disk> | expect: text -->
#   <!-- vm-test: new-system | expect: ✓ Config -->
#   <!-- vm-test: restart -->            (the live USB part ends here)
#   <!-- vm-test: not-run | why: ... --> (shown, not run)
# answers: one per question, "Enter" for an empty line, <disk> for the
# spare disk's name, <password> for the test password. adds: options the
# VM needs that a person doesn't (added to the end of a one-line command).
# expect: text the command's output must contain (repeatable).
#
# By hand, to see what it would run without running anything:
#   GUIDE_LIST=1 sh tests/vm/guide-install-run.sh docs/guide/src/start/installing.md
# shellcheck disable=SC2154 # $out and $code come from lib.sh

page_name=installing.md
page_path=docs/guide/src/start/installing.md
disk=vdb
password='bunny-test-pw-1'

# Reads the page and writes one file per sh block into $2: NN.code (the
# block, without the Markdown's quote marks or indent) and a line in
# $2/list: "NN<TAB>line<TAB>note". The note is what's inside the
# <!-- vm-test: ... --> above the block, "unmarked" when there's none, and
# a lone note that isn't followed by a block is listed as "stray".
split_page() {
    rm -rf "$2" && mkdir -p "$2"
    awk -v dir="$2" '
    function strip(s) { sub(/^[ \t]*(>[ \t]?)*[ \t]*/, "", s); return s }
    {
        l = strip($0)
        if (inblock) {
            if (l ~ /^```/) {
                inblock = 0
                if (want) { close(file) }
                want = 0
                next
            }
            if (want) { print l > file }
            next
        }
        if (l ~ /^<!-- vm-test:/) {
            if (note != "") printf "--\t%d\tstray %s\n", noteline, note >> (dir "/list")
            note = l
            sub(/^<!-- vm-test:[ \t]*/, "", note)
            sub(/[ \t]*-->[ \t]*$/, "", note)
            noteline = NR
            next
        }
        if (l ~ /^```/) {
            inblock = 1
            want = (l ~ /^```sh[ \t]*$/)
            if (want) {
                n++
                id = sprintf("%02d", n)
                file = dir "/" id ".code"
                printf "" > file
                printf "%s\t%d\t%s\n", id, NR, (note == "" ? "unmarked" : note) >> (dir "/list")
            } else if (note != "") {
                printf "--\t%d\tstray %s\n", noteline, note >> (dir "/list")
            }
            note = ""
            next
        }
        if (l != "" && note != "") {
            printf "--\t%d\tstray %s\n", noteline, note >> (dir "/list")
            note = ""
        }
    }
    END { if (note != "") printf "--\t%d\tstray %s\n", noteline, note >> (dir "/list") }' "$1"
    touch "$2/list"
}

# The value of a field in a note ("answers: a, b" → "a, b"); for expect,
# every value, one per line.
field() {
    printf '%s\n' "$1" | tr '|' '\n' | sed -n "s/^[ \t]*$2:[ \t]*//p" | sed 's/[ \t]*$//'
}
kind() { printf '%s\n' "$1" | cut -d'|' -f1 | tr -d ' \t'; }

# "Enter, you, <disk>" → the lines bunny reads.
answer_lines() {
    printf '%s\n' "$1" | tr ',' '\n' | sed 's/^[ \t]*//; s/[ \t]*$//' | while IFS= read -r a; do
        case "$a" in
            Enter) echo "" ;;
            "<disk>") echo "$disk" ;;
            "<password>") echo "$password" ;;
            *) echo "$a" ;;
        esac
    done
}

# Wraps a value in single quotes for a script.
q() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }

if [ -n "${GUIDE_LIST:-}" ]; then
    work=${TMPDIR:-/tmp}/guide-run-list
    split_page "${1:-$page_path}" "$work"
    while IFS="$(printf '\t')" read -r id line note; do
        printf 'line %s  %s\n' "$line" "$note"
        [ "$id" = "--" ] && continue
        sed 's/^/      $ /' "$work/$id.code"
        k=$(kind "$note")
        if [ "$k" = live-usb ] && [ -n "$(field "$note" answers)" ]; then
            printf '      answers: %s\n' "$(answer_lines "$(field "$note" answers)" | sed 's/^$/(Enter)/' | tr '\n' ' ')"
        fi
    done <"$work/list"
    exit 0
fi

. "$HOME/lib.sh"

section "The page"
page="$HOME/$page_name"
if [ -s "$page" ]; then
    pass "the page came with the test (from the commit being tested)"
else
    # tools/test-prs.sh puts "# needs: file" files in the VM; a runner
    # still on an older test-prs.sh doesn't, so take it from GitHub: this
    # branch while it's a PR, main once it's merged.
    for ref in daily/guide-install-run main; do
        if wget -q -O "$page" "https://raw.githubusercontent.com/bunny-linux/bunny-linux/$ref/$page_path" \
            && grep -q 'vm-test:' "$page"; then
            look "The page didn't come with the test (an older tools/test-prs.sh), so it was downloaded from GitHub ($ref)"
            break
        fi
        rm -f "$page"
    done
    [ -s "$page" ] || { fail "the page is here" "not put in the VM, and not downloadable"; finish; }
fi

work="$HOME/guide-run"
split_page "$page" "$work"
tab=$(printf '\t')

blocks=$(grep -cv '^--' "$work/list")
[ "$blocks" -gt 0 ] && pass "the page has $blocks sh blocks" || fail "the page has sh blocks" "none found"
unmarked=$(grep "${tab}unmarked\$" "$work/list" | cut -f2 | tr '\n' ' ')
[ -z "$unmarked" ] && pass "every sh block says where it runs (a vm-test note)" \
    || fail "every sh block says where it runs (a vm-test note)" "no note above the block at line(s) $unmarked"
stray=$(grep "${tab}stray " "$work/list" | cut -f2 | tr '\n' ' ')
[ -z "$stray" ] && pass "every vm-test note is right above a block" \
    || fail "every vm-test note is right above a block" "a note with no sh block under it at line(s) $stray"
bad=$(while IFS="$tab" read -r id line note; do
    [ "$id" = "--" ] && continue
    case "$(kind "$note")" in live-usb|new-system|restart|not-run|unmarked) ;; *) printf '%s ' "$line" ;; esac
done <"$work/list")
[ -z "$bad" ] && pass "every note is live-usb, new-system, restart or not-run" \
    || fail "every note is live-usb, new-system, restart or not-run" "line(s) $bad"
grep -q "${tab}restart\$" "$work/list" && pass "the page says where the live USB part ends (restart)" \
    || fail "the page says where the live USB part ends (restart)" "no <!-- vm-test: restart --> block"
grep -q "${tab}new-system" "$work/list" || look "The page has no new-system blocks, so nothing runs on the installed system"

if [ ! -b "/dev/$disk" ]; then
    look "No spare disk (/dev/$disk) in this VM, so the page's commands weren't run: run it with tools/test-prs.sh"
    finish
fi

# "bunny" as on the live USB: this build, on root's PATH.
mkdir -p "$work/bin"
ln -sf "$BUNNY" "$work/bin/bunny"

section "On the live USB (here, as root)"
installed=""
restarted=""
while IFS="$tab" read -r id line note; do
    [ "$id" = "--" ] && continue
    k=$(kind "$note")
    [ "$k" = restart ] && { restarted=1; continue; }
    [ "$k" = live-usb ] || continue
    if [ -n "$restarted" ]; then
        fail "line $line: a live-usb block after the restart" "the page has the live USB's step after restarting"
        continue
    fi
    cmd=$(cat "$work/$id.code")
    adds=$(field "$note" adds)
    if [ -n "$adds" ]; then
        if [ "$(wc -l <"$work/$id.code")" -ne 1 ]; then
            fail "line $line: adds: needs a one-line block" "$cmd"
            continue
        fi
        cmd="$cmd $adds"
    fi
    shown=$(printf '%s' "$cmd" | tr '\n' ';')
    # shellcheck disable=SC2034
    out=$(answer_lines "$(field "$note" answers)" \
        | (cd "$work" && doas env PATH="$work/bin:$PATH" sh -c "$cmd") 2>&1)
    # shellcheck disable=SC2034
    code=$?
    status_is "line $line: \`$shown\` finishes" 0
    refuse "line $line: no panic" "panicked at"
    # Not through a pipe: a FAIL inside one wouldn't reach finish.
    expects=$(field "$note" expect)
    set -f; old_ifs=$IFS; IFS='
'
    for want in $expects; do
        IFS=$old_ifs
        expect "line $line: it says \"$want\", as the page shows" "$want"
    done
    IFS=$old_ifs; set +f
    printf '%s\n' "$out" | grep -q "Bunny Linux is installed on" && installed=1
    [ "$code" -ne 0 ] && { echo "      its last lines:"; show; }
done <"$work/list"

[ -n "$restarted" ] || finish
if [ -z "$installed" ]; then
    fail "the page's commands installed Bunny Linux" "no \"Bunny Linux is installed on\" from any live-usb block"
    finish
fi
pass "the page's commands installed Bunny Linux on /dev/$disk"
grep "${tab}not-run" "$work/list" | while IFS="$tab" read -r _ line note; do
    printf '      not run, line %s: %s\n' "$line" "$(field "$note" why)"
done
look "The install answered n to the recommended setup and to encryption (the runner can't type a password at start); encrypted installs have their own tests"

section "Ready to start the installed system"
doas udevadm settle 2>/dev/null || true
root=""
for p in /dev/"$disk"?*; do
    [ "$(doas blkid -s TYPE -o value "$p" 2>/dev/null)" = btrfs ] && { root=$p; break; }
done
doas mkdir -p /mnt/installed
if [ -z "$root" ] || ! doas mount -o subvol=@ "$root" /mnt/installed; then
    fail "the new system mounts" "$(doas blkid /dev/"$disk"?* 2>&1 | tr '\n' ' ')"
    finish
fi
# The user the page's answers made: the first ordinary account.
entry=$(doas awk -F: '$3 >= 1000 && $3 < 60000 { print; exit }' /mnt/installed/etc/passwd)
# The page is checked against the build being tested, like every other VM
# test: the installed system's own bunny comes from its package (the last
# release), which can be behind. Test installs keep the build in
# /usr/local/bin (/etc/bunny-test-build, #520), and as docs/VM-TESTS.md says
# for packaged systems, the packaged one is also kept aside as
# /usr/bin/bunny.packaged with this build in its place, so whichever comes
# first on the PATH is the build. What the
# packaged one says is shown too (a LOOK: what someone installing today sees).
if doas test -x /mnt/installed/usr/bin/bunny \
    && doas cp -p /mnt/installed/usr/bin/bunny /mnt/installed/usr/bin/bunny.packaged \
    && doas install -m 755 "$BUNNY" /mnt/installed/usr/bin/bunny; then
    pass "this build is on the installed system (/usr/bin/bunny; the packaged one kept as bunny.packaged)"
else
    fail "this build is on the installed system (/usr/bin/bunny)" "$(doas ls -l /mnt/installed/usr/bin/bunny 2>&1)"
fi
doas umount /mnt/installed
user=$(printf '%s' "$entry" | cut -d: -f1)
ids=$(printf '%s' "$entry" | cut -d: -f3,4)
[ -n "$user" ] && pass "the page's answers made the account \"$user\"" \
    || { fail "the page's answers made an account" "no user in the new system's /etc/passwd"; finish; }
if doas mount -o subvol=@home "$root" /mnt/installed; then
    doas mkdir -p "/mnt/installed/$user/.ssh"
    doas cp "$HOME/.ssh/authorized_keys" "/mnt/installed/$user/.ssh/authorized_keys"
    doas chown -R "$ids" "/mnt/installed/$user/.ssh"
    doas chmod 700 "/mnt/installed/$user/.ssh"
    doas chmod 600 "/mnt/installed/$user/.ssh/authorized_keys"
    # Its checksum, for the runner's check of which bunny the page reaches
    # (the version number alone can't tell a build from the release).
    sha256sum "$BUNNY" | cut -d' ' -f1 | doas tee "/mnt/installed/$user/tested-sum" >/dev/null
    doas chown "$ids" "/mnt/installed/$user/tested-sum"
    doas umount /mnt/installed
else
    fail "the runner can log in to the new system" "couldn't mount @home"
    finish
fi

# The page's "On your new system" blocks, as checks the runner runs there
# as that user, in a login shell (as after logging in).
{
    printf '%s\n' "# user: $user"
    # printf, not echo: dash's echo would turn the \n into a line break.
    printf '%s\n' 'ok() { echo "PASS  $1"; }'
    printf '%s\n' 'no() { echo "FAIL  $1"; [ -n "${2:-}" ] && printf "%s\n" "$2" | tail -n 15 | sed "s/^/      | /"; }'
    # Which bunny the page's commands reach.
    cat <<'WHICH'
which=$(sh -lc 'command -v bunny' </dev/null 2>/dev/null)
sum=$(sha256sum "${which:-/nonexistent}" 2>/dev/null | cut -d' ' -f1)
if [ -n "$sum" ] && [ "$sum" = "$(cat ~/tested-sum 2>/dev/null)" ]; then
    ok "the page's commands reach the build being tested ($which)"
else
    no "the page's commands reach the build being tested" "bunny on a login shell's PATH is ${which:-nothing}, not the build being tested"
fi
WHICH
    while IFS="$tab" read -r id line note; do
        [ "$id" = "--" ] && continue
        [ "$(kind "$note")" = new-system ] || continue
        cmd=$(cat "$work/$id.code")
        shown=$(printf '%s' "$cmd" | tr '\n' ';')
        printf '%s\n' "out=\$(sh -lc $(q "$cmd") </dev/null 2>&1); code=\$?"
        printf '%s\n' "[ \"\$code\" -eq 0 ] && ok $(q "line $line: \`$shown\` works") || no $(q "line $line: \`$shown\` works") \"exit \$code: \$out\""
        field "$note" expect | while IFS= read -r want; do
            [ -n "$want" ] || continue
            printf '%s\n' "case \"\$out\" in *$(q "$want")*) ok $(q "line $line: it says \"$want\", as the page shows") ;; *) no $(q "line $line: it says \"$want\", as the page shows") \"\$out\" ;; esac"
        done
        printf '%s\n' "echo $(q "LOOK  line $line: what \`$shown\` printed:")"
        printf '%s\n' "printf '%s\\n' \"\$out\" | head -n 25 | sed 's/^/      | /'"
    done <"$work/list"
    # What the packaged bunny (the last release) says on the same system.
    cat <<'PACKAGED'
if [ -x /usr/bin/bunny.packaged ]; then
    echo "LOOK  the packaged bunny ($(/usr/bin/bunny.packaged --version 2>&1), what someone installing today gets until the next release) says:"
    /usr/bin/bunny.packaged status </dev/null 2>&1 | head -n 12 | sed 's/^/      | /'
fi
PACKAGED
} >"$HOME/boot-check.sh"
sh -n "$HOME/boot-check.sh" && pass "the new-system checks are ready for the runner" \
    || fail "the new-system checks are ready for the runner" "$(sh -n "$HOME/boot-check.sh" 2>&1)"
look "The runner starts the installed system after this test and runs the page's new-system blocks there (their PASS/FAIL lines follow)"
finish
