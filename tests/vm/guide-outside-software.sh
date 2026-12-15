#!/bin/sh
# Guide: software that isn't in Gentoo (PR #328). Checks the AppImage recipe.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
mkdir -p ~/Applications && cd ~/Applications || exit 1

section "An AppImage on a fresh install"
if ! curl -fsSLO https://github.com/neovim/neovim/releases/latest/download/nvim-linux-x86_64.appimage; then
    fail "download the Neovim AppImage" "no network in the VM?"; finish
fi
chmod +x nvim-linux-x86_64.appimage
first=$(./nvim-linux-x86_64.appimage --version 2>&1)
if printf '%s' "$first" | grep -q "No suitable fusermount binary found"; then
    pass "it fails with the fusermount message the page shows in step 4"
elif printf '%s' "$first" | grep -q "libfuse.so.2"; then
    pass "it fails with the libfuse.so.2 message the page shows in step 4"
elif printf '%s' "$first" | grep -q "^NVIM"; then
    look "it ran without FUSE 2, so the page's example should change (tell Claude)"
else
    fail "it fails the way the page says" "$(printf '%s' "$first" | head -3)"
fi

section "The page's fix"
cd "$HOME" || exit 1
# Two answers: the plan, then emerge's list ("Install these?"), as the page says.
ANSWERS='y
y' b add --config bunny.toml sys-fs/fuse:0
status_is "bunny add sys-fs/fuse:0 works" 0
refuse "it didn't stop at a question" "Nothing was changed."
command -v fusermount >/dev/null && pass "fusermount is installed" \
    || fail "fusermount is installed" "$(printf '%s' "$out" | tail -n 5)"
grep -q '"sys-fs/fuse:0"' bunny.toml && pass "it's in bunny.toml" || fail "it's in bunny.toml"
~/Applications/nvim-linux-x86_64.appimage --version 2>&1 | grep -q '^NVIM' \
    && pass "the AppImage runs now" || fail "the AppImage runs now"
look "The page itself reads well? Open it with mdbook serve (PR's manual steps)"
finish
