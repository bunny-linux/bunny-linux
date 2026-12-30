#!/bin/sh
# The Guide's "Choose your Firefox": the long-term Firefox (esr), then the
# newest (rapid) in its place. Uses the ready-made package, so nothing big
# is compiled: www-client/firefox-bin has the same two slots, which also
# can't be installed together.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

pkg=www-client/firefox-bin
installed() { find /var/db/pkg/www-client -maxdepth 1 -name 'firefox-bin-*' 2>/dev/null | sed 's|.*/||' | tr '\n' ' '; }
number() { firefox-bin --version 2>/dev/null | sed -n 's/^Mozilla Firefox \([0-9]*\).*/\1/p'; }
yes_to_all() { printf 'y\ny\ny\ny\ny\ny\n'; }

config

section "The long-term one"
sed -i "/^packages = \[/a\\  \"$pkg:esr\"," bunny.toml
ANSWERS=$(yes_to_all) b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
out=$(firefox-bin --version 2>&1)
expect "firefox-bin --version ends in esr" "esr"
look "the long-term one: $out"

section "To the newest with --yes (failure case: bunny can't ask)"
sed -i "s|\"$pkg:esr\"|\"$pkg:rapid\"|" bunny.toml
cp bunny.toml before.toml
b switch bunny.toml --yes
failed_with_error "it stops"
expect "it says what the lock holds back" "bunny.lock is holding back firefox-bin rapid."
expect "it says why it didn't ask" "bunny didn't ask, because of --yes."
cmp -s before.toml bunny.toml && pass "bunny.toml is as it was" || fail "bunny.toml is as it was"
out=$(firefox-bin --version 2>&1)
expect "the long-term one is still there" "esr"

section "To the newest: let it in"
# Apply, let it in (1), then the switch runs again: apply, install.
ANSWERS=$(printf 'y\n1\ny\ny\ny') b switch bunny.toml
status_is "the switch worked" 0
expect "the question the Guide quotes" "bunny.lock is holding back firefox-bin rapid."
expect "the answer the Guide names" "Let firefox-bin rapid in"
expect "it finished" "This system now matches"
out=$(firefox-bin --version 2>&1)
expect "Firefox is still there" "Mozilla Firefox"
refuse "firefox-bin --version has no esr" "esr"
[ "$(number)" -ge 154 ] 2>/dev/null && pass "it's 154 or higher" || fail "it's 154 or higher" "$out"
# Exactly one: with none left, the move took Firefox away.
if [ "$(installed | wc -w)" = 1 ]; then
    pass "exactly one of the two is installed ($(installed))"
else
    fail "exactly one of the two is installed" "installed: $(installed)"
fi
b status bunny.toml
look "bunny status after the move: $(printf '%s' "$out" | head -12 | tr '\n' '|')"

section "What a plain name gives (the Guide says: the long-term one)"
best=$(portageq best_visible / ebuild www-client/firefox 2>/dev/null)
slot=$(portageq metadata / ebuild "$best" SLOT 2>/dev/null)
[ "${slot%%/*}" = esr ] && pass "firefox on its own is the long-term one ($best)" \
    || fail "firefox on its own is the long-term one" "$best is $slot: change the Guide's page"

look "NOT TESTED here: compiling www-client/firefox:rapid (hours), and whether a web page moves the volume"
finish
