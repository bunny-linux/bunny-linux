#!/bin/sh
# After each switch, bunny keeps the newest [generations] keep and says how
# many went; status warns when the disk is nearly full; `bunny apply` works.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
# A cheap change for each switch: one small file in /etc, different each time.
mkdir -p files
printf '\n[files]\n"/etc/bunny-tidy-test.conf" = "files/tidy.conf"\n' >> bunny.toml
printf '\n[generations]\nkeep = 2\n' >> bunny.toml

# A snapshot is named after the second its switch began, so two switches in
# the same second clash ("File exists", December 24): one second apart.
change() { sleep 1; echo "switch $1" > files/tidy.conf; }
generations() { doas find /.snapshots -mindepth 1 -maxdepth 1 -type d -name 'bunny-[0-9]*' | wc -l; }

section "The setting is read"
change 0   # [files] needs its source to exist before bunny check
b check bunny.toml
status_is "a config with [generations] keep = 2 is fine" 0

section "Three switches, keeping 2"
change 1
ANSWERS='y' b switch bunny.toml
status_is "the first switch works" 0
change 2
ANSWERS='y' b apply bunny.toml
status_is "bunny apply is another name for switch" 0
expect "apply made the change" "bunny-tidy-test.conf"
change 3
ANSWERS='y' b switch bunny.toml
status_is "the third switch works" 0
expect "it says old generations went" "old generation(s)"
refuse "it never asks about it" "Remove them?"
n=$(generations)
[ "$n" -le 2 ] && pass "2 generations or fewer are left ($n)" || fail "2 generations or fewer are left" "$n are"

section "keep = 0 turns it off"
sed -i 's/^keep = 2$/keep = 0/' bunny.toml
before=$(generations)
change 4
ANSWERS='y' b switch bunny.toml
refuse "nothing is removed" "old generation(s)"
after=$(generations)
[ "$after" -gt "$before" ] && pass "the new generation is kept with the old ones ($before → $after)" \
    || fail "the new generation is kept with the old ones" "$before → $after"

section "bunny clean still asks"
b clean --keep 1
expect "clean shows the list first" "Old generations to remove (keeping the newest 1)"
[ "$(generations)" = "$after" ] && pass "no answer means nothing is removed" || fail "no answer means nothing is removed"

section "Disk space"
b status bunny.toml
avail=$(df -Pk / | awk 'NR==2 {print $4}')
used=$(df -Pk / | awk 'NR==2 {print $5}' | tr -d %)
if [ "$used" -ge 90 ] || [ "$avail" -lt 5000000 ]; then
    expect "a nearly full disk gets the warning" "⚠ The disk is"
else
    refuse "a disk with room gets no warning ($used% used)" "⚠ The disk is"
fi
look "bunny status's last lines: $(printf '%s' "$out" | tail -n 3 | tr '\n' ' ')"

doas rm -f /etc/bunny-tidy-test.conf
finish
