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
tools/test-prs.sh --setup     # once: asks the VM user's password 3 times
tools/test-prs.sh             # every open daily PR
tools/test-prs.sh 337 338     # just these
tools/test-prs.sh --main      # every test against main (see "Testing main")
```

`--setup` makes a snapshot `clean-install-auto` of the fresh VM where the
VM's user logs in with a key and uses doas without a password, and its boot
menu goes on by itself after 2 seconds (tests run with no window). If the
fresh VM's boot menu waits for a key, the setup can't get in without one:
run `HEADLESS=0 tools/test-prs.sh --setup` and press Enter in its window. Only the
snapshot changes; `clean-install` stays as it was.

The firmware's settings (`OVMF_VARS.fd`: boot entries, Secure Boot keys,
crash records the kernel keeps there) aren't on the VM's disk, so a disk
snapshot alone doesn't bring them back. `tools/bunny-vm.sh snap` saves a
copy next to the disk (`OVMF_VARS.<snapshot>.fd`) and `restore` puts it
back, so every test starts with the same firmware settings whatever the
tests before it wrote there (December 22: real installs and Secure Boot
tests filled the firmware's store until sbctl said "no space left on
device"). A snapshot made before that has no copy: the first run gives
`clean-install-auto` the firmware's blank settings, which the VM starts
with as it did when it was installed.

The blank settings (`tools/bunny-vm.sh blank-settings`) are the firmware
package's own file, from the same set as the firmware the VM starts with,
never the VM's used `OVMF_VARS.fd`. A VM with its own `OVMF_CODE.fd` (one
sent to the test machine) uses `OVMF_VARS.blank.fd` next to it, which
`send-vm.sh` sends along; without one, the same firmware file on this
computer, or a set of the same sizes; without that either, it stops and
says how to fix it. (Until December 24 it named the used file, so the test
machine's snapshot copy held an old install's boot entry and a full store;
`test-prs.sh` replaces that copy once, by itself, and leaves a mark,
`OVMF_VARS.<snapshot>.fd.blank`, next to a copy made from the blank file.)

Each VM has its own software TPM (swtpm), started by `tools/bunny-vm.sh
run` just before QEMU. QEMU stops at once if swtpm's socket isn't there
yet, so `run` waits until it is (up to 30 seconds, `TPM_WAIT=<seconds>`
for another limit) and otherwise stops with what swtpm said, without
starting QEMU. An swtpm left from the same VM's last start (its QEMU
stopped before connecting) gets five seconds to end by itself and is then
ended, but never while a QEMU of that VM runs. `tools/bunny-vm.sh
start-tpm` does only this part, for checking swtpm on its own. (Until
December 26 `run` waited one fixed second, and on the busy test machine
some tests ended with "Failed to connect to …/tpm/sock".)

## On the test machine (every night, nobody needed)

A self-hosted runner with the label `bunny-vm` runs the same tests on its
own, through `.github/workflows/pr-tests.yml`. For now that's the
maintainer's desktop, as a separate `runner` user
(`tools/test-box/setup-runner.sh`); later, a small dedicated PC.

Each build comes with its checksums, because a download can stop halfway
and still say "success". The test machine checks them before it tests
(`tools/test-box/check-builds.sh`), downloads once more if one is wrong, and
otherwise reports "✗ not tested: … the download stopped halfway", which
says nothing about the code.

- **When:** every night at 5:30 UTC (12:30 AM in Toronto in winter) and
  8:37 UTC (3:37 AM), and by
  hand (Actions tab → "PR tests in the VM" → Run workflow, optionally with
  PR numbers). Never on pushes: a pushed branch could carry its own version
  of the workflow, which would then run on the runner's computer.
- **How:** GitHub's machines build bunny for each PR; the test machine runs
  `tools/test-prs.sh` with those builds (`BUNNY_BUILDS`), so nothing from a
  PR runs on the test machine itself, only inside the VM. Three PRs are tested
  side by side (`JOBS`), each in its own VM with 5 CPUs and 8 GB (`CPUS`
  and `MEM`), so the whole pile takes about a third of the time.
- **Results:** one comment on each PR, starting "Automated VM test", with the
  commit it tested, PASS/FAIL counts, the FAIL and LOOK lines, and everything
  the test printed. The next run updates the same comment. The whole report
  is the run's summary, and its files are kept for 14 days
  (`vm-test-results`).
- **Safety:** the repository is public, so the workflow never runs for
  `pull_request` events or pushes, and PRs from forks are skipped. The
  runner's user has no doas or sudo, and only jobs labelled `bunny-vm` go to
  it. Its VM has its own name and SSH port (2299), so it never clashes with
  your own test VM. The test machine's
  job has a read-only token; the comments are posted from GitHub's machines.
  The scripts that drive the VM always come from main.

- **One VM per test, really:** after each test the VM is powered off over
  SSH; if it's still running after that (no SSH, a shutdown that hangs, an
  installed system that never answered), the runner ends its QEMU, so it
  can't hold the lane's port and firmware file (or 8 GB of memory) while the
  next test runs. Each fresh VM gets a mark in its home folder when it first
  answers; finding one means SSH reached a VM an earlier test left running,
  and the test isn't run there.
- **"VM didn't start"** counts as a failure (✗) on the PR and in the report
  of main, with why (QEMU's last words, or no SSH answer in time) and the
  end of what QEMU printed: nothing of that PR ran, so it isn't a pass. It's
  the test machine's problem, not the PR's; the next run tries again.
  When the VM runs but doesn't answer, the report also says which of its
  devices have a driver running (`tools/bunny-vm.sh drivers`, asked from
  QEMU, so it needs no SSH) and names a picture of its screen in the run's
  results files. "network: no driver" means the system started without its
  network driver (fix 42's kind).

### On a computer that already has the test VM (the desktop)

As root, with a folder that has ~30 GB free for the runner:

```sh
doas sh tools/test-box/setup-runner.sh --home /path/with/room/bunny-runner
```

It asks for a runner token: GitHub → the repository's Settings → Actions →
Runners → New self-hosted runner, the long code after `--token` (it lasts an
hour). It makes the `runner` user, registers it with the `bunny-vm` label and
starts the `bunny-runner` service. Then, as yourself:

```sh
TMPDIR=/path/with/room tools/test-box/send-vm.sh local
```

copies your VM's `clean-install-auto` state to the runner and starts it once
to check. Undoing it all is at the top of `setup-runner.sh`.

### Setting it up on another machine (once)

1. **On the test machine**, QEMU and swtpm. Add to its `/etc/bunny/bunny.toml`:

   ```toml
   packages = [
       # …what's already there…
       "app-emulation/qemu",
       "app-crypt/swtpm",
   ]

   [pkg."app-emulation/qemu"]
   use = ["qemu_softmmu_targets_x86_64"]
   ```

   then `sudo bunny switch` (or `doas`, if the test machine uses it). QEMU builds no PC emulator unless that flag asks
   for one; its own networking (`slirp`, which the VM's SSH uses) is on by
   default.
2. **On the computer with the VM**, if you haven't yet:
   `tools/test-prs.sh --setup`. Then send the VM (`test-box` being however
   you reach the test machine with ssh):

   ```sh
   tools/test-box/send-vm.sh you@test-box
   ```

   It makes a compressed copy of the VM's `clean-install-auto` state (with
   the firmware it was installed with, its TPM and SSH key), sends it, and
   runs `tools/test-box/setup-vm.sh` on the test machine with sudo or doas,
   whichever it has (type your password there). That one checks KVM, QEMU and swtpm, lets the runner use
   KVM (kvm group; the runner service restarts), puts the VM in
   `~runner/bunny-vm`, and starts it once to check it boots and answers.
   It ends with "✓ Done." Your own VM isn't changed.
3. **Try it:** Actions tab → "PR tests in the VM" → Run workflow. Each open
   daily PR gets its comment within about ten minutes per PR.

### If the copied VM doesn't start

`setup-vm.sh` says so, with QEMU's or the VM's own words. "Illegal
instruction" means the VM's programs were compiled for the other computer's
processor (`-march=native`). Then make the test VM on the test machine
itself, as yourself after adding yourself to the kvm group: install it
(`tools/bunny-vm.sh run <Bunny Linux image>`, at the test machine's screen),
`tools/bunny-vm.sh snap clean-install`, `tools/test-prs.sh --setup`, and
`tools/test-box/send-vm.sh localhost`, which hands it to the runner.

## Testing main

Each PR's test runs on that PR's branch. Once several PRs are merged, their
tests also need to pass on the combined build, `main`:

```sh
tools/test-prs.sh --main                       # every test in tests/vm
tools/test-prs.sh --main limine flatpak-apps   # just these
tools/test-prs.sh --main --list                # only say which it would run
```

It builds `main` once (once per lane with `JOBS`), and runs each test in
its own fresh VM after the smoke test, exactly as for a PR. The tests come
from that commit of `main`; the list comes from your checkout's
`tests/vm` (all of them but `lib.sh` and `smoke.sh`, the quick tests first
and the real installs last). A name main doesn't have says so in the report
instead of being skipped quietly. The report is the same
`~/bunny-test-report.md`, one heading per test (`## main: limine`).

