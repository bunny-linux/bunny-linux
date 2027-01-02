#!/bin/sh
# When bunny names a setting to change (the switch for prebuilt packages,
# `admins`, Flatpak itself, Wi-Fi's iwd), it shows the line to write, and that
# line works when it's pasted where bunny says.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
# shellcheck disable=SC2016 # the ` in the texts are bunny's own
. "$HOME/lib.sh"

# Pastes the line $2 right after the [ of the list $1, as bunny says.
paste_into() {
    awk -v start="$1 = [" -v line="$2" '
        index($0, start) == 1 { print start; print line; $0 = substr($0, length(start) + 1) }
        { print }
    ' "$file" > pasted.toml && mv pasted.toml "$file"
}

# Like expect, for a sentence bunny may have wrapped over two lines.
expect_sentence() {
    if printf '%s' "$out" | tr -s '\n ' '  ' | grep -qF -- "$2"; then pass "$1"
    else fail "$1" "expected to see: $2"; show; fi
}

# A made-up computer: no admins, no Wi-Fi program, and a Flatpak app you
# installed yourself. bunny only reads it.
computer="$HOME/lines-computer"
rm -rf "$computer"
mkdir -p "$computer/etc/portage" "$computer/var/lib/portage" \
    "$computer/sys/class/net/wlan0/wireless" \
    "$computer/var/lib/flatpak/app/com.example.App/x86_64/stable" \
    "$computer/var/db/pkg/sys-apps/flatpak-1.16.0"
ln -s x86_64/stable "$computer/var/lib/flatpak/app/com.example.App/current"
printf 'root:x:0:0:root:/root:/bin/sh\nyou:x:1000:1000::/home/you:/bin/sh\n' > "$computer/etc/passwd"
printf 'root:x:0:root\nwheel:x:10:\n' > "$computer/etc/group"
echo sys-apps/flatpak > "$computer/var/lib/portage/world"
file="$HOME/lines.toml"

section "Prebuilt packages"
echo 'FEATURES="getbinpkg binpkg-request-signature"' > "$computer/etc/portage/make.conf"
printf '[build]\nfeatures = ["parallel-fetch"]\n' > "$file"
b plan --root "$computer" "$file"
status_is "plan works" 0
refuse "no panic" "panicked at"
expect "it says they stop" "Prebuilt packages: OFF."
expect_sentence "where the line goes" 'right after the `[` of `features` under [build]:'
expect "the line" '        "getbinpkg",'
look "how it reads: $(printf '%s\n' "$out" | sed -n '/Prebuilt packages: OFF/,/"getbinpkg",/p' | tr '\n' '|')"
paste_into features '"getbinpkg",'
b plan --root "$computer" "$file"
status_is "plan works with the line pasted" 0
refuse "they don't stop any more" "Prebuilt packages: OFF."
expect "the signature check has its own line" '        "binpkg-request-signature",'
paste_into features '"binpkg-request-signature",'
b plan --root "$computer" "$file"
refuse "and stays on with it" "no longer be checked"

# failure case: a switch that would leave nobody an admin is still refused,
# and pasting bunny's line is the way out.
section "Nobody would be an admin"
printf '[security]\nprivilege = "doas"\n' > "$file"
b plan --root "$computer" "$file"
expect "the plan refuses it" "would lock you out"
expect_sentence "where the line goes" 'right under the line `[security]`:'
expect "the line" '    admins = ["<your user name>"]'
look "how it reads: $(printf '%s\n' "$out" | sed -n '/would lock you out/,/admins = /p' | tr '\n' '|')"
sed -i '/^\[security\]/a admins = ["<your user name>"]' "$file"
b plan --root "$computer" "$file"
expect "pasted without your name in it: still refused" "would lock you out"
sed -i 's/<your user name>/you/' "$file"
b plan --root "$computer" "$file"
status_is "plan works" 0
refuse "with your name, it goes on" "would lock you out"
# An empty list is there already: a second `admins` would be a mistake.
printf '[security]\nprivilege = "doas"\nadmins = []\n' > "$file"
b plan --root "$computer" "$file"
expect_sentence "an empty list gets the name in it" 'right after the `[` of `admins` under [security]:'

section "Flatpak leaves, and an app still needs it"
printf 'packages = [\n]\n' > "$file"
b plan --root "$computer" "$file"
expect "the plan warns" "Flatpak itself (sys-apps/flatpak) leaves"
expect "the line" '    "sys-apps/flatpak",'
paste_into packages '"sys-apps/flatpak",'
b plan --root "$computer" "$file"
status_is "plan works" 0
refuse "with the line, it stays" "Flatpak itself (sys-apps/flatpak) leaves"

section "Wi-Fi without iwd"
printf 'packages = [\n]\n' > "$file"
b wifi --root "$computer" --config "$file"
failed_with_error "it stops"
expect "the package's line" '    "net-wireless/iwd",'
expect "the service's list" '    services = ['
look "how it reads: $(printf '%s\n' "$out" | tr '\n' '|')"
paste_into packages '"net-wireless/iwd",'
{ printf 'services = [\n    "iwd",\n]\n'; cat "$file"; } > pasted.toml && mv pasted.toml "$file"
b check "$file"
status_is "the pasted lines are a good config" 0
b wifi --root "$computer" --config "$file"
refuse "nothing more to write" "add th"
expect "only the switch is left" 'run `bunny switch`'

rm -rf "$computer" "$file"
finish
