#!/bin/sh
# Tab completion for bunny (roadmap item 18, part 1): `bunny completions`
# prints the script for bash, zsh or fish, and pressing Tab in a real,
# interactive shell then finishes bunny's commands and options.
#
# Tab is pressed for real: `script` (util-linux) gives the shell a
# terminal, and the keys are typed into it, with pauses so the shell has
# read the line before the next key comes. The shell's start-up file holds
# exactly the line the Guide's page says to add.
#
# failure case: a shell bunny doesn't make a script for (tcsh) is refused
# with the three it does make, and nothing is printed to stdout.
# failure case: options bunny only passes to itself (--in-session) are
# never offered by Tab.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

# bunny on the PATH as plain "bunny", like an installed one.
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

# ---------------------------------------------------------------------------
section "bunny completions prints a script for each shell"
for sh in bash zsh fish; do
    b completions "$sh"
    status_is "bunny completions $sh works" 0
done
b completions bash
expect "bash's script registers itself for bunny" "complete -F _bunny"
expect "it knows bunny's commands" "generations"
refuse "it leaves out options bunny only passes to itself" "in-session"
if out=$("$BUNNY" completions bash 2>/dev/null | bash -n 2>&1); then
    pass "bash reads the script without a syntax error"
else
    fail "bash reads the script without a syntax error" "$out"
fi

# ---------------------------------------------------------------------------
section "A shell bunny doesn't make a script for"
b completions tcsh
failed_with_error "bunny completions tcsh is refused"
expect "it names the three it makes" "bash, zsh, fish"
if [ -z "$("$BUNNY" completions tcsh 2>/dev/null)" ]; then
    pass "nothing goes to stdout, so a start-up file gets no half script"
else
    fail "nothing goes to stdout, so a start-up file gets no half script"
fi

# ---------------------------------------------------------------------------
section "Pressing Tab in bash"
if ! command -v script >/dev/null 2>&1; then
    look "NOT TESTED: this VM has no \`script\` (util-linux), so Tab can't be pressed here"
else
    # Exactly the Guide's line, in a start-up file of its own (the VM's own
    # ~/.bashrc stays as it is).
    printf 'PATH="%s/tab-bin:$PATH"\nPS1="$ "\neval "$(bunny completions bash)"\n' "$HOME" > "$HOME/tab-bashrc"
    shell="bash --rcfile $HOME/tab-bashrc -i"

    type_into "$shell" 'bunny generati\t' '--help\n'
    expect "Tab finishes a command: bunny generati → bunny generations" "bunny generations "
    expect "and the finished command runs" "List the saved generations"

    type_into "$shell" 'bunny re\t\t' '\0003'
    expect "Tab twice lists the commands that start with re: repo" "repo"
    expect "remove" "remove"
    expect "report" "report"

    type_into "$shell" 'bunny rollback --ye\t' '\0003'
    expect "Tab finishes an option: --ye → --yes" "rollback --yes"

    type_into "$shell" 'bunny --in\t' '\0003'
    refuse "Tab never offers --in-session (bunny passes it only to itself)" "in-session"

    type_into "$shell" 'bunny completions bash\n'
    expect "typed in a terminal, it says how to turn it on" "add this line to ~/.bashrc:"
    expect "with the line itself" 'eval "$(bunny completions bash)"'
fi

# ---------------------------------------------------------------------------
section "zsh and fish, if this VM has them"
# A plain Bunny system has neither; the scripts are checked when they're
# there (the unit tests check what's in them either way).
if command -v zsh >/dev/null 2>&1 && command -v script >/dev/null 2>&1; then
    mkdir -p "$HOME/tab-zsh"
    printf 'PATH="%s/tab-bin:$PATH"\nPS1="$ "\nautoload -Uz compinit && compinit\nsource <(bunny completions zsh)\n' "$HOME" > "$HOME/tab-zsh/.zshrc"
    type_into "ZDOTDIR=$HOME/tab-zsh zsh -i" 'bunny generati\t' '--help\n'
    expect "zsh: Tab finishes bunny generati" "List the saved generations"
else
    look "zsh isn't on this VM: its script is checked by the unit tests only"
fi
if command -v fish >/dev/null 2>&1 && command -v script >/dev/null 2>&1; then
    mkdir -p "$HOME/tab-fish/fish"
    printf 'set -gx PATH %s/tab-bin $PATH\nbunny completions fish | source\n' "$HOME" > "$HOME/tab-fish/fish/config.fish"
    type_into "XDG_CONFIG_HOME=$HOME/tab-fish fish -i" 'bunny generati\t' '--help\n'
    expect "fish: Tab finishes bunny generati" "List the saved generations"
else
    look "fish isn't on this VM: its script is checked by the unit tests only"
fi

rm -rf "$HOME/tab-bin" "$HOME/tab-bashrc" "$HOME/tab-zsh" "$HOME/tab-fish"
finish
