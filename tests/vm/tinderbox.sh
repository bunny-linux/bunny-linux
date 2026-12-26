#!/bin/sh
# schedule: daytime
# needs: file tests/vm/helpers/tinderbox-judge.sh
# failure case: a try that fails: bunny must say what happened and what to do (a ✗ line and a next step), never only emerge's output; one that doesn't is a LOOK line with what it printed, a crash is a FAIL
# A Bunny tinderbox (fixes list, item 17; after Gentoo's tinderbox, which
# builds random packages to find broken ones). Here the point is bunny's
# messages, not Gentoo's builds: one at a time, `bunny add` a package picked
# at random, often with one or two of its USE flags changed at random (now
# and then a flag that doesn't exist, or a name with a typo), and look at
# what bunny says when it fails.
#
#   - installed, with the flags asked for: PASS, and the next try builds on
#     it (as a real system grows). bunny saying it worked while a flag isn't
#     on the package as asked is a LOOK line. Whether the package was
#     already there before the try is said too.
#   - failed, and bunny said what happened and what to do: PASS
#   - failed, and the message fails the check (tinderbox-judge.sh): a LOOK
#     line with why and the end of what bunny printed. These are the
#     messages to improve; the whole output is further down in the round's
#     log (the lines starting with "    :").
#   - bunny crashed, or said "done" without installing it: FAIL
#
# The round ends after ROUND_MINUTES (45) or MAX_TRIES (10) tries, whichever
# comes first; the try that's running when time is up finishes. The packages
# and flags come from SEED (the date and hour by default), printed at the
# top and in the last LOOK line, so a round can be replayed by hand:
#   SEED=2026122415 sh tinderbox.sh
# A daytime test (# schedule: daytime): the nightly run of main leaves it
# out unless it's named.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
. "$HOME/tinderbox-judge.sh"

seed="${SEED:-$(date -u +%Y%m%d%H)}"
round_minutes="${ROUND_MINUTES:-45}"
max_tries="${MAX_TRIES:-10}"

# Small packages from Gentoo's own tree that build in a few minutes, so a
# round gets through several. A few are there to cause trouble on purpose:
# a licence to accept (unrar), and names that don't exist as written.
pool='app-misc/jq
app-text/tree
sys-process/htop
app-misc/screen
app-misc/tmux
app-editors/nano
app-arch/zstd
app-text/dos2unix
sys-apps/pv
app-shells/zsh
sys-apps/lm-sensors
net-misc/rsync
app-misc/mc
www-client/lynx
www-client/w3m
dev-db/sqlite
games-misc/fortune-mod
games-misc/cowsay
dev-lang/lua
app-text/aspell
sys-process/lsof
net-analyzer/mtr
net-misc/iperf
app-arch/unzip
app-arch/zip
net-misc/socat
sys-process/btop
app-arch/unrar
net-ftp/lftp
dev-debug/strace
sys-apps/smartmontools
app-text/hunspell
jqq
app-misc/no-such-package'

# Random numbers that come out the same for the same seed. Not awk's
# rand(): mawk gives different numbers for the same srand() on every run,
# so a round couldn't be replayed. A plain linear congruential generator
# (the classic C library constants) in shell arithmetic does. Its state
# lives in a file, not a variable: random_flags runs in a subshell
# ($(...)), which would forget it after every try and make each try draw
# the same numbers (seen on December 26: every try got the same flags).
random_state="$HOME/tinderbox-random"
echo $((seed % 2147483648)) >"$random_state"

# A number from 0 to $1 - 1.
random_below() {
    state=$((($(cat "$random_state") * 1103515245 + 12345) % 2147483648))
    echo "$state" >"$random_state"
    # The high bits are the random ones in this kind of generator.
    echo $(((state / 65536) % $1))
}

