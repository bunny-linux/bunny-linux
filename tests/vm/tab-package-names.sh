#!/bin/sh
# Tab completion for bunny (roadmap item 18, part 2): Tab finishes package
# names after `bunny add` and `bunny remove`, and shows the saved generations
# after `bunny rollback`.
#
# Tab is pressed for real, in an interactive shell with a terminal, like
# tab-completion.sh does (type_into is the same; lib.sh comes from main, so
# it can't move there in the same change). It adds two small packages for
# real: that saves a generation to complete, and brings zsh to test with.
#
# failure case: a name that doesn't exist isn't finished to a file that
# happens to be in the folder.
# failure case: `bunny remove` doesn't offer a name two packages in the
# config share, because it would take whichever comes first.
# failure case: a name with a `;` in it, from somebody else's config, isn't
# put on the command line, where the shell would run what comes after it.
# failure case: a config that can't be read gives no names and no error on
# the line being typed.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

mkdir -p "$HOME/tab-bin"
ln -sf "$BUNNY" "$HOME/tab-bin/bunny"

# Types keys into an interactive shell and keeps what the screen showed in
# $out, without colours and carriage returns. $1: the shell's command line;
# the rest: what to type, one argument per pause. "\t" is Tab, "\0003" is
# Ctrl+C.
type_into() {
    shell_cmd="$1"; shift
    out=$(
        {
            sleep 3
            for keys in "$@"; do
                printf %b "$keys"
                sleep 2
            done
            printf 'exit\n'
            sleep 2
        } | timeout 60 script -qec "$shell_cmd" /dev/null 2>&1 \
          | tr -d '\r' | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g'
    )
}

config

# ---------------------------------------------------------------------------
section "The names themselves"
b tab-names -- add firefox
status_is "bunny tab-names works" 0
expect "it finds firefox" "firefox"
expect "and firefox-bin" "firefox-bin"
b tab-names -- add zzz-no-such-package
status_is "a name that doesn't exist is no error" 0
[ -z "$out" ] && pass "and prints nothing" || fail "and prints nothing" "$out"
b --help
refuse "bunny --help doesn't list it: it's for the shells" "tab-names"
start=$(date +%s%N)
"$BUNNY" tab-names -- add fire >/dev/null
ms=$((($(date +%s%N) - start) / 1000000))
if [ "$ms" -lt 3000 ]; then
    pass "it's quick enough to wait for ($ms ms)"
else
    fail "it's quick enough to wait for" "it took $ms ms"
fi

# ---------------------------------------------------------------------------
section "A real generation, and zsh to test with"
ANSWERS=$(printf 'y\ny\ny') b add --config bunny.toml app-text/tree app-shells/zsh
status_is "bunny add works" 0
if command -v tree >/dev/null 2>&1; then
    pass "tree is installed"
else
    fail "tree is installed"
    show
fi

if ! command -v script >/dev/null 2>&1; then
    fail "Tab can be pressed here" "this VM has no \`script\` (util-linux)"
    finish
fi

# A config of its own for `bunny remove`, with a name two packages share.
cat > "$HOME/tab.toml" <<'TOML'
packages = [
  "app-admin/pip",
  "app-misc/tmux",
  "app-misc/odd;touch-oops",
  "dev-python/pip",
  "www-client/firefox:rapid",
]
TOML
echo 'packages = [' > "$HOME/tab-broken.toml"
# The bait: a file whose name starts like what's typed below.
touch "$HOME/zzz-no-such-package-but-a-file"

# ---------------------------------------------------------------------------
section "Pressing Tab in bash"
printf 'PATH="%s/tab-bin:$PATH"\nPS1="$ "\neval "$(bunny completions bash)"\n' "$HOME" > "$HOME/tab-bashrc"
bash="bash --rcfile $HOME/tab-bashrc -i"

type_into "$bash" 'bunny add firefox-b\t' '\0003'
expect "a short name: firefox-b → firefox-bin" "bunny add firefox-bin "

