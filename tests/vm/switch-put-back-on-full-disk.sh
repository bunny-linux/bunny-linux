#!/bin/sh
# A switch that can't write the package files puts everything back (PR #337).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
echo "app-misc/tmux -vim-syntax" | doas tee /etc/portage/package.use/mine >/dev/null
before_ls=$(ls /etc/portage/package.use)
before_md5=$(md5sum /var/lib/portage/world | cut -d' ' -f1)
before_toml=$(md5sum bunny.toml | cut -d' ' -f1)
# The world file can't be changed now (stands in for a full disk).
doas chattr +i /var/lib/portage/world

section "bunny add stops and puts things back"
ANSWERS=y b add --config bunny.toml tmux
expect "it says the world file couldn't be written" "Operation not permitted"
failed_with_error "it exits with an error"
if command -v tmux >/dev/null 2>&1; then fail "emerge never ran (tmux isn't installed)"; else pass "emerge never ran (tmux isn't installed)"; fi

section "Everything is as it was"
[ "$(md5sum bunny.toml | cut -d' ' -f1)" = "$before_toml" ] && pass "bunny.toml was put back" || fail "bunny.toml was put back" "it changed"
[ "$(ls /etc/portage/package.use)" = "$before_ls" ] && pass "package.use has the same files" || fail "package.use has the same files" "now: $(ls /etc/portage/package.use | tr '\n' ' ')"
grep -qx "app-misc/tmux -vim-syntax" /etc/portage/package.use/mine && pass "your own package.use file is untouched" || fail "your own package.use file is untouched"
[ "$(md5sum /var/lib/portage/world | cut -d' ' -f1)" = "$before_md5" ] && pass "the world file is unchanged" || fail "the world file is unchanged"

section "A normal add works afterwards"
doas chattr -i /var/lib/portage/world
# y at the plan, y at emerge's list (it asks again when the list has more
# than the plan, like tmux's libraries); no answer counts as no.
ANSWERS=$(printf 'y\ny') b add --config bunny.toml tmux
status_is "bunny add tmux works" 0
command -v tmux >/dev/null 2>&1 && pass "tmux is installed" || fail "tmux is installed"
finish
