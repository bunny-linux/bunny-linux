#!/bin/sh
# On a preview install, `bunny update` updates bunny itself: it asks the
# repository which commit is newest and rebuilds bunny when this one is
# older. The test VM's bunny is a release, and building the preview needs
# Rust (too long for a test), so a stand-in system (--root, where commands
# are only printed) has the preview's package entry; asking the repository
# is real, over the VM's network.
# If the VM can't reach the repository, the test checks that case instead:
# bunny says it couldn't ask and rebuilds nothing on a guess.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

r="$HOME/preview-root"
rm -rf "$r"
mkdir -p "$r/var/db/pkg/app-admin/bunny-9999" "$r/usr/share/bunny" "$r/etc/bunny"
printf 'packages = ["app-admin/bunny"]\n' > "$r/etc/bunny/bunny.toml"

newest=$(timeout 30 git ls-remote https://github.com/bunny-linux/bunny-linux.git refs/heads/main 2>/dev/null | cut -f1)
if [ "${#newest}" = 40 ]; then
    pass "the VM can ask the repository for the newest commit"
else
    look "The VM couldn't reach GitHub (git ls-remote gave '${newest}'), so only the no-network case is tested"
fi
short=$(printf '%s' "$newest" | cut -c1-7)

section "An older preview: bunny is rebuilt too"
echo "1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" > "$r/usr/share/bunny/commit"
b update --root "$r" --yes "$r/etc/bunny/bunny.toml"
status_is "the update works" 0
refuse "no panic" "panicked at"
expect "it says bunny is a preview build" "bunny itself is a preview build"
if [ "${#newest}" = 40 ]; then
    expect "it names both commits before asking" "yours: 1111111, newest: $short"
    expect "it says bunny is rebuilt too" "so bunny is rebuilt too"
    expect "it rebuilds after everything else" "Rebuilding bunny itself from its newest code"
    expect "with emerge, for the preview's package" "emerge --oneshot --quiet-build =app-admin/bunny-9999"
    world=$(printf '%s\n' "$out" | grep -n '@world' | head -n 1 | cut -d: -f1)
    own=$(printf '%s\n' "$out" | grep -n 'bunny-9999' | tail -n 1 | cut -d: -f1)
    if [ -n "$world" ] && [ -n "$own" ] && [ "$own" -gt "$world" ]; then
        pass "bunny's rebuild comes after the system's update"
    else
        fail "bunny's rebuild comes after the system's update" "@world on line ${world:-none}, bunny on line ${own:-none}"
    fi
else
    expect "it says it couldn't ask, and leaves bunny" "couldn't ask for the newest code"
    refuse "nothing is rebuilt on a guess" "emerge --oneshot --quiet-build =app-admin/bunny-9999"
fi

section "Already the newest: left as it is"
if [ "${#newest}" = 40 ]; then
    echo "$newest" > "$r/usr/share/bunny/commit"
    b update --root "$r" --yes "$r/etc/bunny/bunny.toml"
    expect "it says so" "It's already the newest ($short)"
    refuse "bunny isn't rebuilt" "bunny-9999"
fi

section "The commit isn't recorded: rebuilt once, to be sure"
rm -f "$r/usr/share/bunny/commit"
b update --root "$r" --yes "$r/etc/bunny/bunny.toml"
if [ "${#newest}" = 40 ]; then
    expect "it says why" "isn't recorded"
    expect "and rebuilds" "emerge --oneshot --quiet-build =app-admin/bunny-9999"
fi

section "A release isn't a preview"
rm -rf "$r/var/db/pkg/app-admin/bunny-9999"
mkdir -p "$r/var/db/pkg/app-admin/bunny-bin-0.2.0"
b update --root "$r" --yes "$r/etc/bunny/bunny.toml"
status_is "the update works" 0
refuse "nothing about a preview" "preview build"
refuse "and no rebuild" "bunny-9999"

rm -rf "$r"
finish