**On the test machine:** `.github/workflows/main-tests.yml` ("VM tests of
main") does the same:

- **When:** every night at 5:40 UTC (12:40 AM in Toronto in winter), right
  after the first PR run (the runner takes one job at a time, so it waits
  until that one is done), and by hand: Actions tab → "VM tests of main" → Run
  workflow, optionally with test names (`limine flatpak-apps`).
- **When GitHub is late:** its timer often starts this hours late. The
  night's 1 AM work session starts the test by hand if it isn't there yet.
  When the late run arrives, its first job ("Is it still needed?") sees that
  the full test already started since midnight in Toronto, and the run stops
  there. A run by hand always goes on, and a run of only some tests doesn't
  count as the full test.
- **How long:** all of them take about seven and a half hours with three
  lanes: 33 real installs of 20 minutes to an hour each, and about 125
  quick tests of a few minutes.
- **When the time runs out:** after 8 hours (`STOP_AFTER`, in minutes) no new
  test starts. The ones running finish, and the comment on the issue says how
  many weren't tested and names them, so a short run never looks like a full
  one. GitHub's own limit for the job is 10 hours; results that were finished
  by then are kept as well. (On January 1, a night with slow installs, the
  limit was 8 hours without a result.) To test only the missing ones, start
  it by hand with their names.
- **Results:** a new comment on the issue "Automated VM tests of main"
  (label `main-test`; the first run opens it): what failed first, each with
  the end of what it printed, then the things to look at, then every
  test's result. The whole report is also the run's summary, and its files
  are kept for 14 days (`main-test-results`).
- **Turning the nightly run off:** set the repository variable
  `MAIN_TESTS_NIGHTLY` to `off` (Settings → Secrets and variables → Actions
  → Variables). Running it by hand still works. Delete the variable to turn
  it back on.
- **Safety:** the same as for PRs: never on pushes or `pull_request` events,
  bunny built on GitHub's machines and only run inside the VM, a read-only
  token on the test machine.

A FAIL there gets fixed before new work, like a FAIL on a PR.

### Different configs, one each night

Most installs in these tests take the starter config. `tests/vm/configs/`
holds a few other `bunny.toml` files, and `tests/vm/configs-each-night.sh`
installs one of them for real each night, taking turns by the day of the
year, so the nightly run of `main` gets one install longer, not five:

| Config | What it tries |
|---|---|
| `minimal` | The starter config, unchanged |
| `hyprland` | A Hyprland desktop, the way the Guide's Hyprland page sets it up (it compiles: the longest one) |
| `limine-encrypted` | Limine as the boot menu, on an encrypted disk |
| `use-flags-and-source` | A few USE flags changed, and tmux compiled here (`prebuilt = false`) |
| `flatpak` | A Flatpak app from Flathub |

Every night all of them get a `bunny check` (seconds), and `cargo test`
checks that each still loads. Tonight's is installed onto the spare disk
and checked there (the packages, the flags they were built with, the boot
menu, the Flatpak app); then the runner starts it and checks it from
inside, `bunny status` included. The first LOOK line says which config
ran and which comes tomorrow.

- **The encrypted one isn't started:** the runner can't type the disk
  password at start. Its disk is unlocked with the password instead (what
  the startup image does), and its boot menu and startup image are checked.
- **A config by hand**, in a test VM with a spare disk:
  `CONFIG=hyprland sh configs-each-night.sh`. Through the runner, it's
  tonight's: `tools/test-prs.sh --main configs-each-night`.
- **A new config:** a file in `tests/vm/configs/`, a `# needs: file
  tests/vm/configs/<name>.toml` line at the top of the test (`cargo test`
  fails without it), and its own checks in the test's `config_checks` and
  boot checks.
- **A config that follows a Guide page** (`hyprland`) changes with that
  page.

## Daytime tests

The test machine is idle most of the day, so it runs tests too long for the
night then (`.github/workflows/daytime-tests.yml`, the maintainer, December
19): one round an hour from 9:23 AM to 6:23 PM Toronto time, each stepping
aside the moment the computer is in use.

- **The rounds take turns:**
  - `same-config-twice` installs the same `bunny.toml` twice and compares
    the two systems: packages, USE flags, what bunny writes, services,
    users.
  - `undo-cycles` adds a small package, undoes it and restarts, again and
    again for 50 minutes. First it makes the VM a system set up by bunny:
    `bunny lock`, then `bunny switch`, after which `bunny diff` must find
    nothing, or the round stops there. The lock goes back with the config
    after each undo, so `bunny diff` then also checks the exact versions came
    back.
  - `power-cuts-random` cuts the power at a random second of `bunny apply`,
    three times in a row (see "A test that cuts the power" below); after
    each cut the system must start with no btrfs errors and `bunny status`
    must agree with bunny's note, and in the end the same command must
    finish the switch. Its last LOOK line says when each cut came and
    gives the moments as `CUT_AT='…'`, which repeats them when the test is
    run by hand in the VM (bunny is killed there instead). If six applies
    in a row end before their moment, it says NOT TESTED instead of FAIL.
  - `tinderbox` (after Gentoo's tinderbox) runs `bunny add` on small
    packages picked at random, often with one or two USE flags changed at
    random, and now and then a flag or a name that doesn't exist, for 45
    minutes or 10 tries. It checks bunny's words, not Gentoo's builds:
    when a try fails, bunny must print a ✗ line saying what went wrong and,
    after it, a next step (a `Fix:` line or a command to run). A message
    without them, one bunny says it doesn't recognise yet, or one that
    only quotes emerge's own text ("emerge still can't work out a plan"), is a LOOK
    line with the end of what bunny printed: a message to improve. A crash
    (a Rust panic), or "done" without the package installed, is a FAIL. The
    check is `tests/vm/helpers/tinderbox-judge.sh` (`sh
    tests/vm/helpers/tinderbox-judge.sh --self-test` checks it, and so does
    `cargo test`). The round's last LOOK line lists every try and its seed;
    `SEED=<seed> sh tinderbox.sh` in a test VM tries the same packages and
    flags again. The whole output of each failed try is in the round's
    `daytime.txt` (lines starting with `    :`), not on the issue.
  - `hyprland-install` (by hand for now, not in the turns) installs the
    Hyprland config on the spare disk, whatever day it is. When the first
    switch stops, it prints why: hyproverlay changes any day.

  `tools/test-box/daytime.sh` runs one round. A test in `tests/vm` with the
  line `# schedule: daytime` is a daytime test: the nightly run of `main`
  leaves it out unless it's named, and the workflow's `KINDS` list says
  which ones take turns.
- **It steps aside** (`tools/test-box/may-run.sh`) when a game is running
  (Steam, Wine, gamescope), when a heavy program is open (Blender, OBS,
  Kdenlive, Krita, GIMP), or, before a round starts, when the computer is
  already busy (like a compile). During a round it checks every minute and
  stops its VMs at once. To pause it by hand for the next 8 hours:

  ```sh
  touch /var/tmp/bunny-tests-pause
  ```

  To let it run again before then:

  ```sh
  rm /var/tmp/bunny-tests-pause
  ```
- **Privacy:** the reason it stepped aside never leaves the computer. The
  logs and the issue only say "in use". The run times on the public Actions
  page still show when rounds ran.
- **Results:** one issue, "Daytime tests" (label `daytime-test`), one
  comment a day that grows with each round. A FAIL that repeats, or that a
  session confirms, becomes a fix on the roadmap.
- **Off switch:** the repository variable `DAYTIME_TESTS` set to `off`.
  Running it by hand still works (Actions → "Daytime tests" → Run workflow,
  optionally with a kind).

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

**Installs keep the bunny being tested.** `tools/test-prs.sh` makes
`/etc/bunny-test-build` in the test VM before each test. A real install
carries it onto the new system, and the first switch there installs bunny's
package but keeps the installer's copy in `/usr/local/bin` and puts the
same bunny over the package's `/usr/bin/bunny` (doas and kernel hooks look
in `/usr/bin` first). So checks on an installed system, and the runner's start of it,
test this bunny rather than the last release. Only `bunny-package.sh`
removes the file, because it tests the real swap.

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

A test can also ask for a file from the repository: `# needs: file
docs/guide/src/start/installing.md` near the top puts that file, from the
commit being tested, at `~/installing.md` in the VM.

Helpers that several tests share, but that `lib.sh` shouldn't carry (it
comes from the runner's own checkout, not the PR's), go in
`tests/vm/helpers/` and reach the VM the same way: the Limine tests start
with `# needs: file tests/vm/helpers/limine-start.sh` and read it with
`. "$HOME/limine-start.sh"`. Files there aren't run as tests. That one
prints how full the firmware's settings store is and what's on the EFI
partition, and makes Limine and the kernel write to the serial port, so a
start that never answers shows in the runner's "last lines on its serial
port" how far it got.
`tests/vm/helpers/grub-start.sh` does the same for GRUB installs
(install-licences-prebuilt): it says which boot entry the firmware will
start, makes GRUB, the kernel and the end of the start write to the serial
port, and adds a line to `~/boot-check.sh` saying which entry started it.