# The pool in a random order (the same order for the same seed): each
# package gets a random number, and they're sorted by it.
shuffled_pool() {
    printf '%s\n' "$pool" | while read -r name; do
        printf '%s\t%s\n' "$(random_below 1000000)" "$name"
    done | sort -n | cut -f2
}

# The package's USE flags, one per line, without the + or - that marks
# their default, and with "+" in front of those on by default. Empty when
# Portage doesn't know the package.
# What portageq said when it couldn't tell (in ~/portageq.txt), so a round
# that tried no flag changes says why.
flags_of() {
    best=$(portageq best_visible / "$1" 2>>"$HOME/portageq.txt")
    [ -n "$best" ] || return 0
    portageq metadata / ebuild "$best" IUSE 2>>"$HOME/portageq.txt" | tr ' ' '\n' | grep -v '^$' |
        sed 's/^-//' | grep -v '^+\{0,1\}test$'
}

# Zero, one or two of the package's flags, each turned the other way from
# its default ("-flag" for one that's on, "flag" for one that's off), and
# now and then a flag the package doesn't have. Prints the flags, one line,
# separated by spaces.
random_flags() {
    all=$(flags_of "$1")
    [ -n "$all" ] || return 0
    count=$(random_below 3)
    picked=""
    total=$(printf '%s\n' "$all" | wc -l)
    n=0
    while [ "$n" -lt "$count" ]; do
        n=$((n + 1))
        line=$(printf '%s\n' "$all" | sed -n "$(($(random_below "$total") + 1))p")
        case "$line" in
            +*) flag="-${line#+}" ;;
            *) flag="$line" ;;
        esac
        case " $picked " in *" $flag "*) continue ;; esac
        picked="$picked $flag"
    done
    [ "$(random_below 8)" = 0 ] && picked="$picked bunnytinderbox"
    printf '%s\n' "${picked# }"
}

# The installed package's name with its version (category/name-1.2.3), or
# nothing when it isn't installed. Short names (a typo on purpose) are never
# looked up.
installed_version() {
    case "$1" in
        */*) ls -d /var/db/pkg/"$1"-[0-9]* 2>/dev/null | head -n 1 | sed 's|^/var/db/pkg/||' ;;
    esac
}

# Of the flags asked for ("-ssl nls"), the ones the installed package
# ($1, category/name-version) doesn't have as asked: "nls" not in its USE
# file, or "ssl" still in it. The made-up flag is left out: no package has
# it, and bunny's answer to it is judged by what it says.
flags_not_applied() {
    use=" $(cat "/var/db/pkg/$1/USE" 2>/dev/null) "
    missing=""
    for flag in $2; do
        case "$flag" in
            bunnytinderbox | -bunnytinderbox) ;;
            -*) case "$use" in *" ${flag#-} "*) missing="$missing $flag" ;; esac ;;
            *) case "$use" in *" $flag "*) ;; *) missing="$missing $flag" ;; esac ;;
        esac
    done
    printf '%s\n' "${missing# }"
}

# "a" "b" → ["a", "b"] for bunny.toml.
toml_list() {
    printf '%s\n' "$1" | tr ' ' '\n' | grep -v '^$' | sed 's/.*/"&"/' | paste -sd, - | sed 's/,/, /g'
}

section "The message check itself"
if judge_self_test >"$HOME/judge.txt" 2>&1; then
    pass "the check tells bunny's good failure messages from bad ones"
else
    fail "the check tells bunny's good failure messages from bad ones" "$(cat "$HOME/judge.txt")"
    finish
fi

