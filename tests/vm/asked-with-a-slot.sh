#!/bin/sh
# A package asked for with a slot (`www-client/firefox:rapid`, roadmap fix
# 52): the install list puts it first, as what you asked for, instead of
# among the packages the others need. Every question gets a no, so nothing
# is installed.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# The first question applies bunny's own settings; the next one is the
# install list's.
ask_for() {
    cp "$HOME/bunny.toml.before" "$HOME/bunny.toml"
    sed -i "s|^packages = \[|packages = [\n    \"$1\",|" bunny.toml
    ANSWERS="$(printf 'y\nn')" b switch bunny.toml
    refuse "no panic" "panicked at"
    list=$(printf '%s\n' "$out" | sed -n '/^emerge will install/,/Install these/p')
}

# Whether $1 is in emerge's list, above "And … packages it needs".
is_first() {
    printf '%s\n' "$list" | sed '/^  And [0-9]* package/,$d' \
        | grep -qE "^ +\+ $1 "
}

config
cp bunny.toml bunny.toml.before
tree_there() { ls -d /var/db/pkg/app-text/tree-* >/dev/null 2>&1; }
if tree_there; then look "app-text/tree is already on this VM, so the checks below can fail"; fi

section "Without a slot, to compare"
ask_for "app-text/tree"
if is_first "app-text/tree"; then pass "it's at the top of the list"
else fail "it's at the top of the list" "$list"; fi

section "With a slot"
ask_for "app-text/tree:0"
if is_first "app-text/tree"; then pass "it's at the top of the list too"
else fail "it's at the top of the list too" "$list"; fi

section "One that needs others, with a ready-made version"
# LibreOffice has a -bin package and needs plenty of others.
ask_for "app-office/libreoffice:0"
if printf '%s\n' "$out" | grep -q "these settings need to change"; then
    look "LibreOffice needs settings first on this VM, so its list wasn't reached"
elif [ -z "$list" ]; then
    look "No list for LibreOffice on this VM: $(printf '%s\n' "$out" | tail -n 3)"
else
    if is_first "app-office/libreoffice"; then pass "it's above the packages it needs"
    else fail "it's above the packages it needs" "$list"; fi
fi

# failure case: a slot that doesn't exist stops before anything is installed
section "A slot that doesn't exist"
ask_for "app-text/tree:nonsense"
failed_with_error "bunny stops"
refuse "and doesn't offer to install it" "Install these?"

section "Nothing was installed"
if tree_there; then fail "app-text/tree isn't installed" "it is"
else pass "app-text/tree isn't installed"; fi
finish
