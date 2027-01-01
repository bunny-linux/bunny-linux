#!/bin/sh
# Which note.txt? (roadmap 19, right after part 1): `bunny rewind note.txt`
# means the one in the folder you're in. When that one has no earlier
# versions, bunny lists the same name in your other folders as commands to
# paste, never one in another person's folder, and it never picks one.
# failure case: a name that's nowhere, and a home folder with too many folders to look through: bunny stops after a moment and still lists the near ones
# shellcheck disable=SC2154,SC2034 # $out and $code are lib.sh's
. "$HOME/lib.sh"

other=/home/bunny-test-other
trap 'doas rm -rf "$other"' EXIT

if [ "$(stat -f -c %T /home)" != btrfs ] || [ "$(stat -c %i /home)" != 256 ]; then
    fail "/home is its own btrfs subvolume, as on a Bunny install" "it isn't, so no earlier version can be taken and nothing here was tested"
    finish
fi

# Taking one by hand needs no service and no config.
take() {
    sleep 2 # their names are a second apart
    out=$(doas "$BUNNY" rewind --now 2>&1); code=$?
    status_is "an earlier version is taken" 0
}

mkdir -p "$HOME/Documents" "$HOME/My files" "$HOME/third" "$HOME/before" "$HOME/after"
echo "in Documents" > "$HOME/Documents/note.txt"
echo "in My files" > "$HOME/My files/note.txt"
echo "moved later" > "$HOME/before/moved.txt"
# Another person's, readable by everyone, so only bunny's rule leaves it out.
doas mkdir -p "$other"
echo "someone else's" | doas tee "$other/note.txt" >/dev/null
doas chmod -R a+rX "$other"
take
mv "$HOME/before/moved.txt" "$HOME/after/moved.txt"
take

# ---------------------------------------------------------------------------
section "The same name in two folders, asked for from a third"
cd "$HOME/third" || exit 1
b rewind note.txt
status_is "bunny rewind works" 0
expect "it says which file it looked for" "No earlier versions of $HOME/third/note.txt were kept."
expect "it says the name is elsewhere" "The same name is elsewhere in your home folder."
expect "it lists the one in Documents" "  bunny rewind $HOME/Documents/note.txt"
expect "and the one in a folder with a space, in quotes" "  bunny rewind '$HOME/My files/note.txt'"
refuse "not the other person's" "$other"
refuse "it saw every folder, so it doesn't say there may be more" "There may be more"
if [ -z "$(ls -A "$HOME/third")" ]; then pass "it brought nothing back by itself"; else
    fail "it brought nothing back by itself" "$(ls -A "$HOME/third")"
fi
look "how it reads: $(printf '%s' "$out" | tr '\n' '|')"

# Paste the line with the space, as a person would.
line=$(printf '%s\n' "$out" | sed -n "s/^  bunny \(rewind '.*'\)$/\1/p" | head -n 1)
eval "b $line"
status_is "the pasted line works" 0
expect "and finds that one" "Earlier versions of $HOME/My files/note.txt (1):"

# ---------------------------------------------------------------------------
section "In the folder it's in, the name is enough"
cd "$HOME/Documents" || exit 1
b rewind note.txt
expect "the first line gives the full path" "Earlier versions of $HOME/Documents/note.txt (1):"
refuse "and it doesn't look anywhere else" "The same name"

# ---------------------------------------------------------------------------
section "A file that was moved"
b rewind "$HOME/before/moved.txt"
expect "its older versions are under its old path" "Earlier versions of $HOME/before/moved.txt (1):"
cd "$HOME/third" || exit 1
b rewind moved.txt
expect "from elsewhere, it lists where the file is now" "  bunny rewind $HOME/after/moved.txt"
refuse "not where it was: only the newest one is looked through" "$HOME/before/moved.txt"

# ---------------------------------------------------------------------------
section "A name that's nowhere (failure case)"
b rewind bunny-test-no-such-name.txt
status_is "bunny rewind works" 0
expect "it says there are none" "No earlier versions of $HOME/third/bunny-test-no-such-name.txt were kept."
refuse "it offers no other folder" "The same name"
refuse "no panic" "panicked at"

# ---------------------------------------------------------------------------
section "Too many folders to look through (failure case)"
mkdir "$HOME/many"
(cd "$HOME/many" && seq 1 200000 | xargs mkdir)
take
start=$(date +%s)
b rewind note.txt
took=$(($(date +%s) - start))
# One second in bunny; the rest is room for a busy test machine.
if [ "$took" -le 10 ]; then pass "it answers soon ($took s, 200000 folders)"; else
    fail "it answers soon" "it took $took s"
fi
expect "it still lists the near ones" "  bunny rewind $HOME/Documents/note.txt"
b rewind bunny-test-no-such-name.txt
case "$out" in
*"bunny rewind <folder>/<file>"*) look "it stopped before the end, and said to name the folder" ;;
*) look "this VM got through all 200000 folders in time, so the message for a stop wasn't seen (the unit tests check it)" ;;
esac
refuse "no panic" "panicked at"

finish
