#!/bin/sh
# [flatpak] apps in bunny.toml: checked, planned, installed system-wide by
# bunny switch, and removed again once taken out of the list. Uses a real
# app from Flathub (mpv, on the freedesktop runtime: a few hundred MB), so
# it needs the VM's network and takes several minutes.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
app=io.mpv.Mpv

section "bunny check knows an app ID from a package name"
config_add flatpak 'apps = ["mpv"]'
b check bunny.toml
failed_with_error "a name that isn't an app ID is refused"
expect "it says why" '"mpv" in [flatpak] apps isn'"'"'t a Flatpak app ID.'
expect "and where to find the ID" "https://flathub.org"
sed -i 's/^apps = \["mpv"\]$/apps = ["'"$app"'"]/' bunny.toml
b check bunny.toml
status_is "the real ID is fine" 0

section "The plan"
b plan bunny.toml
status_is "plan works" 0
expect "Flatpak itself comes with the list" "sys-apps/flatpak   (from [flatpak]: installs the apps)"
expect "Flathub is added" "+ flathub (https://dl.flathub.org/repo/flathub.flatpakrepo)"
expect "the app is listed" "+ $app"
expect "for every user" "from flathub, for every user"
refuse "no panic" "panicked at"

section "Switching installs it"
# The plan, then emerge's list, then anything else it asks.
ANSWERS='y
y
y' b switch bunny.toml
status_is "the switch works" 0
expect "Flathub was added" "✓ Flatpak can now install apps from flathub."
expect "the app was installed" "✓ Installed $app (Flatpak)."
refuse "no Flatpak note at the end" "Couldn't install the Flatpak app"
if flatpak list --system --app --columns=application 2>/dev/null | grep -qx "$app"; then
    pass "flatpak lists it system-wide"
else
    fail "flatpak lists it system-wide" "$(printf '%s' "$out" | tail -n 8)"
fi
grep -qx "$app" /var/lib/bunny/flatpak-apps && pass "bunny recorded it" \
    || fail "bunny recorded it" "$(cat /var/lib/bunny/flatpak-apps 2>&1)"
look "The switch's Flatpak lines: $(printf '%s' "$out" | grep -A4 'Flatpak apps…' | tr '\n' ' ')"

section "Nothing more to do"
b plan bunny.toml
refuse "the app isn't planned again" "+ $app"
refuse "Flathub isn't added again" "+ flathub ("

section "Taking it out removes it"
sed -i 's/^apps = \["'"$app"'"\]$/apps = []/' bunny.toml
b plan bunny.toml
expect "the plan removes it" "- $app"
expect "under its heading" "Flatpak apps to remove (no longer in [flatpak] apps):"
expect "and says why" "bunny installed them, so it removes them"
ANSWERS='y
y
y' b switch bunny.toml
status_is "the switch works" 0
expect "it was removed" "✓ Removed $app (Flatpak)."
# Flatpak itself may have gone too (nothing in the list), so look at the folder.
if [ -e "/var/lib/flatpak/app/$app/current" ]; then
    fail "it's gone from /var/lib/flatpak" "/var/lib/flatpak/app/$app/current is still there"
else
    pass "it's gone from /var/lib/flatpak"
fi
grep -qx "$app" /var/lib/bunny/flatpak-apps && fail "bunny's record forgot it" \
    || pass "bunny's record forgot it"
finish