`tests/vm/helpers/update-retry.sh` is for tests that run `bunny update`:
when Gentoo's mirror is caught changing, bunny refuses the download
(rightly) and nothing after it can be checked. Its
`update_until_mirror_settles` waits and tries again (four tries, three
minutes apart), and when the mirror never settles the test prints a
`LOOK  NOT TESTED: …` line with `not_tested_mirror` and stops, instead of
failing checks it never got to. Only that refusal is tried again; any
other failure still fails.

`tests/vm/helpers/ask-firefox.py` starts Firefox with no window and asks
Firefox itself which policies and settings it uses. It gives Firefox 5
minutes for each answer, because several VMs share the test machine. No
answer by then is a failure, said in one line.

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

### A build that a service runs (bunny as a package)

Some tests need the system itself to run the PR's build: the start-check
service and elogind's sleep script run `/usr/bin/bunny` first, and only
`/usr/local/bin/bunny` when there's none. The test VM is plain Gentoo with
no bunny package, so `doas install -m 755 "$HOME/bunny" /usr/local/bin/bunny`
works there. On a system where bunny comes from its package (any Bunny
Linux install, the G16 included) it doesn't:

- `/usr/bin/bunny` exists, so the service and the sleep script keep running
  the packaged bunny, not the build being tested;
