#!/bin/sh
# Guide: "Choices Bunny makes for you, and how to change them" (fix 31).
# bunny is unchanged. This runs what the page tells people to run: its
# "Check yours" commands, its bunny.toml recipes (in one plan, then cron for
# real, as the page says, in one switch), and its by-hand recipes for the
# time zone and the language. The test VM is plain Gentoo, so what Bunny's
# installer picked (encryption, zram, sysklogd) isn't checked here; the
# commands and the recipes are.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
cp bunny.toml bunny.toml.as-imported

installed() { ls -d /var/db/pkg/"$1"-[0-9]* >/dev/null 2>&1; }

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"

# ---------------------------------------------------------------------------
section "The page's \"Check yours\" commands"
out=$(eselect profile show 2>&1)
expect "eselect profile show names Gentoo's amd64 23.0 profile, as the page says" "default/linux/amd64/23.0"
look "eselect profile show: $(printf '%s' "$out" | tr '\n' ' ')"
for cmd in "lsblk -f" "swapon --show" "uname -r" "date" "locale"; do
    # shellcheck disable=SC2086 # the command and its options, split on purpose
    if out=$($cmd 2>&1); then
        pass "$cmd runs"
    else
        fail "$cmd runs" "it failed: $out"
    fi
done
kernel=$(uname -r)
case $kernel in
*-gentoo-dist*) pass "the kernel's version has -gentoo-dist in it, as the page says for Gentoo's distribution kernels ($kernel)" ;;
*) look "this VM's kernel isn't a distribution kernel ($kernel), so the page's -gentoo-dist line can't be checked here" ;;
esac
b diff bunny.toml
refuse "bunny diff: no panic" "panicked at"

# ---------------------------------------------------------------------------
section "The bunny.toml recipes, in one plan"
# The logger, cron, time sync, file indexing and Tab completion, written the
# way the page says.
for p in app-admin/syslog-ng sys-process/cronie net-misc/chrony sys-apps/plocate app-shells/bash-completion; do
    sed -i "/^packages = \[/a\\  \"$p\"," bunny.toml
done
if grep -q '^services = \[' bunny.toml; then
    sed -i 's/^services = \[/services = ["syslog-ng", "cronie", "chronyd", /' bunny.toml
else
    sed -i '1i services = ["syslog-ng", "cronie", "chronyd"]' bunny.toml
fi
b plan bunny.toml
refuse "no panic" "panicked at"
for p in app-admin/syslog-ng sys-process/cronie net-misc/chrony sys-apps/plocate app-shells/bash-completion; do
    if installed "$p"; then
        pass "$p: already on this VM (the plan has nothing to add)"
    else
        expect "the plan installs $p" "$p"
    fi
done
for s in syslog-ng cronie chronyd; do
    if [ -e "/etc/runlevels/default/$s" ]; then
        pass "$s: already starting at boot on this VM"
    else
        expect "the plan starts $s at boot" "+ $s"
    fi
done
refuse "every service comes with a package in the same switch (no \"aren't installed yet\")" "these services aren't installed yet"
look "The plan: $(printf '%s' "$out" | tr '\n' '|')"

# ---------------------------------------------------------------------------
section "Cron, for real (one switch, as the page says)"
cp bunny.toml.as-imported bunny.toml
sed -i '/^packages = \[/a\  "sys-process/cronie",' bunny.toml
if grep -q '^services = \[' bunny.toml; then
    sed -i 's/^services = \[/services = ["cronie", /' bunny.toml
else
    sed -i '1i services = ["cronie"]' bunny.toml
fi
# --yes: the switch may ask more than once (settings emerge wants), and a
# person answers each; the page's point is that one switch does both.
b switch --yes bunny.toml
switched=$out
status_is "bunny switch finishes" 0
refuse "no panic" "panicked at"
refuse "it changed something (not \"Nothing was changed.\")" "Nothing was changed."
if installed sys-process/cronie; then
    pass "cronie is installed"
else
    fail "cronie is installed" "not in /var/db/pkg"
    show
