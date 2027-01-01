#!/bin/sh
# bunny is stopped (killed, as when the power goes) just as a switch starts
# installing. The switch has written its files by then (the world file, the
# USE flags), so nothing differs from the config any more. Before this fix
# the same command said it was done and never installed what was waiting.
# failure case: bunny killed with SIGKILL the moment it starts emerge's
# install (a stand-in emerge does it), so a changed USE flag is written down
# but its package isn't rebuilt.
# The VM is thrown away after the test, so nothing is tidied at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

PKG=sys-apps/lm-sensors
FLAG=static-libs
installed() { ls -d /var/db/pkg/$PKG-[0-9]* >/dev/null 2>&1; }
# What the installed package was really built with, whatever bunny says.
built_with_flag() { cat /var/db/pkg/$PKG-[0-9]*/USE 2>/dev/null | tr ' ' '\n' | grep -qx "$FLAG"; }
note() { doas cat /var/lib/bunny/unfinished.toml 2>/dev/null; }

# ---------------------------------------------------------------------------
section "A small package, installed by bunny"
sed -i "/^packages = \[/a\  \"$PKG\"," bunny.toml
ANSWERS='y
y
y' b apply bunny.toml
status_is "bunny apply installs it" 0
installed && pass "$PKG is installed" || { fail "$PKG is installed" "not in /var/db/pkg"; show; }
built_with_flag && fail "it's built without $FLAG" "it already has it, so this test can't show anything" ||
    pass "it's built without $FLAG"
[ -z "$(note)" ] && pass "no note of an unfinished switch yet" ||
    fail "no note of an unfinished switch yet" "$(note)"

# ---------------------------------------------------------------------------
section "bunny is killed as the install starts"
# A stand-in emerge, first on root's PATH for this one command: it passes
# everything to the real one, except the install itself (--quiet-build
# without --pretend), where it kills bunny (its parent) with SIGKILL.
mkdir -p "$HOME/cut-bin"
cat > "$HOME/cut-bin/emerge" <<'CUT'
#!/bin/sh
case " $* " in
*" --pretend "*) ;;
*" --quiet-build=y "*)
    echo "the install started: $*" >> /tmp/cut-came
    kill -9 "$PPID"
    exit 1
    ;;
esac
exec /usr/bin/emerge "$@"
CUT
chmod +x "$HOME/cut-bin/emerge"
printf '\n[pkg."%s"]\nuse = ["%s"]\n' "$PKG" "$FLAG" >> bunny.toml
rm -f /tmp/cut-came
out=$(printf 'y\ny\ny\n' | doas env PATH="$HOME/cut-bin:/usr/sbin:/usr/bin:/sbin:/bin" \
    "$BUNNY" apply "$HOME/bunny.toml" 2>&1)
code=$?
if [ -s /tmp/cut-came ]; then
    pass "bunny was killed as the install started"
else
    fail "bunny was killed as the install started" "the stand-in emerge never saw the install (exit $code)"
    show
fi
built_with_flag && fail "the package isn't rebuilt yet" "it has $FLAG: the cut came too late" ||
    pass "the package isn't rebuilt yet"
doas grep -rqs -- "$FLAG" /etc/portage/package.use && pass "the flag is already written down" ||
    fail "the flag is already written down" "not in /etc/portage/package.use"
note | grep -q 'what = "switch"' && pass "the note of an unfinished switch stayed" ||
    fail "the note of an unfinished switch stayed" "note: $(note)"

# ---------------------------------------------------------------------------
section "The plan says what a switch will do"
b plan bunny.toml
expect "the plan says a switch didn't finish" "A switch didn't finish"
expect "and that it installs what was waiting" "still waiting"
refuse "it doesn't say there's nothing to do" "Nothing to do"
printf '%s\n' "$out" | head -n 8 | sed 's/^/      | /'
look "Read the start of the plan above: does it say plainly what a switch does?"

# ---------------------------------------------------------------------------
section "A no at the install list leaves it unfinished"
# y to the plan, n to "Install these?".
ANSWERS='y
n' b apply bunny.toml
expect "bunny asks about what was waiting" "Install these?"
expect "the list names the package" "${PKG#*/}"
[ -n "$(note)" ] && pass "the note is still there" ||
    fail "the note is still there" "gone, although nothing was installed"
built_with_flag && fail "nothing was rebuilt" "it has $FLAG now" || pass "nothing was rebuilt"

# ---------------------------------------------------------------------------
section "The same command installs what was waiting"
ANSWERS='y
y
y' b apply bunny.toml
status_is "bunny apply finishes" 0
refuse "no panic" "panicked at"
# Before the fix: bunny said it was done, and the package was never rebuilt.
built_with_flag && pass "the package is really rebuilt with $FLAG" ||
    { fail "the package is really rebuilt with $FLAG" "USE: $(cat /var/db/pkg/$PKG-[0-9]*/USE 2>&1)"; show; }
[ -z "$(note)" ] && pass "the note is gone" || fail "the note is gone" "$(note)"
b plan bunny.toml
expect "the plan has nothing left to do" "Nothing to do"

# ---------------------------------------------------------------------------
section "Taking the package out works after that"
sed -i "\|^  \"$PKG\",\$|d; /^\[pkg\.\"sys-apps\/lm-sensors\"\]\$/,\$d" bunny.toml
ANSWERS='y
y
y' b apply bunny.toml
status_is "bunny apply works" 0
installed && { fail "$PKG is gone" "still in /var/db/pkg"; show; } || pass "$PKG is gone"

finish
