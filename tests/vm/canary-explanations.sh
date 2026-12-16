#!/bin/sh
# The canary's new "Explaining the common refusals" checks (tools/canary.sh)
# run weekly on GitHub against the newest Portage; this runs two of them on
# the test VM's own Portage: a masked package and a needed feature change.
# bunny must explain each, not say it doesn't recognise the message.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

doas mkdir -p /etc/portage/package.mask /etc/portage/package.use

section "A package blocked on purpose"
echo "app-misc/tmux" | doas tee /etc/portage/package.mask/zz-canary >/dev/null
emerge --pretend --color=n app-misc/tmux >masked.txt 2>&1
doas rm -f /etc/portage/package.mask/zz-canary
b explain masked.txt
refuse "bunny recognises it" "doesn't recognise"
expect "it says the package is masked" "masked"

section "A feature something needs, turned off here"
echo "app-misc/tmux -debug" | doas tee /etc/portage/package.use/zz-canary >/dev/null
emerge --pretend --color=n "app-misc/tmux[debug]" >use.txt 2>&1
doas rm -f /etc/portage/package.use/zz-canary
b explain use.txt
refuse "bunny recognises it" "doesn't recognise"
expect "it names the feature to turn on" "features turned on"
finish
