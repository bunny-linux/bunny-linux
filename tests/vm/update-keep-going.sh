#!/bin/sh
# bunny update keeps going when one package fails, and says which (PR #338).
# needs: file tests/vm/helpers/update-retry.sh
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
. "$HOME/update-retry.sh"
config
# Make tmux fail to compile: a compiler flag that doesn't exist, only for tmux.
doas mkdir -p /etc/portage/env /etc/portage/package.env
echo 'CFLAGS="-O2 -fthis-flag-does-not-exist"' | doas tee /etc/portage/env/broken.conf >/dev/null
echo 'app-misc/tmux broken.conf' | doas tee /etc/portage/package.env/broken >/dev/null
sed -i '/^packages = \[/a\  "app-misc/tmux",\n  "app-misc/screen",' bunny.toml
printf '\n[pkg."app-misc/tmux"]\nprebuilt = false\n' >> bunny.toml

section "The plan"
b plan bunny.toml
expect "tmux is in it" "app-misc/tmux"
expect "screen is in it" "app-misc/screen"

section "The update keeps going past tmux"
# A mirror caught changing makes bunny refuse the download (rightly); the
# helper waits and tries again, and says "not tested" if it never settles.
update_until_mirror_settles "$(printf 'y\ny')" bunny.toml
if [ "$mirror_settled" = no ]; then
    not_tested_mirror "keeping going past a failed package (tmux)"
    finish
fi
expect "it counts what was held back" "held back"
expect "it names tmux" "app-misc/tmux"
expect "it points to the build log" "build.log"
command -v screen >/dev/null 2>&1 && pass "screen got installed anyway" || fail "screen got installed anyway"
command -v tmux >/dev/null 2>&1 && fail "tmux isn't installed" "it is" || pass "tmux isn't installed"
# Under [packages], which has the versions: [use] names screen too, with the
# flags it was built with.
if sed -n '/^\[packages\]$/,/^\[/p' bunny.lock | grep -q '^"app-misc/screen" = "'; then
    pass "screen is in the lock"
else
    fail "screen is in the lock" "$(grep -n 'app-misc/screen' bunny.lock 2>&1)"
fi
log=$(printf '%s' "$out" | grep -o '/var/tmp/portage/app-misc/tmux-[^ ]*/temp/build.log' | head -1)
# The broken flag stops tmux's configure script, which only says "C compiler
# cannot create executables" in build.log; the flag itself is in config.log,
# in the same package's build folder. Either shows bunny named the right one.
if [ -n "$log" ] && doas grep -rqs -e 'this-flag-does-not-exist' \
    -e 'cannot create executables' "${log%/temp/build.log}"; then
    pass "the log it points to is tmux's failed build"
else
    fail "the log it points to is tmux's failed build" "log: ${log:-none named}"
fi
finish