- and a switch removes `/usr/local/bin/bunny` (the installer's old copy,
  replaced by the package), so the build disappears after the first switch.

On such a system, keep the packaged one aside and put the build in its
place, then put it back afterwards:

```sh
doas cp /usr/bin/bunny /usr/bin/bunny.packaged
doas install -m 755 ./bunny /usr/bin/bunny
# … test …
doas mv /usr/bin/bunny.packaged /usr/bin/bunny
```

A reinstall of the package (`doas emerge -1 app-admin/bunny-bin`, or
`app-admin/bunny` if you compile) also puts the packaged one back. A test
that installs a build should say which one ran: `look` at whether `/usr/bin/bunny` exists, as `tests/vm/check-after-sleep.sh` does.

### A Guide page, run as written

`tests/vm/guide-install-run.sh` runs the commands of the Guide's install
page (`docs/guide/src/start/installing.md`) in a fresh VM, in the page's
order, so a page that drifts from what bunny does fails here rather than
on a newcomer's computer. Each `sh` block on the page has a note right
above it, invisible on the website:

```markdown
<!-- vm-test: live-usb | answers: Enter, you, <disk> | expect: Dry run finished. -->
<!-- vm-test: new-system | expect: ✓ Config -->
<!-- vm-test: restart -->
<!-- vm-test: not-run | why: on the computer you use now -->
```