section "The round (seed $seed: at most $max_tries tries or $round_minutes minutes)"
config
cp bunny.toml bunny.toml.good
started=$(date +%s)
tries=0
flags_read=0
: >"$HOME/portageq.txt"
tried=""
for pkg in $(shuffled_pool); do
    [ "$tries" -lt "$max_tries" ] || break
    [ $(($(date +%s) - started)) -lt $((round_minutes * 60)) ] || break
    tries=$((tries + 1))
    flags=$(random_flags "$pkg")
    what="$pkg${flags:+ (USE: $flags)}"
    echo
    echo "-- Try $tries: $what"
    # How many flags the package offered: a round where no package offered
    # any tested no flag changes at all, and the end says so.
    case "$pkg" in
        */*)
            offered=$(flags_of "$pkg" | wc -l)
            echo "    : (portageq lists $offered USE flags for $pkg)"
            [ "$offered" -gt 0 ] && flags_read=$((flags_read + 1))
            ;;
    esac
    # Each try starts from the last config that worked: a failed one never
    # carries over into the next.
    cp bunny.toml.good bunny.toml
    if [ -n "$flags" ]; then
        printf '\n[pkg."%s"]\nuse = [%s]\n' "$pkg" "$(toml_list "$flags")" >>bunny.toml
    fi
    before=$(installed_version "$pkg")
    try_started=$(date +%s)
    b add --yes --config bunny.toml "$pkg"
    minutes=$((($(date +%s) - try_started) / 60))
    printf '%s\n' "$out" >"$HOME/try-$tries.txt"
    now=$(installed_version "$pkg")
    installed=no
    [ -n "$now" ] && installed=yes

    if grep -q 'panicked at' "$HOME/try-$tries.txt"; then
        fail "try $tries, $what: bunny doesn't crash" "$(judge_failure "$HOME/try-$tries.txt")"
        show
        said="crashed"
    elif [ "$code" = 0 ] && [ "$installed" = yes ]; then
        # "Installed" only counts if the flags asked for took effect: a
        # package that was already there, or a flag the profile doesn't
        # allow, can look like success while nothing changed.
        missing=$(flags_not_applied "$now" "$flags")
        was="${before:+, it was already there before ($before)}"
        if [ -n "$missing" ]; then
            look "try $tries, $what: bunny said it worked$was, but these flags aren't on the package as asked: $missing"
            show
            said="said it worked, but not with $missing"
        else
            pass "try $tries, $what: installed with the flags asked for ($minutes min$was)"
            said="installed${before:+ (already there before)}"
        fi
        cp bunny.toml bunny.toml.good
        # What bunny said, for whoever reads the round's log.
        tail -n 25 "$HOME/try-$tries.txt" | sed 's/^/    : /'
    elif [ "$code" = 0 ]; then
        fail "try $tries, $what: bunny said it worked, so it's installed" "exit status 0, but /var/db/pkg has no $pkg"
        show
        said="said it worked, but it isn't installed"
    else
        why=$(judge_failure "$HOME/try-$tries.txt")
        # The last ✗ line is the cause ("glib couldn't be installed"); the
        # first only says that emerge stopped.
        first=$(grep '^ *✗ ' "$HOME/try-$tries.txt" | tail -n 1 | sed 's/^ *//')
        if [ -z "$why" ]; then
            pass "try $tries, $what: it failed, and bunny said what happened and what to do ($minutes min)"
            echo "      $first"
            said="failed, well explained: ${first:-?}"
        else
            look "try $tries, $what: it failed, and the message isn't good enough: $why"
            show
            said="failed: $why"
        fi
        # The whole of it, for whoever improves the message (only in the
        # round's log: these lines don't go on the issue).
        sed 's/^/    : /' "$HOME/try-$tries.txt"
    fi
    tried="$tried
      $tries. $what: $said"
done

section "What this round tried"
if [ "$tries" -gt 0 ] && [ "$flags_read" = 0 ]; then
    look "portageq listed no USE flags for any package, so this round changed no flags (it only added packages as they are). portageq said: $(sort -u "$HOME/portageq.txt" | head -n 5 | tr '\n' ' ')"
fi
look "$tries tries in $((($(date +%s) - started) / 60)) minutes, seed $seed (to replay it: SEED=$seed sh tinderbox.sh)$tried"
finish
