#!/bin/sh
# Guide: "How your desktop starts" (fix 32). bunny is unchanged. This checks
# what the page says `[desktop] wayland = true` sets up (elogind, the elogind
# step in logins, D-Bus's system bus, all marked "from [desktop]" in the
# plan), switches it on for real, and runs the page's checks: the OpenRC
# block's two rc-status lines, loginctl, and bunny status. The test VM is
# plain Gentoo with no desktop, so the page's checks at the computer itself
# after a restart (XDG_RUNTIME_DIR, seat0) are LOOK lines for the manual
# steps.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
cp bunny.toml bunny.toml.as-imported

installed() { ls -d /var/db/pkg/"$1"-[0-9]* >/dev/null 2>&1; }
at_boot() { [ -e "/etc/runlevels/$1/$2" ]; }

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"

# ---------------------------------------------------------------------------
section "Before: what the page says a system without wayland = true shows"
if command -v loginctl >/dev/null 2>&1; then
    look "loginctl is already installed on this VM (elogind is there before the switch), so the page's \"command not found\" line can't be seen here"
else
    pass "loginctl isn't installed yet, as the page says before wayland = true (\"loginctl: command not found\")"
fi
if [ -z "${XDG_RUNTIME_DIR:-}" ]; then
    pass "XDG_RUNTIME_DIR is empty in this login, as the page says for a login that doesn't go through elogind"
else
    look "XDG_RUNTIME_DIR is already set in this login ($XDG_RUNTIME_DIR)"
fi

# ---------------------------------------------------------------------------
section "The plan: the page's two lines bring the three pieces, marked from [desktop]"
config_add desktop 'wayland = true'
b plan bunny.toml
status_is "bunny plan works" 0
refuse "no panic" "panicked at"
expect "the plan marks what [desktop] adds" "(from [desktop])"
for p in sys-auth/elogind sys-apps/dbus; do
    if installed "$p"; then
        pass "$p is already installed on this VM"
    else
        expect "the plan installs $p (the page's seat manager and message bus)" "+ $p   (from [desktop])"
    fi
done
expect "logins go through elogind: pambase gets the elogind flag (the page's PAM step)" "sys-auth/pambase"
for s in elogind dbus; do
    if at_boot boot "$s" || at_boot default "$s"; then
        pass "$s already starts at boot on this VM"
    else
        expect "the plan starts $s at boot" "+ $s"
    fi
done
look "The plan: $(printf '%s' "$out" | tr '\n' '|')"

# ---------------------------------------------------------------------------
section "Switch it on (one switch, as every desktop page says)"
elogind_before=0
at_boot boot elogind && elogind_before=1
# Two answers: the plan ("Apply these changes?"), then emerge's list
# ("Install these?"). The first run of this test gave only the first, so
# the switch stopped at emerge's list with "Nothing was changed."
ANSWERS='y
y' b switch bunny.toml
status_is "bunny switch finishes" 0
refuse "no panic" "panicked at"
refuse "the switch went through (not stopped at a question)" "Nothing was changed."
if [ "$elogind_before" = 1 ]; then
    look "elogind already started at boot before the switch, so bunny's \"Restart the computer once\" note isn't expected"
else
    # The note may wrap: compare with the lines joined.
    out=$(printf '%s' "$out" | tr '\n' ' ' | tr -s ' ')
    expect "it says to restart once before starting a desktop, as the page says" "Restart the computer once"
fi

# ---------------------------------------------------------------------------
section "The page's checks"
out=$(rc-status boot 2>&1 | grep elogind)
expect "rc-status boot | grep elogind: one line that says started (the OpenRC block)" "started"
out=$(rc-status default 2>&1 | grep dbus)
expect "rc-status default | grep dbus: one line that says started (the OpenRC block)" "started"
if command -v loginctl >/dev/null 2>&1; then
    pass "loginctl is installed now"
    if out=$(loginctl list-sessions 2>&1); then
        pass "loginctl list-sessions runs"
    else
        fail "loginctl list-sessions runs" "$out"
    fi
    look "loginctl list-sessions in this SSH login, which started before elogind (the page: no seat over SSH): $(printf '%s' "$out" | tr '\n' '|')"
else
    fail "loginctl is installed now" "command -v loginctl found nothing after the switch"
fi
if [ -d /etc/pam.d ] && grep -rqs 'elogind' /etc/pam.d/system-login; then
    pass "/etc/pam.d/system-login has elogind's step now (the page's PAM step)"
else
    fail "/etc/pam.d/system-login has elogind's step now" "$(grep -n 'session' /etc/pam.d/system-login 2>&1 | head -n 8)"
fi
b status bunny.toml
refuse "no panic" "panicked at"
refuse "bunny status: nothing \"not applied yet\" (the page's last check)" "not applied yet"
look "bunny status: $(printf '%s' "$out" | tr '\n' '|')"

# ---------------------------------------------------------------------------
section "What the VM can't show"
look "After a restart, at the VM's own screen (not SSH): echo \$XDG_RUNTIME_DIR should print /run/user/1000 and loginctl list-sessions a line with seat0 and tty1: check by hand (the PR's manual steps)"
look "The session bus (echo \$DBUS_SESSION_BUS_ADDRESS inside a desktop) needs a desktop: check by hand"

cp bunny.toml.as-imported bunny.toml
finish
