# Automated VM tests

Every pull request carries a test the maintainer can run without typing
anything: `tests/vm/<branch name>.sh`, named after the branch without
`daily/` (branch `daily/update-keep-going` → `tests/vm/update-keep-going.sh`).
`tools/test-prs.sh` builds each open PR, restores the test VM to a fresh
install, runs `tests/vm/smoke.sh` and the PR's own test, and writes one
report (`~/bunny-test-report.md`). The manual "How to test in the VM" steps
stay in the PR for whatever a script can't judge (how something looks or
reads).

## Running them (maintainer)

```sh
tools/test-prs.sh --setup     # once: asks the VM user's password twice
tools/test-prs.sh             # every open daily PR
tools/test-prs.sh 337 338     # just these
```

`--setup` makes a snapshot `clean-install-auto` of the fresh VM where the
VM's user logs in with a key and uses doas without a password. Only the
snapshot changes; `clean-install` stays as it was.

## Writing one

A test is a plain `sh` script that sources the helpers and prints one line
per check:

```sh
#!/bin/sh
# What this PR changes, in one line.
. "$HOME/lib.sh"

section "The plan says it"
config                                   # ~/bunny.toml from `bunny import`
config_add desktop 'wayland = true'      # a line under [desktop]
b plan bunny.toml                        # bunny's output in $out, status in $code
status_is "plan works" 0
expect "wayland is turned on" "+wayland"
refuse "no panic" "panicked at"

section "Switching"
ANSWERS='y' b switch bunny.toml          # answers to its questions, one per line
expect "it finished" "Done"

finish
```

| Helper | What it does |
|--------|--------------|
| `b <args>` | Runs `~/bunny <args>`, answers from `$ANSWERS` (cleared after each use; without it bunny gets no input, which it takes as "no"); output in `$out`, exit status in `$code`. |
| `expect "what" "text"` | PASS if the output contains the text. |
| `refuse "what" "text"` | PASS if it doesn't. |
| `status_is "what" N` | PASS if the exit status is N. |
| `failed_with_error "what"` | PASS if it exited with anything but 0. |
| `pass`, `fail "what" "why"` | For your own checks (files, `rc-status`, `grep` in /etc). |
| `look "what"` | Something a person should glance at in the report. |
| `config`, `config_add section line` | A bunny.toml from the VM's system, and lines added to it. |
| `finish` | Prints the summary and exits 1 if anything failed. |

Rules:

- Start the test with `# shellcheck disable=SC2154` if it reads `$out` or
  `$code` (they come from `lib.sh`).
- It runs as the VM's user; bunny re-runs itself with doas, which needs no
  password in the test snapshot. Use `doas` directly for checks that need
  root (reading `/etc/portage`, `rc-service`).
- Never wait for a person. Answer questions through `ANSWERS`; to test
  Ctrl+C, use `timeout -s INT <seconds>` around the command.
- Prefer quick checks: `bunny plan`, `diff`, `status` and fake failures over
  compiling big packages. A test should finish in a few minutes.
- Check bunny's words, not just its exit status: the plain-English message is
  part of what's being tested.
- One test per PR, in the PR. The smoke test (`tests/vm/smoke.sh`) runs for
  every PR as well; add to it only what every build must do.
