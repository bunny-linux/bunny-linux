#!/bin/sh
# needs: file README.md
# shellcheck disable=SC2154
# The README's "Someday" section: where Bunny Linux could go, as a dream and
# not a promise. bunny itself is unchanged. This checks the section says so
# and that bunny still plans as before.
. "$HOME/lib.sh"

section "The README's \"Someday\" section"
someday=$(sed -n '/^## Someday$/,/^## Documentation$/p' "$HOME/README.md")
for words in "Gentoo does the heavy lifting" "a dream, not a promise" "There are no dates"; do
    if printf '%s\n' "$someday" | grep -q "$words"; then
        pass "it says \"$words\""
    else
        fail "it says \"$words\""
    fi
done

section "bunny is unchanged"
config
b plan bunny.toml
status_is "bunny plan still works" 0
refuse "no panic" "panicked at"

look "README, \"Someday\": does it read like you?"

finish
