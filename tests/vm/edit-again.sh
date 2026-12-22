#!/bin/sh
# needs: spare-disk
# "Edit it again?" says what no does, and does it (roadmap fix 34). It used
# to say "(no keeps the starter settings that work)" everywhere, which was
# only true for one of the three places it's asked:
#   - --new-config: no stops, and the file keeps your edits and the mistake;
#   - --edit with the starter config, before the install: no stops the
#     install before anything is erased, and the temporary file keeps them;
#   - --edit with your own --config, inside the new system: no puts the
#     config back as it was before the edit and goes on (unit tests only:
#     it needs a full install).
# Also: no answer at all (the end of the input, or Ctrl+C) counts as no; it
# used to open the editor again forever.
# failure case: an editor that leaves a mistake, then n, then no input at all: bunny stops with the file as saved and nothing erased, instead of looping or promising settings it doesn't keep
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

dir=$(mktemp -d)
# An "editor" that leaves a mistake in the file each time it opens it.
printf '#!/bin/sh\necho "this is = = broken" >>"$1"\n' >"$dir/break.sh"
chmod +x "$dir/break.sh"
chmod 755 "$dir"
cd "$dir" || exit 1

section "--new-config: a mistake left, then n"
export EDITOR="$dir/break.sh"
ANSWERS=$(printf '1\nn') b install --new-config mine.toml --user you --hostname laptop --licenses firmware
failed_with_error "it stops"
expect "the question says what no does" "Edit it again? (no stops here; the file keeps your edits and the mistake) [Y/n]"
refuse "it no longer promises the starter settings" "keeps the starter settings"
expect "it says nothing was installed or erased" "Nothing was installed or erased."
expect "it says the file keeps your changes" "keeps your changes"
expect "it names the check to run next" "bunny install --dry-run --config mine.toml"
if grep -q "this is = = broken" mine.toml; then
    pass "the file is as you saved it (your edit, mistake included)"
else
    fail "the file is as you saved it (your edit, mistake included)" "$(cat mine.toml | tail -n 3)"
fi
if [ "$(grep -c "this is = = broken" mine.toml)" = 1 ]; then
    pass "the editor opened once: n didn't open it again"
else
    fail "the editor opened once: n didn't open it again"
fi

section "--new-config: a mistake left, and no answer at all"
# Only the programs question is answered; the end of the input comes at
# "Edit it again?". It used to count as yes and open the editor forever, so
# the time limit is the failure.
out=$(printf '1\n' | timeout 120 "$BUNNY" install --new-config quiet.toml --user you --hostname laptop --licenses firmware 2>&1)
code=$?
if [ "$code" = 124 ]; then
    fail "no answer counts as no (it stops)" "still running after 2 minutes: the editor kept opening ($(grep -c "this is = = broken" quiet.toml) times)"
else
    failed_with_error "no answer counts as no (it stops)"
    expect "with the same words as n" "Nothing was installed or erased."
fi

section "--edit before the install: a mistake left, then n"
if [ ! -b /dev/vdb ]; then
    look "No spare disk (/dev/vdb) in this VM, so the --edit install was skipped: run it with tools/test-prs.sh"
else
    before=$(doas sh -c 'lsblk -rno NAME /dev/vdb' | tr '\n' ' ')
    # The answers: n to "Edit it again?", then the password (read after the
    # edit). doas starts with a clean environment, so EDITOR goes in by env.
    out=$(printf 'n\nbunny-test-pw-1\n' | timeout 600 doas env EDITOR="$dir/break.sh" "$BUNNY" install --disk /dev/vdb --yes --no-encrypt --user tester --hostname edited --timezone UTC --keymap us --licenses free --password-stdin --edit 2>&1)
    code=$?
    if [ "$code" = 124 ]; then
        fail "the install stops at n" "still running after 10 minutes"
    else
        failed_with_error "the install stops at n"
    fi
    expect "the question says what no does" "Edit it again? (no stops here; the file keeps your edits and the mistake) [Y/n]"
    expect "it says nothing was installed or erased" "Nothing was installed or erased."
    expect "it names the file your edits are in" "bunny-install-config/bunny.toml"
    after=$(doas sh -c 'lsblk -rno NAME /dev/vdb' | tr '\n' ' ')
    if [ "$before" = "$after" ]; then
        pass "the spare disk wasn't touched ($after)"
    else
        fail "the spare disk wasn't touched" "before: $before; after: $after"
    fi
    kept=$(printf '%s' "$out" | grep -o '/[^ ]*bunny-install-config/bunny.toml' | head -n 1)
    if [ -n "$kept" ] && doas grep -q "this is = = broken" "$kept"; then
        pass "the temporary file keeps your edit ($kept)"
    else
        fail "the temporary file keeps your edit" "file: ${kept:-not named}"
    fi
    if printf '%s' "$out" | grep -q "Writing your config\|Partitioning\|Erasing"; then
        fail "no install step started" "$(printf '%s' "$out" | grep "Writing your config\|Partitioning\|Erasing" | head -n 2)"
    else
        pass "no install step started"
    fi
fi

cd "$HOME" || exit 1
rm -rf "$dir"

look "Read the Guide's \"Write your config before installing\": the two \"If you see this\" boxes and the paragraph on --edit with your own config"
finish