- `live-usb` blocks run in the test VM as root (it plays the live USB),
  with `bunny` being the build under test. The install goes onto the
  spare disk.
- `answers:` one per question, as the page tells the reader to answer:
  `Enter` for an empty line, `<disk>` for the spare disk's name,
  `<password>` for the test password. `adds:` options only the VM needs
  (`--ssh`, so the runner can log in), added to the end of a one-line
  command. `expect:` text the output must contain, as the page shows it
  (repeatable). `why:` says why, for the next person.
- `restart` ends the live USB part. `new-system` blocks become the
  `~/boot-check.sh` checks: the runner starts the installed system and runs
  them there as the account the answers made. They reach the build being
  tested (test installs keep it in `/usr/local/bin`; the test also keeps
  the packaged one aside as `/usr/bin/bunny.packaged` and puts the build at
  `/usr/bin/bunny`, and checks by checksum which one the page reaches),
  like every other VM test; what the packaged
  bunny (the last release) says is shown as a LOOK line.
- `not-run` blocks are listed in the report with their reason.
- A `sh` block with no note, or a note with no block under it, is a FAIL:
  a new command on the page has to say where it runs.

To see what it would run, without running anything:

```sh
GUIDE_LIST=1 sh tests/vm/guide-install-run.sh docs/guide/src/start/installing.md
```

