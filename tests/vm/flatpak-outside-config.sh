#!/bin/sh
# Flatpak apps installed outside the config: `bunny status` lists them with
# where each came from (Flathub, a bundle file, a folder), and `bunny add
# --flatpak` keeps a Flathub one in the config without downloading it again.
# Installs Flatpak and one real app from Flathub (mpv, a few hundred MB with
# its runtime), so it needs the VM's network and takes several minutes. The
# bundle and the folder repository are built here, offline, from a tiny
# test runtime and app (no compiler needed).
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
app=io.mpv.Mpv
work="$HOME/flatpak-outside-test"

section "A package name isn't an app ID"
b add --flatpak vlc --config bunny.toml
failed_with_error "it's refused"
expect "it says why" '"vlc" isn'"'"'t a Flatpak app ID.'
expect "and how to add a package instead" "bunny add vlc"
expect "nothing changed" "Nothing was changed."

section "Flatpak itself, and apps installed outside bunny"
# The plan, then emerge's list, then anything else it asks.
ANSWERS='y
y
y' b add sys-apps/flatpak --config bunny.toml
status_is "Flatpak installs" 0
if ! command -v flatpak >/dev/null; then
    fail "flatpak is there" "$(printf '%s' "$out" | tail -n 12)"
    finish
fi
doas flatpak remote-add --system --if-not-exists flathub \
    https://dl.flathub.org/repo/flathub.flatpakrepo
doas flatpak install --system --noninteractive flathub "$app" >/dev/null 2>&1 \
    && pass "$app installed from Flathub by hand" \
    || fail "$app installed from Flathub by hand" "flatpak install failed (network?)"

# A tiny runtime and two apps on it: one exported to a folder repository,
# one packed into a bundle file.
rm -rf "$work" && mkdir -p "$work" && cd "$work" || exit 1
mkdir -p rt/files rt/usr
printf '[Runtime]\nname=org.bunnytest.Platform\nruntime=org.bunnytest.Platform/x86_64/1\nsdk=org.bunnytest.Platform/x86_64/1\n' >rt/metadata
flatpak build-export --runtime repo rt 1 >/dev/null 2>&1
for name in Hello Bundled; do
    mkdir -p "$name/files/bin" "$name/export"
    printf '[Application]\nname=org.bunnytest.%s\nruntime=org.bunnytest.Platform/x86_64/1\nsdk=org.bunnytest.Platform/x86_64/1\ncommand=hello\n' "$name" >"$name/metadata"
    printf '#!/bin/sh\necho hi\n' >"$name/files/bin/hello"
    chmod +x "$name/files/bin/hello"
done
flatpak build-export repo Hello stable >/dev/null 2>&1
flatpak build-export repo2 Bundled stable >/dev/null 2>&1
flatpak build-bundle repo2 bundled.flatpak org.bunnytest.Bundled stable >/dev/null 2>&1
doas flatpak remote-add --system --no-gpg-verify --if-not-exists bunnytest "file://$work/repo"
doas flatpak install --system --noninteractive bunnytest org.bunnytest.Platform org.bunnytest.Hello >/dev/null 2>&1
doas flatpak install --system --noninteractive --bundle "$work/bundled.flatpak" >/dev/null 2>&1
cd "$HOME" || exit 1
flatpak list --system --app --columns=application,origin | grep -q '^org.bunnytest.Bundled' \
    && pass "the bundle is installed" \
    || fail "the bundle is installed" "$(flatpak list --system --app --columns=application,origin 2>&1)"
look "Flatpak's own view: $(flatpak list --system --app --columns=application,origin | tr '\n' ' ')"

section "bunny status says where each came from"
b status bunny.toml
expect "a Flatpak line" "· Flatpak       3 apps not in your config (installed outside bunny)"
expect "the Flathub app" "From flathub: $app"
expect "one command keeps it" "To keep it in your config:"
if printf '%s\n' "$out" | sed 's/^ *//' | grep -qxF "bunny add --flatpak $app"; then
    pass "the command is on a line of its own"
else
    fail "the command is on a line of its own" "$(printf '%s' "$out" | grep -A2 'To keep it in')"
fi
expect "the bundle is explained" "org.bunnytest.Bundled was installed from a file."
expect "it won't update" "It won't update"
expect "the folder repository is explained" "org.bunnytest.Hello comes from a folder on this computer"
refuse "no keep command for the bundle" "bunny add --flatpak org.bunnytest.Bundled"
refuse "no panic" "panicked at"
look "The Flatpak line: $(printf '%s' "$out" | sed -n '/· Flatpak/,/^[✓⚠✗·] [A-Z]/p' | tr '\n' ' ')"

section "A bundle can't be kept in the config"
cp bunny.toml bunny.toml.before
b add --flatpak org.bunnytest.Bundled --config bunny.toml
failed_with_error "it's refused"
expect "it says why" "org.bunnytest.Bundled was installed from a file."
expect "nothing changed" "Nothing was changed."
cmp -s bunny.toml bunny.toml.before && pass "bunny.toml is unchanged" \
    || fail "bunny.toml is unchanged" "$(diff bunny.toml.before bunny.toml)"

section "Keeping the Flathub app"
ANSWERS='y
y
y' b add --flatpak "$app" --config bunny.toml
status_is "it works" 0
expect "nothing is downloaded" "$app is already installed, so nothing is downloaded."
refuse "it isn't installed again" "Installing $app"
grep -q "\"$app\"" bunny.toml && pass "it's in [flatpak] apps" \
    || fail "it's in [flatpak] apps" "$(cat bunny.toml)"
if grep -qx "$app" /var/lib/bunny/flatpak-apps 2>/dev/null; then
    fail "it stays yours (not in bunny's record)" "/var/lib/bunny/flatpak-apps lists it"
else
    pass "it stays yours (not in bunny's record)"
fi
flatpak list --system --app --columns=application | grep -qx "$app" \
    && pass "it's still installed" || fail "it's still installed" "flatpak doesn't list it"
b status bunny.toml
refuse "status no longer lists it" "From flathub: $app"
expect "the bundle is still listed" "org.bunnytest.Bundled was installed from a file."

section "Tidying up"
doas flatpak uninstall --system --noninteractive org.bunnytest.Bundled org.bunnytest.Hello org.bunnytest.Platform >/dev/null 2>&1
doas flatpak remote-delete --system --force bunnytest >/dev/null 2>&1
rm -rf "$work"
pass "test apps removed"
finish
