#!/bin/sh
# Guide only: "Install Bunny Linux" split into one short main path and four
# pages of their own (making the USB, SSH, writing your config first, if the
# install goes wrong). bunny is unchanged; this checks that what the new
# "Write your config before installing" page says bunny prints is what it
# prints, and that every install option its table names exists.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"

section "Write your config before installing, step 1"
dir=$(mktemp -d)
# An "editor" that changes nothing, so the check after it runs unattended.
printf '#!/bin/sh\nexit 0\n' >"$dir/keep.sh"
# One that leaves a mistake in the file, for the page's "If you see this".
printf '#!/bin/sh\necho "this is = = broken" >>"$1"\n' >"$dir/break.sh"
chmod +x "$dir/keep.sh" "$dir/break.sh"
cd "$dir" || exit 1

# Licences given as an option; 1 (ready-made) to the programs question.
export EDITOR="$dir/keep.sh"
ANSWERS='1' b install --new-config bunny.toml --user you --hostname laptop --licenses firmware
status_is "--new-config finishes" 0
expect "it says nothing is erased" "Nothing is erased now."
expect "it says it wrote the file (the page: ✓ Wrote bunny.toml.)" "✓ Wrote bunny.toml."
expect "it checks the file after the editor closes" "✓ The config looks good."
expect "it names step 2's command" "bunny install --dry-run --config bunny.toml"
expect "it names step 3's command" "bunny install --config bunny.toml"
if [ -s bunny.toml ]; then pass "bunny.toml is there"; else fail "bunny.toml is there"; fi

# The page: "it never writes over a file".
ANSWERS='1' b install --new-config bunny.toml --user you --hostname laptop --licenses firmware
failed_with_error "a second --new-config with the same name stops"
expect "it says the file is already there" "already exists, so bunny didn't write over it"

section "Write your config before installing: a mistake in the file"
# 1 to the programs question, then n to "Edit it again?".
export EDITOR="$dir/break.sh"
ANSWERS=$(printf '1\nn') b install --new-config broken.toml --user you --hostname laptop --licenses firmware
failed_with_error "answering n with a mistake left stops"
expect "the message names the file" "broken.toml"
expect "and the line" "line"
expect "it asks to edit again (the page quotes this question)" "Edit it again? (no keeps the starter settings that work) [Y/n]"
expect "it ends as the page says" "The config still has problems"
if grep -q "this is = = broken" broken.toml; then
    look "As the page says for bunny 0.2.0: answering n leaves the mistake in the file, although the question says it keeps the starter settings (a fix on the roadmap's list)"
else
    look "Answering n no longer leaves the mistake in the file: update the \"If you see this\" box on Write your config before installing"
fi

section "Every option the page's table names exists"
b install --help
status_is "bunny install --help runs" 0
for option in --swap --no-zram --hibernate --no-encrypt --licenses --compile-all \
    --home-disk --edit --new-config --config --editor --dry-run --verbose; do
    expect "bunny install has $option" "$option"
done

cd "$HOME" || exit 1
rm -rf "$dir"

look "Read the new pages: Install Bunny Linux (the main path), and under it Make the install USB drive, Install from another computer (SSH), Write your config before installing, If the install goes wrong"
finish