The page reaches the VM through a `# needs: file <path>` line at the top
of the test: `tools/test-prs.sh` puts that file, from the same commit as
the test, in the VM's home folder.

### A test of the failure case (the risky parts)

A PR that changes a hotspot (`tools/root-paths.list`, explained in
[ROOT-PATHS.md](ROOT-PATHS.md#review-gates-the-hotspots)) also tests what
happens when things go wrong. Say which, near the top:

```sh
#!/bin/sh
# Boot menu: the undo entry survives a GRUB update.
# failure case: grub-mkconfig fails halfway; the old grub.cfg stays
. "$HOME/lib.sh"
```

and check it: break it on purpose (a fake failing tool earlier in `PATH`,
a full disk, `timeout -s INT`, `ANSWERS='n'`, a wrong disk name), then check
bunny's words and that nothing was left half done. The "Root paths" check
on the PR looks for that line.

### A test that cuts the power

A test can ask the runner to cut the VM's power and start it again, to see
what a power cut does to a switch (`tests/vm/power-cut-switch.sh` at two
chosen moments every night, `tests/vm/power-cuts-random.sh` at random ones
in the daytime): it
leaves `~/after-power-cut.sh` and ends. The runner reads that script, ends
the VM's QEMU with `kill -9` (no shutdown: whatever the VM still held in
memory is lost, as when the power goes), starts the same disk again, puts
the script back and runs it there, adding its lines to the test's. That
script can leave another `~/after-power-cut.sh` for a second cut (three at
most). Settings for after the cut go in the script itself, not in files on
the VM's disk, which may lose what was written just before the cut.

- Start whatever should be cut short in the background with every output
  redirected (`( … ) </dev/null >/dev/null 2>&1 &`): anything that keeps
  SSH's output open makes the runner wait for it, and the cut comes too late.
- The runner makes `~/.bunny-runner-cuts-power` before each test. A runner
  without it (one whose `tools/test-prs.sh` is older) can't cut the power:
  the test should say so and fall back to something smaller (killing bunny),
  not pass as if it had.
- If the VM doesn't come back, the FAIL line shows the last lines of its
  serial port.

### A test that needs a spare disk

Start the test with this line, right after the shebang:

```sh
# needs: spare-disk
```

The runner then gives that test's VM a fresh, empty 40 GB second disk
(`/dev/vdb` in the VM; nothing is on it, and it's thrown away afterwards).
That's for real installs: `bunny install --disk /dev/vdb …` runs for real,
then the test mounts the result and checks it. A real install takes 20–40
minutes (it downloads the stage 3 and prebuilt packages), so only tests that
are about the installer should ask for one.

To also **start the installed system**, the test leaves `~/boot-check.sh` in
its VM: checks to run on the installed system, printing `PASS …`/`FAIL …`
lines, with `# user: <name>` as its first line (the user the install made).
The test must install with `--ssh` and put `~/.ssh/authorized_keys` (the
runner's test key) into that user's home on the new system. After the test,
the runner starts the spare disk as its own VM, waits for SSH (up to 7
minutes), and runs the checks there.

If the test's VM doesn't answer when the runner asks for that file (it tries
for a minute), that's a FAIL too, so a start is never skipped quietly. The
same goes for `~/after-power-cut.sh`. A fresh VM that never comes up gets
one more try, with a LOOK line that says so.

If it never answers, the FAIL line shows the last 40 lines from the VM's
serial port (the firmware always writes there; GRUB only when its menu is
sent there too, since an installed Bunny's GRUB draws on the screen only; the
kernel only with `console=ttyS0` on its command line: the helpers above add
both), and a picture of the screen at that
moment, `<number>-installed.png`, is in the run's `vm-test-results` files.
By hand: start a VM with `SERIAL_LOG=serial.log MONITOR_SOCK=mon.sock`, then
`tools/bunny-vm.sh screenshot screen.png`.
