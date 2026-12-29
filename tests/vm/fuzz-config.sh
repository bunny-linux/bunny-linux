#!/bin/sh
# shellcheck disable=SC2154
# Fuzzing bunny.toml (fix 18). The fuzzing itself runs on GitHub's machines
# (.github/workflows/fuzz.yml), not here. What this checks in the VM: bunny
# is now a library with a small `main`, so the real command must still do
# exactly what it did; and the kinds of input the fuzzer throws at it
# (random bytes, a cut-off file, very deep brackets, a host file that isn't
# text) get a plain message naming the file, never a crash.
# failure case: a config of random bytes stops check, plan and switch with a message naming the file, and nothing changes
. "$HOME/lib.sh"

# This computer's name, the way bunny finds it (OpenRC's setting first).
host=$(sed -n 's/^hostname=["'\'']\{0,1\}\([^"'\'']*\).*/\1/p' /etc/conf.d/hostname 2>/dev/null | tail -n 1)
[ -n "$host" ] || host=$(cat /etc/hostname 2>/dev/null)
[ -n "$host" ] || host=$(hostname)

c="$HOME/fuzzed"
rm -rf "$c"
mkdir -p "$c/hosts"

section "The command still works the same (it's a library now)"
b --version
status_is "bunny --version works" 0
expect "it says its name" "bunny"
b --help
status_is "bunny --help works" 0
expect "it lists the commands" "check"
b no-such-command
failed_with_error "an unknown command still fails"
refuse "no panic" "panicked at"
config
b check bunny.toml
status_is "a config from this system still passes bunny check" 0

section "Random bytes as the config"
head -c 4096 /dev/urandom > "$c/bunny.toml"
b check "$c/bunny.toml"
failed_with_error "the check fails"
expect "it names the file" "$c/bunny.toml"
refuse "no panic" "panicked at"
refuse "no Rust backtrace" "RUST_BACKTRACE"

section "plan and switch stop the same way, before anything changes"
world_before=$(md5sum /var/lib/portage/world | cut -d' ' -f1)
b plan "$c/bunny.toml"
failed_with_error "the plan stops"
expect "it names the file" "$c/bunny.toml"
refuse "no panic" "panicked at"
ANSWERS='y' b switch "$c/bunny.toml"
failed_with_error "the switch stops"
expect "it names the file" "$c/bunny.toml"
refuse "no panic" "panicked at"
if [ "$(md5sum /var/lib/portage/world | cut -d' ' -f1)" = "$world_before" ]; then
    pass "nothing was changed"
else
    fail "nothing was changed" "the list of installed packages is different"
fi

section "A config cut off in the middle"
head -c 200 bunny.toml > "$c/bunny.toml"
b check "$c/bunny.toml"
refuse "no panic" "panicked at"
if [ "$code" -ne 0 ]; then
    expect "a mistake names the file" "$c/bunny.toml"
else
    pass "it happened to cut at a line's end, and still reads"
fi

section "Very deep brackets"
{ printf 'packages = '; head -c 100000 /dev/zero | tr '\0' '['; } > "$c/bunny.toml"
b check "$c/bunny.toml"
failed_with_error "the check fails"
expect "it names the file" "$c/bunny.toml"
refuse "no panic" "panicked at"
refuse "no stack overflow" "overflow"

section "A host file that isn't text"
printf 'packages = ["app-misc/tmux"]\nservices = ["sshd"]\n' > "$c/bunny.toml"
head -c 2048 /dev/urandom > "$c/hosts/$host.toml"
b check "$c/bunny.toml"
failed_with_error "the check fails"
expect "it names the host file" "$c/hosts/$host.toml"
refuse "no panic" "panicked at"

section "Strange but valid settings"
cat > "$c/bunny.toml" <<'TOML'
packages = ["", "/", "a/", "app-misc/tmux", "app-misc/tmux"]
services = [""]

[pkg."app-misc/tmux"]
use = ["-x", "x", ""]

[files]
"/etc/../../x" = { source = "" }
TOML
rm -f "$c/hosts/$host.toml"
b check "$c/bunny.toml"
failed_with_error "the check finds the problems"
expect "it points at a line" "line"
refuse "no panic" "panicked at"
look "What bunny check said about the strange settings: $(printf '%s' "$out" | head -n 12 | tr '\n' '|')"

rm -rf "$c"
finish
