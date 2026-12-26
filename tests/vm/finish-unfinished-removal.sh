#!/bin/sh
# Fix 44: bunny is stopped (killed, as when the power goes) just as a switch
# starts removing a package. A switch writes the new world file before it
# removes anything, so before this fix the same command said "This system
# already matches your config", the package stayed, and `bunny status`
# kept saying the switch didn't finish. Now the same command finishes it.
# failure case: bunny killed with SIGKILL the moment it starts emerge's
# removal (a stand-in emerge does it), so the removal never runs.
# The VM is thrown away after the test, so nothing is tidied at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

PKG=app-text/tree
installed() { ls -d /var/db/pkg/app-text/tree-[0-9]* >/dev/null 2>&1; }
in_world() { grep -qx "$PKG" /var/lib/portage/world 2>/dev/null; }
note() { doas cat /var/lib/bunny/unfinished.toml 2>/dev/null; }

# ---------------------------------------------------------------------------
section "A small package, installed by bunny"
sed -i '/^packages = \[/a\  "app-text/tree",' bunny.toml
grep -q "\"$PKG\"" bunny.toml && pass "the config now lists tree" ||
    fail "the config now lists tree" "the sed didn't add it"
ANSWERS='y
y' b apply bunny.toml
status_is "bunny apply installs it" 0
installed && pass "tree is installed" || { fail "tree is installed" "not in /var/db/pkg"; show; }
[ -z "$(note)" ] && pass "no note of an unfinished switch yet" ||
    fail "no note of an unfinished switch yet" "$(note)"

# ---------------------------------------------------------------------------
section "bunny is killed as the removal starts"
# A stand-in emerge, first on root's PATH for this one command: it passes
# everything to the real one, except the removal itself (--depclean without
# --pretend), where it kills bunny (its parent) with SIGKILL, so bunny has no
# chance to note anything, and never removes the package.
mkdir -p "$HOME/cut-bin"
cat > "$HOME/cut-bin/emerge" <<'EOF'
#!/bin/sh
case " $* " in
*" --depclean "*)
    case " $* " in
    *" --pretend "*) ;;
    *)
        echo "the removal started: $*" >> /tmp/cut-came
        kill -9 "$PPID"
        exit 1
        ;;
    esac
    ;;
esac
exec /usr/bin/emerge "$@"
EOF
chmod +x "$HOME/cut-bin/emerge"
sed -i "\|\"$PKG\",|d" bunny.toml
grep -q "\"$PKG\"" bunny.toml && fail "tree is out of the config" "it's still there" ||
    pass "tree is out of the config"
rm -f /tmp/cut-came
out=$(printf 'y\ny\n' | doas env PATH="$HOME/cut-bin:/usr/sbin:/usr/bin:/sbin:/bin" \
    "$BUNNY" apply "$HOME/bunny.toml" 2>&1)
code=$?
if [ -s /tmp/cut-came ]; then
    pass "bunny was killed as the removal started"
else
    fail "bunny was killed as the removal started" "the stand-in emerge never saw the removal (exit $code)"
    show
fi
installed && pass "tree is still installed (the removal never ran)" ||
    fail "tree is still installed (the removal never ran)" "it's gone: the cut came too late"
in_world && fail "the world file already leaves tree out" "it still lists $PKG" ||
    pass "the world file already leaves tree out"
note | grep -q 'what = "switch"' && pass "the note of an unfinished switch stayed" ||
    fail "the note of an unfinished switch stayed" "note: $(note)"

# ---------------------------------------------------------------------------
section "Status and the plan say a switch didn't finish"
b status bunny.toml
expect "status names it" "a switch didn't finish"
expect "status says how to finish it" "doas bunny switch"
b plan bunny.toml
# Before the fix: "✓ This system already matches your config. Nothing to do."
refuse "the plan doesn't say there's nothing to do" "Nothing to do"
expect "the plan says a switch didn't finish" "A switch didn't finish (it was doing: - tree)."
expect "the plan lists tree to remove" "- $PKG"
printf '%s\n' "$out" | head -n 8 | sed 's/^/      | /'
look "Read the start of the plan above: does it say plainly what's left and what a switch does?"
b diff bunny.toml
expect "diff says a switch didn't finish" "A switch didn't finish"
expect "diff says why tree differs" "a switch that stopped was removing it"

# ---------------------------------------------------------------------------
section "The same command finishes it"
# y to the plan. The removal is what the plan showed, so it isn't asked
# again; a second y covers it if emerge wants more.
ANSWERS='y
y' b apply bunny.toml
status_is "bunny apply finishes" 0
expect "it says the system matches now" "This system now matches"
refuse "no panic" "panicked at"
installed && { fail "tree is removed" "still in /var/db/pkg"; show; } || pass "tree is removed"
[ -z "$(note)" ] && pass "the note is gone" || fail "the note is gone" "$(note)"
b status bunny.toml
refuse "status no longer says a switch didn't finish" "Unfinished"
b plan bunny.toml
expect "the plan has nothing left to do" "Nothing to do"

finish