type_into "$bash" 'bunny add www-client/firefox-b\t' '\0003'
expect "a full name: www-client/firefox-b → www-client/firefox-bin" "bunny add www-client/firefox-bin "

type_into "$bash" 'bunny add tree firefox-b\t' '\0003'
expect "the second name too" "bunny add tree firefox-bin "

type_into "$bash" 'bunny add zzz-no-such\t' '\0003'
refuse "a name that doesn't exist isn't finished to a file's name" "but-a-file"

type_into "$bash" 'bunny add \t\t' '\0003'
refuse "with nothing typed yet, it doesn't list files" "but-a-file"

type_into "$bash" 'bunny add --fl\t' '\0003'
expect "options still work: --fl → --flatpak" "bunny add --flatpak"

type_into "$bash" 'bunny remove --config tab-br\t' '\0003'
expect "files still work after --config" "--config tab-broken.toml"

type_into "$bash" 'bunny remove --config ~/tab.toml t\t' '\0003'
expect "remove takes the names from the config: t → tmux" "tab.toml tmux "

type_into "$bash" 'bunny remove --config ~/tab.toml fire\t' '\0003'
expect "without the slot: fire → firefox" "tab.toml firefox "

type_into "$bash" 'bunny remove --config ~/tab.toml pi\t\t' '\0003'
refuse "a name two packages share isn't finished" "tab.toml pip"

type_into "$bash" 'bunny remove --config ~/tab.toml \t\t' '\0003'
expect "they're listed by their full names instead: one" "app-admin/pip"
expect "and the other" "dev-python/pip"

type_into "$bash" 'bunny remove --config ~/tab.toml od\t' '\0003'
refuse "a name that would run as a command isn't offered" "touch-oops"

type_into "$bash" 'bunny remove --config ~/tab-broken.toml t\t\t' '\0003'
refuse "a config that can't be read: no names" "tmux"
refuse "and no error on the line you're typing" "✗"

type_into "$bash" 'bunny rollback \t\t' '\0003'
expect "rollback lists the generations, each with what it was saved before" "before adding"
expect "and offers list" "list"
show

type_into "$bash" 'bunny rollback li\t' '\n'
expect "and finishes it: li → list" "Saved generations (oldest first)"

# ---------------------------------------------------------------------------
section "Pressing Tab in zsh"
if ! command -v zsh >/dev/null 2>&1; then
    fail "zsh is installed" "the switch above should have"
else
    mkdir -p "$HOME/tab-zsh"
    printf 'PATH="%s/tab-bin:$PATH"\nPS1="$ "\nautoload -Uz compinit && compinit\nsource <(bunny completions zsh)\n' "$HOME" > "$HOME/tab-zsh/.zshrc"
    zsh="env ZDOTDIR=$HOME/tab-zsh zsh -i"

    # zsh redraws bits of the line as it goes, so what's on the screen isn't
    # always one piece of text: the finished command is run to see it.
    type_into "$zsh" 'bunny rollback li\t' '\n'
    expect "li → list, and it runs" "Saved generations (oldest first)"

    type_into "$zsh" 'bunny rollback \t' '\0003'
    expect "rollback lists the generations, each with what it was saved before" "before adding"

    type_into "$zsh" 'bunny add firefox\t' '\0003'
    expect "add lists firefox-bin" "firefox-bin"

    type_into "$zsh" 'bunny add \t' '\0003'
    refuse "with nothing typed yet, it doesn't list files" "but-a-file"

    type_into "$zsh" 'bunny add zzz-no-such\t' '\0003'
    refuse "a name that doesn't exist isn't finished to a file's name" "but-a-file"
fi

look "fish isn't tested in this VM (tried by hand with fish 3.7)"

rm -rf "$HOME/tab-bin" "$HOME/tab-bashrc" "$HOME/tab-zsh" "$HOME/tab.toml" \
    "$HOME/tab-broken.toml" "$HOME/zzz-no-such-package-but-a-file"
finish
