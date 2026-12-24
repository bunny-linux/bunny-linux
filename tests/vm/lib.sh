# Helpers for the automated VM tests in tests/vm (see docs/VM-TESTS.md).
#
# A test runs inside the test VM as its user, with bunny at ~/bunny and doas
# needing no password (tools/test-prs.sh sets that up). It prints one line
# per check:
#
#   PASS  what was checked
#   FAIL  what was checked
#         why, and the end of bunny's output
#   LOOK  something a person should glance at in the report
#
# and exits 1 if anything failed.
#
# shellcheck shell=sh
# Tests that source this read $out and $code, which b sets:
# shellcheck disable=SC2034

BUNNY="${BUNNY:-$HOME/bunny}"
failed=0
out=""
code=0

pass() { echo "PASS  $1"; }
fail() {
    echo "FAIL  $1"
    [ -n "${2:-}" ] && printf '      %s\n' "$2"
    failed=1
}
look() { echo "LOOK  $1"; }

# One LOOK line: how full the firmware's variable store is, how many
# variables it holds, and which kinds there are most of (Boot####, crash
# records dump-*, …). For tests that write to the firmware, so a "no space
# left on device" can be told apart: a store full before the test began
# (left over from earlier tests) or one the test itself filled. The free
# space comes from efivarfs (Linux 6.8 and newer show the firmware's own
# numbers through df).
firmware_space() {
    fs_dir=/sys/firmware/efi/efivars
    fs_size=$(df -Pk "$fs_dir" 2>/dev/null | awk 'NR == 2 && $2 > 0 { print $4 " KB free of " $2 " KB" }')
    fs_count=$(ls "$fs_dir" 2>/dev/null | wc -l)
    # Names without their GUID, numbered ones grouped: Boot0007 → Boot####.
    fs_most=$(ls "$fs_dir" 2>/dev/null \
        | sed -E 's/-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$//; s/^dump-.*/dump-*/; s/^(Boot|Driver|Key|SysPrep|PlatformRecovery)[0-9A-F]{4}$/\1####/' \
        | sort | uniq -c | sort -rn | head -n 5 | awk '{ printf "%s%s ×%s", (NR > 1 ? ", " : ""), $2, $1 }')
    look "the firmware's variables $1: ${fs_size:-free space not shown}; $fs_count variables (most: ${fs_most:-none})"
}
section() { echo; echo "== $1"; }

# Runs bunny, keeping what it printed in $out and its exit status in $code.
# Answers to its questions come from $ANSWERS, one per line, like
#   ANSWERS='y' b switch bunny.toml
# Without ANSWERS bunny gets no input at all, which it takes as "no" (never
# as pressing Enter). ANSWERS is cleared afterwards, so it never carries over
# to the next command.
b() {
    if [ -n "${ANSWERS:-}" ]; then
        out=$(printf '%s\n' "$ANSWERS" | "$BUNNY" "$@" 2>&1)
    else
        out=$("$BUNNY" "$@" 2>&1 </dev/null)
    fi
    code=$?
    ANSWERS=""
    return 0
}

# Checks that the last command failed (any exit status but 0).
failed_with_error() {
    if [ "$code" != 0 ]; then
        pass "$1"
    else
        fail "$1" "it exited with 0"
        show
    fi
}

# The end of bunny's last output, indented, for a failed check.
show() { printf '%s\n' "$out" | tail -n 15 | sed 's/^/      | /'; }

# Checks that bunny's last output contains this text.
expect() {
    if printf '%s' "$out" | grep -qF -- "$2"; then
        pass "$1"
    else
        fail "$1" "expected to see: $2"
        show
    fi
}

# Checks that bunny's last output does NOT contain this text.
refuse() {
    if printf '%s' "$out" | grep -qF -- "$2"; then
        fail "$1" "didn't expect to see: $2"
        show
    else
        pass "$1"
    fi
}

# Checks the last exit status.
status_is() {
    if [ "$code" = "$2" ]; then
        pass "$1"
    else
        fail "$1" "exit status was $code, expected $2"
        show
    fi
}

# A config to work with, made from the VM's system the first time.
config() {
    [ -f "$HOME/bunny.toml" ] || "$BUNNY" import -o "$HOME/bunny.toml" >/dev/null 2>&1 \
        || fail "bunny import makes a config" "bunny import failed"
}

# Adds a line under a [section] of bunny.toml (made if missing).
config_add() {
    section_name="$1"; line="$2"
    if grep -q "^\[$section_name\]" "$HOME/bunny.toml"; then
        sed -i "/^\[$section_name\]/a $line" "$HOME/bunny.toml"
    else
        printf '\n[%s]\n%s\n' "$section_name" "$line" >> "$HOME/bunny.toml"
    fi
}

finish() {
    echo
    if [ "$failed" = 0 ]; then echo "All checks passed."; else echo "Some checks failed."; fi
    exit "$failed"
}

cd "$HOME" || exit 1