fi
out=$(doas rc-service cronie status 2>&1)
expect "rc-service cronie status says started (the page's check)" "started"
look "The switch: $(printf '%s' "$switched" | tail -n 30 | tr '\n' '|')"

# ---------------------------------------------------------------------------
section "Change the time zone (by hand)"
zone=America/Toronto
doas ln -sf "/usr/share/zoneinfo/$zone" /etc/localtime
echo "$zone" | doas tee /etc/timezone >/dev/null
out=$(date +%Z)
case $out in
EST | EDT) pass "date shows the zone's short name ($out), as the page's check says" ;;
*) fail "date shows the zone's short name" "date +%Z printed: $out" ;;
esac
if [ "$(cat /etc/timezone)" = "$zone" ]; then
    pass "/etc/timezone has the name"
else
    fail "/etc/timezone has the name" "it has: $(cat /etc/timezone)"
fi
doas ln -sf /usr/share/zoneinfo/UTC /etc/localtime
echo UTC | doas tee /etc/timezone >/dev/null

# ---------------------------------------------------------------------------
section "Change the language (by hand)"
if grep -q '^fr_CA.UTF-8 UTF-8' /usr/share/i18n/SUPPORTED; then
    pass "fr_CA.UTF-8 is in /usr/share/i18n/SUPPORTED, where the page sends you"
else
    fail "fr_CA.UTF-8 is in /usr/share/i18n/SUPPORTED" "not found"
fi
before=$(eselect --brief locale show 2>/dev/null | tr -d ' ')
echo "fr_CA.UTF-8 UTF-8" | doas tee -a /etc/locale.gen >/dev/null
if out=$(doas locale-gen 2>&1); then pass "sudo locale-gen builds it"; else fail "locale-gen builds it" "$out"; fi
out=$(eselect locale list 2>&1)
# Newer eselect lists it as fr_CA.UTF-8, older as fr_CA.utf8.
if printf '%s\n' "$out" | grep -qE '\[[0-9]+\] +fr_CA\.(UTF-8|utf8)'; then
    pass "eselect locale list shows it with a number in brackets, as the page says"
else
    fail "eselect locale list shows it with a number in brackets" "no fr_CA line"
    show
fi
name=$(printf '%s\n' "$out" | grep -oE 'fr_CA\.(UTF-8|utf8)' | head -n 1)
look "eselect locale list: $(printf '%s' "$out" | tr '\n' '|')"
set_out=$(doas eselect locale set "$name" 2>&1)
look "eselect locale set $name printed: ${set_out:-(nothing)}"
doas env-update >/dev/null 2>&1
if grep -q "^LANG=\"$name\"" /etc/env.d/02locale 2>/dev/null; then
    pass "eselect locale set <locale as the list shows it> writes it to /etc/env.d/02locale (the page's check)"
else
    fail "eselect locale set <locale as the list shows it> writes it to /etc/env.d/02locale" "it has: $(tr '\n' ' ' </etc/env.d/02locale 2>/dev/null)"
fi
look "The test's own session had LANG=${LANG:-(none)}; a language set before login wins over the system's (the page's box), so the check below starts from an empty environment"
# A login at the computer itself: nothing inherited from SSH.
out=$(env -i HOME="$HOME" PATH=/usr/bin:/bin sh -lc 'locale | head -n 1' 2>&1)
expect "a new login's locale | head -n 1 prints LANG= and the locale" "LANG=fr_CA"
[ -n "$before" ] && doas eselect locale set "$before" >/dev/null 2>&1
doas env-update >/dev/null 2>&1

# ---------------------------------------------------------------------------
section "What the VM can't show"
look "The keyboard recipe (rc-service keymaps restart) and the disk password prompt's layout need a screen and an encrypted install: check by hand"
look "The fixed IP address recipe would cut the VM's own connection: check by hand"
look "plocate's daily update needs cron: after a switch with both, /etc/cron.daily should list plocate"

cp bunny.toml.as-imported bunny.toml
finish
