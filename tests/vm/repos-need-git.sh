#!/bin/sh
# Repositories need git: the warning, the eselect-repository note, and
# repositories added outside bunny in bunny status.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config

section "Repositories listed, git not in packages"
sed -i '/"dev-vcs\/git"/d' bunny.toml
# repositories must sit above the first [section]: put it at the top.
{ echo 'repositories = ["guru"]'; cat bunny.toml; } > bunny.new && mv bunny.new bunny.toml
b check bunny.toml
status_is "it's a warning, not a failure" 0
expect "it warns" "lists guru, but git isn't in \`packages\`"
expect "it says the fix" "bunny add dev-vcs/git"

section "With git in packages"
sed -i 's/^packages = \[/packages = [\n    "dev-vcs\/git",/' bunny.toml
b check bunny.toml
refuse "no warning" "git isn't in"

section "eselect-repository"
b add --config bunny.toml app-eselect/eselect-repository
expect "it says you don't need it" "you don't need eselect-repository"

section "A repository added outside bunny"
doas mkdir -p /etc/portage/repos.conf
printf '[testoverlay]\nlocation = /var/db/repos/testoverlay\nsync-type = git\nsync-uri = https://example.invalid/x.git\n' | doas tee /etc/portage/repos.conf/eselect-test.conf >/dev/null
b status bunny.toml
expect "status lists it" "not in your config: testoverlay (added outside bunny)"
expect "and says how to keep it" "bunny repo add testoverlay"
doas rm -f /etc/portage/repos.conf/eselect-test.conf
finish
