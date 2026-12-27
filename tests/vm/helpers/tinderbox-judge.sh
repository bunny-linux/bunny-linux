# The message check of the Bunny tinderbox (tests/vm/tinderbox.sh): when a
# bunny command fails, does what it printed tell a person what happened and
# what to do? The tinderbox gets this file with
#   # needs: file tests/vm/helpers/tinderbox-judge.sh
# and reads it with `. "$HOME/tinderbox-judge.sh"`.
#
# The rule (fixes list, item 17; CLAUDE.md "Plain English"): a failure needs
# a ✗ line saying what went wrong and, after it, a next step (a "Fix:" line,
# a command to run, "run the same bunny command again"). emerge's own output
# with nothing of bunny's after it fails the check, and so does a crash.
#
#   judge_failure <file with what bunny printed>
#
# prints nothing when the message passes, and otherwise one line saying
# why it doesn't. Run this file by itself with --self-test to check the
# check (cargo test does, and so does the tinderbox before its first try).
#
# shellcheck shell=sh

# What counts as a next step, on a line after the first ✗: bunny's "Fix:"
# and "Tip:" lines, a command in backticks, a command on a line of its own
# or after a colon ("Search for it with: bunny search jq"), or plain words
# telling you to run something (again).
# shellcheck disable=SC2016 # backticks here are text to find, not commands
judge_next_step='Fix:|Tip:|`[^`]+`|(^ +|: )(doas|sudo|bunny) |[Rr]un .*again|[Tt]ry again'

judge_failure() {
    # Colours would hide the ✗ from grep; bunny only uses them on a terminal,
    # but a message copied from one still has them.
    esc=$(printf '\033')
    text=$(sed "s/$esc\[[0-9;]*m//g" "$1")
    if printf '%s\n' "$text" | grep -q 'panicked at'; then
        echo "bunny crashed (a Rust panic) instead of saying what went wrong"
    elif ! printf '%s\n' "$text" | grep -q '^ *✗ '; then
        echo "no ✗ line saying what went wrong (only other programs' output, or nothing)"
    elif printf '%s\n' "$text" | grep -q "doesn't recognise emerge's message"; then
        # bunny is honest about it, but this is exactly what the tinderbox is
        # for: a message bunny should learn to explain.
        echo "bunny doesn't explain this emerge message yet"
    elif printf '%s\n' "$text" | grep -q "emerge still can't work out a plan"; then
        # The switch's last resort (commands/switch.rs): emerge's own text,
        # quoted, with only "add the settings yourself" or `bunny explain`
        # after it. It passed the check until December 27, when a tmux with
        # USE="systemd" got this on an OpenRC system and nothing said why.
        echo "bunny quotes emerge's message instead of explaining it"
    elif ! printf '%s\n' "$text" | sed -n '/^ *✗ /,$p' | grep -Eq "$judge_next_step"; then
        echo "a ✗ line, but no next step after it (no Fix:, no command to run)"
    fi
}

# Examples worded as bunny words them (apply/install.rs, explain.rs), and
# the kinds of output the check must refuse.
judge_self_test() {
    dir=$(mktemp -d)
    wrong=0
    check() {
        printf '%s\n' "$2" >"$dir/said"
        got=$(judge_failure "$dir/said")
        case "$1:$got" in
            pass:) ;;
            refuse:?*) ;;
            *)
                echo "judge self-test: expected $1 for: $(printf '%s' "$2" | head -n 1)"
                echo "  it said: ${got:-nothing}"
                wrong=1
                ;;
        esac
    }
    check pass "✗ emerge found a problem before installing anything, so nothing was changed.

✗ app-misc/jq needs a USE flag changed: oniguruma
  Fix: add to bunny.toml:
       [pkg.\"app-misc/jq\"]
       use = [\"oniguruma\"]
Fix the problem, then run the same bunny command again."
    check pass "✗ There's no package called \"jqq\".
  Did you mean: app-misc/jq?
  Search for it with: bunny search jqq"
    check pass "✗ Several packages are called \"tree\". Pick one:
    bunny add app-text/tree
    bunny add dev-python/tree"
    check refuse "✗ emerge found a problem before installing anything, so nothing was changed.

bunny doesn't recognise emerge's message yet. The end of it:

!!! Problem resolving dependencies for app-misc/foo

Paste the full message into \`bunny explain\`, or run with --verbose to see it all."
    check refuse "✗ Even with these, emerge still can't work out a plan, so nothing was changed.
  What it says is wrong:

    Conflict: 2 blocks (2 unsatisfied)

  You can add the settings above to bunny.toml yourself and run the switch
  again, or have bunny explain emerge's message: bunny explain /var/log/bunny/x-resolve.txt"
    check refuse "!!! Multiple package instances within a single package slot have been pulled
!!! into the dependency graph, resulting in a slot conflict:"
    check refuse "thread 'main' panicked at crates/bunny/src/apply/mod.rs:10:5:
called \`Option::unwrap()\` on a \`None\` value"
    check refuse "✗ sbctl couldn't put the keys into the firmware.
  The firmware still has what it had, and Secure Boot is still off."
    check refuse ""
    # shellcheck disable=SC2016 # the backticks are part of the message
    check pass "$(printf '\033[31m✗\033[0m The download failed.\n  Fix: run `bunny sync`, then try again.')"
    rm -rf "$dir"
    return "$wrong"
}

if [ "${1:-}" = --self-test ]; then
    judge_self_test && echo "judge self-test: all examples judged right"
fi
