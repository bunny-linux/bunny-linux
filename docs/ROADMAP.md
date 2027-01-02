# Bunny Linux Roadmap

The working to-do list. The daily work session takes the **first unchecked
item that isn't blocked**, does it on its own branch, and opens a pull request
with VM test steps. The maintainer tests in the VM and merges.

Legend: `[ ]` to do · `[~]` PR open, waiting for testing · `[x]` merged
**(VM)** = can only be fully checked in the VM; the PR must include exact steps.

## This week's push, then a fixes-only week (the maintainer, December 16)

**The calendar** (moved up on December 17: the push finished a day and a
half early, and the maintainer asked to start the fixes-only week now).
**From the evening of Thursday December 17 to December 24: fixes only**
(week 2 of the two-week cycle: `main` on the G16 and in the VMs, one Guide
section re-read, a fresh VM install from the install page's own commands).
December 24: freeze; that build stays on the G16 over the weekend.
**Monday December 28: the release** (unchanged: the earlier start is extra
time for fixes, not an earlier release).

**Night sessions, from the night of December 17/18 to December 24:** take
the first unchecked item of "Fixes for the fixes-only week" below, one PR
each with its VM test, and mark it `[~]`. Nothing from the queue or the
0.3 bulk until the release, at any hour (this overrides the last
session's "0.3 bulk first"). When every fix is taken, stop and leave a
short note on the oldest open PR instead. A bug found in a report, or a
FAIL in a PR's automated VM test, still comes first.

**Until Friday, this list comes before the queue below.** Cut down on
December 16 (late evening) from 22 items to 7: everything merged this week
lands right before the fixes-only week, and that evening showed Bunny's
weak spot is vague messages and real hardware, not missing features. Night
sessions take the first unchecked item, one PR each to `main` with its VM
test, and mark it `[~]`. **When all seven are taken, stop: don't start
anything else from the queue or the 0.3 bulk this week;** leave a short
note on the oldest open PR instead. From December 19, only fixes.

1. [x] Config problems name the file and line (#436, merged December 17).
2. [x] The lock and a slot a package picks by itself: bunny asks (#437,
   merged December 17).
3. [x] The old network services stop starting after the NetworkManager
   move; that page's `sudo` (#438, merged December 17).
4. [x] 19a part 2 (a crash in an earlier start, a hardware error, missing
   firmware: #439) and 19b (the check runs after every start and reports:
   #440, which also reports what #439 finds). Merged December 17.
5. [x] 19d: broken configs whose messages must name the file and line
   (#443, merged December 17: 20 cases, TOML mistakes in plain words).
6. [x] Flatpak apps installed outside the config show in `bunny status`;
   `bunny add --flatpak` keeps them (#441, merged December 17).
7. [x] Queue 18: Ctrl+C during the install cleans up after itself (#444,
   merged December 17).

All seven are done (December 17). Nothing else starts this week.

### Fixes for the fixes-only week

Small, one PR each. New ones are added here as they're found (from the
G16, reports and the nightly runs); anything that adds a feature waits for
the cycle after the release.

1. [x] **The runner can test `main`** (#476, merged December 19; nightly at 12:40 AM Toronto, after the first PR run):
   `tools/test-prs.sh --main [tests]` and the "VM tests of main" workflow,
   nightly and by hand, results on the issue "Automated VM tests of main".
2. [x] **"Last change" names an update as an update** (#477, merged December 19). After `bunny
   update`, `bunny status` says "a switch, Dec 17, 12:46 PM" (seen on the
   G16, December 17): the notes only know a switch and a rollback. Record
   an update as its own kind and print "an update". Old notes without the
   kind keep reading as "a switch".
3. [x] **Status lines wider than 80 columns** (#478, merged December 19) (`daily/status-fits-80`): the item "`bunny status`
   lines wider than the window" further down (the Updates, security and
   Flatpak lines; a sentence that wraps, the command on its own line, and
   a test that every status line fits).
4. [x] **The start check after waking from sleep** (#479, merged December 18 after two real sleeps on the G16: both logged "after waking from sleep") (`daily/check-after-sleep`; from the testing
   debate, December 16, "Taken, for the fixes-only week"): run it again
   after a resume, and let `bunny status` tell "checked, fine" from "not
   checked".
5. [x] **The live USB's boot menu entry is cut off** on the G16's screen (#480, merged December 18 after the maintainer checked it on the G16: all four entries fit, "run from memory" reaches the live USB)
   (the item "The USB's boot menu entry … is cut off" further down):
   shorten `tools/iso/grub.cfg`'s entry to "Bunny Linux live USB (run from
   memory)" and put the rest ("then the USB can be removed") in the Guide's
   live USB page. Boot menus are a hotspot: the `root-path` label, the
   checklist, and a VM test that the menu still boots, with a
   `# failure case:` line (the other entry still boots too).
6. [~] **Unhappy path: Ctrl+C in the middle of `bunny apply`** (#321,
   Trust: "tests for the unhappy paths"). A VM test that starts an apply
   with a small change, interrupts it partway, then checks: the system
   is still on the old generation, `bunny status` says what happened in
   plain words, the next `bunny apply` finishes cleanly, and nothing is
   left half-written (`/etc/bunny`, the lock). If it finds a bug, fix it
   in the same PR when small; otherwise write it here as a new fix.
   PR: `daily/apply-ctrl-c`. Found and fixed: `bunny status` didn't say a
   switch had stopped (only "not applied yet", with "Last change" still
   naming the switch before); it now shows an **Unfinished** line with
   both ways on.
7. [x] **Unhappy path: a full disk during `bunny apply`** (#482, merged December 19) (same item of
   #321). A VM test that fills the disk to a few MB before an apply,
   then checks bunny stops before changing anything (or rolls back), says
   in plain words that the disk is full and what to free, and leaves no
   half-applied generation. Same rule: fix when small, otherwise a new
   fix here.

8. [x] **"Run from memory" shows a blank screen while it copies** (`daily/ram-copy-progress`; seen on
   the G16 from a Ventoy stick, December 18). The entry starts with
   `quiet`, so nothing shows while the whole image is copied into memory,
   which takes a long time and looks exactly like a freeze: people would
   pull the plug. Show one calm line that says what is happening and how
   far along it is ("Copying Bunny Linux into memory… 40%"), or the boot
   picture with a progress line, then the usual quiet start. Keep the other
   entries as they are. Boot menus and the startup image are a hotspot: the
   `root-path` label, the checklist, and a VM test that the entry still
   boots and shows the line, with a `# failure case:` line (the copy is
   refused or fails: a plain message, not a blank screen).

9. [x] **"This start wasn't checked" when an older bunny did check it** (#489, merged December 19; the morning review's two fixes, the notes file's time for real old notes and broken notes never "fine": `daily/older-check-notes-fix` [~])
   (seen on the G16 testing #479, December 18). Right after a new bunny
   replaces an old one, the check's notes are still in the old format (no
   start ID), and `bunny status` says "the bunny-boot-check service didn't
   run at its end", although it did. Say what is true instead, for example
   "checked by an older bunny; `doas bunny boot-check` refreshes it", with
   a unit test for old-format notes. In the same PR: PR test steps that put
   a build in `/usr/local/bin/bunny` don't work on a system where bunny
   comes from its package (the switch removes that copy, and the service
   and the sleep hook run `/usr/bin/bunny` first); say so in
   `docs/VM-TESTS.md` and use `/usr/bin/bunny` (keeping the packaged one
   aside) for tests on real machines.

10. [x] **Secure Boot, attacked on purpose** (#490, merged December 19: a changed kernel was refused, and so was a module with its signature cut off; the two known gaps showed as expected) (the maintainer, December 19:
    test it to find gaps, not only to see it work; `daily/secure-boot-attacks`,
    a VM test only). With Secure Boot on: every kernel and undo copy really
    signed (`sbctl verify`, the signature's maths); a kernel with one byte
    changed after signing must not start (the boot menu tries it first,
    then falls back); and two known gaps checked rather than assumed: an
    option added to the boot menu, and a module with its signature cut off
    (what NVIDIA's unsigned driver would meet). Known gaps are LOOK lines,
    real holes are FAILs. Once item 1 lands, this test joins the set run
    against `main` every night, with the other boot and undo tests. Left
    for later: a kernel installed by plain `emerge` stays unsigned until the
    next `bunny apply`, and `bunny status` doesn't warn about a kernel the
    firmware won't start.

**More tests for the rest of the week** (the maintainer, December 19: "make
0.2 as stable as possible"; tests and fixes only, so they belong in the
fixes-only week). Night sessions take them in order once 2 to 9 have PRs.
Each is a VM test that joins the nightly `main` run once merged; a problem
it finds becomes its own fix here.

11. [~] **Updating from the last release.** Everyone on 0.1 alpha meets
    0.2 by updating, not by installing fresh. A real install with the
    released bunny (`v0.2.0`, from the release downloads), then the
    installed system updated to this build's bunny and switched: it
    starts, `bunny status` is clean, undo still goes back to before the
    update. `# failure case:` the update stopped half-way (Ctrl+C), then
    run again.
    PR: `daily/update-from-release` (`tests/vm/update-from-release.sh`; a
    0.1 alpha system gets the new bunny in `/usr/local/bin`, as "Getting
    bunny" says for a downloaded release). Left for later: the same through
    `app-admin/bunny-bin` and `bunny update`, once a newer release is in the
    overlay.
12. [x] **The Guide's install page, run as written.** The commands in the
    manual-install pages' code blocks, taken from the Markdown in order
    and run in a fresh VM (questions answered as the page says). A page
    that has drifted from what bunny does fails here, not on a newcomer's
    computer. Only the "On the live USB" and "On your new system" blocks;
    the page marks any it can't run in a VM.
    PR: `daily/guide-install-run` (`tests/vm/guide-install-run.sh`; each
    `sh` block on the page carries a `vm-test` note saying where it runs).
    Left for later: the page's main path is encrypted, but the runner can't
    type a disk password at start, so the test answers "no encryption";
    the other Start here pages. Its first run (December 20) found that a
    fresh install's packaged bunny (0.2.0) says "⚠ Config … not in your
    config: bunny-boot-check" in step 8: fixed on `main` since December 17
    (bunny's own services aren't yours), so the next release fixes it for
    new installs. The test now checks the page against the build being
    tested (at `/usr/bin/bunny`; one in `/usr/local/bin` reads as the
    installer's leftover copy) and shows the packaged one's words as a LOOK.
13. [~] **Different configs, one each night.** A handful of `bunny.toml`
    files in `tests/vm/configs/`: minimal; Hyprland desktop; Limine with
    encryption; a few changed USE flags and one package compiled from
    source; Flatpak apps. One real install each night, rotating by the
    day of the year, so the nightly run stays about the same length.
    PR: `daily/configs-each-night` (`tests/vm/configs-each-night.sh`; five
    configs, all checked with `bunny check` every night, tonight's installed
    and started; `CONFIG=<name>` picks one by hand). Left for later: the
    encrypted one is checked on its disk but not started, since the runner
    can't type the disk password (a QEMU monitor `sendkey`, or TPM unlock).
14. [~] **`bunny status` warns about a kernel the firmware won't start** (`daily/status-unsigned-kernel`)
    (from 10): with Secure Boot on, a kernel in /boot not signed with your
    key (installed by plain `emerge`, or a signing that failed) gets a ⚠
    line saying it won't start and the command that signs it. A fix, with
    a unit test and a VM test (copy an unsigned kernel in, status warns).
15. [~] **Power cut in the middle of a switch.** The VM killed (not shut
    down) while `bunny apply` is installing, then started: it starts, status
    says the switch didn't finish, and the same command finishes it.
    `# failure case:` killed while the boot menu is being written (a
    hotspot: the menu must still start the system).
    PR: `daily/power-cut-switch` (`tests/vm/power-cut-switch.sh`; the runner
    cuts the power when a test leaves `~/after-power-cut.sh`, a change to
    `tools/test-prs.sh` that only counts once merged). Found reading the
    code and fixed: nothing flushed the boot menu, the startup images or
    the undo copies of kernels to the EFI partition (FAT) before going on,
    so a cut in the next half minute could leave them empty; bunny's own
    files were flushed but not their new names.
16. [~] **Daytime tests** (the maintainer, December 19: "my PC is almost
    always not doing anything"; `daily/daytime-tests`). One round an hour
    through the day, stepping aside whenever the desktop is in use, results
    on the issue "Daytime tests". The first two rounds: the same config
    installed twice must give the same system (`same-config-twice`), and
    add, undo, restart, again and again (`undo-cycles`).
17. [~] **A Bunny tinderbox** (a daytime round, after Gentoo's tinderbox;
    `daily/tinderbox`, `tests/vm/tinderbox.sh`):
    in a VM, `bunny add` random packages with random USE flag changes, one
    at a time, and keep every failure's output. The point is bunny's
    messages, not Gentoo's broken builds: each failure must say in plain
    words what happened and what to do (a ✗ line and a next step, never
    only emerge's output). Each round writes what it tried and what bunny
    said; a message that fails the check is a LOOK line with the output.
    Found by its first two runs (December 24), for a fix of their own:
    - [~] **A USE flag the profile doesn't allow is dropped without a word**
      (`daily/flags-the-profile-decides`: the Portage helper says which flags
      the profile decides).
      `[pkg."sys-apps/lm-sensors"] use = ["abi_s390_64"]` (a flag the
      amd64 profile masks): the switch said "✓ This system now matches
      bunny.toml", but the flag isn't on the package. `use_check.rs`
      only catches flags a package doesn't have; a flag in the profile's
      `use.mask` or `package.use.mask` (or forced on, for a `-flag`) needs
      the same ⚠ in `bunny check` and the plan, saying the profile decides
      it and how to see why (`portageq` or `emerge -pv`).
    - [~] **`systemd` on a package, on OpenRC: emerge's blocker text, unexplained**
      (`daily/systemd-flag-on-openrc`; December 27). `[pkg."app-misc/tmux"] use = ["systemd"]` pulls in
      sys-apps/systemd, which blocks systemd-utils; bunny suggested turning
      `systemd` on for dbus too, then quoted emerge's "Conflict: 2 blocks"
      wall ("Even with these, emerge still can't work out a plan"). The
      plain answer: the `systemd` flag needs systemd, and Bunny runs
      OpenRC, so leave it off. That last-resort message could also run its
      text through `bunny explain` itself rather than asking you to.
    - `dev-libs/glib 2.88.2` failed to build once in the clean test VM
      (bunny explained it well); not seen again in the second run. Watch
      the next rounds before calling it anything.
18. [~] **Fuzzing `bunny.toml`** on GitHub's machines, not the desktop: a
    `cargo fuzz` target for reading a config (and a host file), run an
    hour a day by a scheduled workflow; a crash is saved as a test case
    and opens an issue. Any panic is a bug: a broken config gets a
    message naming the file and line. PR: `daily/fuzz-config`
    (`.github/workflows/fuzz.yml`, `crates/bunny/fuzz/`,
    `crates/bunny/fuzz-cases/`; bunny became a library with a three-line
    `main.rs` so the fuzzer can call it). Half a million mutated configs
    before the PR: no panic; one message fixed (brackets nested 100,000
    deep got only "recursion limit exceeded" under the whole line).
19. [~] **Power cuts at random moments** (`daily/power-cuts-random`: the
    daytime round `power-cuts-random`, three cuts a round, each at a random
    second of `bunny apply`) (a daytime round, after 15): the
    VM killed at a random second during `bunny apply`, then started; it
    must start, and the same command must finish the switch. Each round
    tries a few different moments and notes when each cut came.
20. [ ] **Sorting the daytime results** (a scheduled session in the
    evening, not a PR): reads the day's comment on "Daytime tests", reruns
    anything that looks flaky, and puts what's real on this list as a fix.
    It doesn't open fix PRs (the night sessions do).

21. [~] **`bunny status`: a long label pushes its text out of line**
    (`daily/status-labels-line-up`: on `main` the column is already wide
    enough; now one width for every row, and the unit test and the VM test
    check every label) (seen reviewing #478, December 19): "Your services" is wider than the
    other labels, so its text starts a column later than every other row.
    Give the label column the width of the longest label, or shorten it
    ("Services (you)"). A unit test with the full set of labels.

**The Guide, reviewed by two other AIs** (its three new rules are in
CLAUDE.md, "Three more rules"; night sessions: take 24 to 34 before 13 to
21, the maintainer's call on December 20, so the Guide is in shape for the
release) (December 20, GPT-6 Luna read the
live pages; Gemma 4 saw the rules and a sample). Checked against the Guide;
only what held up is here. Guide changes are fine in the fixes-only week.

22. [x] **"Every change can be undone" promises too much** (December 20) (Guide's front
    page; the website's "Undo anything"). A rollback covers the system, not
    your files in /home, not hand edits made after that generation, not a
    dead disk. Say "changes bunny makes can be undone" and link the limits.
23. [x] **Undo a change: what a rollback throws away.** (December 20) A warning box: hand
    edits to /etc (or anywhere on the system) made after the generation you
    go back to are lost; /home isn't touched; a generation isn't a backup
    of your files. And the page's missing first line (rule: where you are),
    and "As your user" / "With doas" beside each command.
24. [x] **The "where you are" line on every page.** (`daily/guide-where-you-are`: all 38 pages in Start here, Desktops and Everyday tasks, one format, and `tools/guide-where-you-are.sh` checks it in the Guide's check.) About 30 pages in
    Start here and Everyday tasks open without saying who the page is for,
    what comes before and after. One line each; start with the most-read
    (Install a program, Check that everything is in order, Update, Undo).
25. [x] **Install Bunny Linux is too long (550 lines) and does too many
    jobs.** Keep one short main path; move making the USB, installing over
    SSH, writing a config first and troubleshooting to pages of their own,
    each linked with what skipping it costs. PR: `daily/guide-install-split`
    (the main path in seven steps, 378 lines; "Make the install USB drive",
    "Install from another computer (SSH)", "Write your config before
    installing" and "If the install goes wrong" under it).
26. [x] **Check that everything is in order: lead with the job.** Run this,
    here's a healthy result, a ⚠ or ✗ line means go to its link. The
    line-by-line reference moves to Going further. PR:
    `daily/guide-status-job` (the new page "bunny status, line by line"; a
    unit test keeps the page's healthy screen identical to what bunny
    prints).
27. [x] **Table of contents.** (`daily/guide-contents`) Merge "What to do first" and "Your first five
    minutes"; move "Helping test" out of the beginner path; move "Reading
    Gentoo's docs the Bunny way" into Start here; split "Graphics cards and
    CPU features" (drivers are a task, CPU flags are build tuning); add "Back
    up your files and your config" (generations aren't backups).

**Rollback, reviewed by another AI** (December 20, GPT-6 Luna read
`rollback.rs`; each finding checked against the code). Night sessions take
these right after 24 to 27. Both are hotspots: a `# failure case:` VM test,
the checklist and the `root-path` label.

28. [~] **Never a moment with no `@`.** (`daily/rollback-no-gap`) `bunny rollback` and the boot menu's
    undo (`boot/bunny-rollback.sh`) swap with two renames: `@` to
    `@replaced-<time>`, then `@restoring-<time>` to `@`. A power cut whose
    btrfs commit lands between them leaves no `@`, and the system won't
    start (fixable from a live USB, but nobody should have to). Fix: swap
    in one step with `renameat2(RENAME_EXCHANGE)` (`mv --exchange` in the
    startup image), then rename the old one to `@replaced-<time>`; and the
    boot script, on every start, finishes a half-done swap when it finds no
    `@` but a matching `@restoring-`/`@replaced-` pair. Run `btrfs
    filesystem sync` before saying "restart". Failure case: a VM test that
    stops after the first step (a fake `mv` that fails, then a reboot) and
    checks the system still starts.
29. [~] **A failed look for nested subvolumes stops the rollback.**
    `nested_subvolumes` turns a failed `btrfs subvolume list` into "none",
    so a rollback goes ahead and the restored system has empty folders where
    `/var/lib/docker` or `/srv` were (the data is safe in `@replaced-`, but
    it looks gone). Fix: a failed listing stops before anything changes, in
    plain words. Also: a failed `umount` of the temporary mount is said, not
    ignored. Failure case: a unit test with a runner whose listing fails.
    PR: `daily/rollback-list-fails` (rollback and `bunny clean` stop with
    nothing changed; a failed unmount is a note; a VM test with a fake
    `btrfs` and a fake `umount`).

34. [~] **"Edit it again? (no keeps the starter settings that work)" isn't
    true for `bunny install --new-config`** (found writing item 25's
    "Write your config before installing", December 20). Answering `n` with
    a mistake still in the file stops with "The config still has problems"
    and leaves the mistake in `bunny.toml`; with an early `--edit` the
    install stops. Only the late edit (`--config` with `--edit`, inside the
    new system) really keeps the starter settings. Either put the starter
    text back (and say so) or ask "Stop here? The file keeps your changes
    and its mistake", per caller. A unit test for each; then update that
    page's "If you see this" box and `tests/vm/guide-install-split.sh`'s
    LOOK line.
    PR: `daily/edit-again`. Per caller: `--new-config` and the early
    `--edit` stop and keep your edits (the question says so); the late
    `--edit` puts the config back and saves the edits as
    `bunny.toml.edited`. Also found: no answer (Ctrl+C, the end of the
    input) counted as yes and reopened the editor forever; it's now no.

Checked and not taken: names (a generation must be a folder in
`/.snapshots` starting `bunny-`; the boot script refuses `/` and `..`),
two rollbacks at once (`/run/bunny.lock` stops the second), and encrypted
disks (`/dev/mapper/...` mounts fine; the encrypted VM tests cover it).

**The Guide's shape, and Gentoo's choices** (the maintainer, December 20,
after reading the Guide PRs; checked against the Gentoo Handbook's install
chapters). Guide only, so they fit this week; night sessions take them
after 28 and 29.

30. [~] **Group the table of contents by job.** (`daily/guide-group-toc`:
    the groups fold, the page you're on opens its own; "How your desktop
    starts" joins *Your desktop* with item 32; USE flags come before "How
    programs are built", as the pages' own Before/After lines already had it.) Everyday tasks is one flat
    list of about 29 pages. Group it in `SUMMARY.md` (mdBook folds them):
    *Your desktop* (a section of its own: How your desktop starts, the
    desktops, Make apps look right); Everyday tasks as *Software*,
    *Keeping it healthy* (status, update, undo, back up, free up space,
    when something goes wrong), *Hardware*, *System and security*,
    *Gentoo's way of building* (how programs are built, USE flags, CPU
    features) and *More than one computer*; Going further as *Reference*
    and *Moving and testing*. No page changes, only where it sits; the
    "where you are" lines follow the new order.
31. [~] **"Choices Bunny makes for you, and how to change them"** (a new
    page near the top of Everyday tasks; `daily/guide-choices`). One table per install step, in
    the Handbook's order: what Gentoo lets you choose, what Bunny picks,
    and whether you can change it: ✓ (with its page), by hand (with a
    recipe), or not yet (said plainly, with a command to see what you
    have). From the Handbook review: the disk (btrfs only; GPT and UEFI
    only; LVM and RAID not yet), swap and zram, the stage (OpenRC only;
    multilib), profile, make.conf, mirrors, prebuilt packages, licences,
    time zone, **the locale** (the installer always writes `en_US.UTF-8`;
    nothing in bunny.toml changes it yet: say so, with the by-hand fix),
    firmware and microcode, the kernel (distribution kernel; your own
    configured kernel by hand), the startup image (dracut; ugrd planned),
    the boot menu (GRUB or Limine; systemd-boot and EFI stub not yet),
    the network (dhcpcd, NetworkManager, iwd; netifrc and a fixed IP
    address by hand), the logger (sysklogd; syslog-ng or metalog by hand),
    cron (cronie; dcron, fcron, bcron by hand), time sync (chrony), file
    indexing, shell completion, remote login (sshd), admin rights (sudo
    or doas), **how the desktop starts** (item 32), power management on
    laptops (none set up yet), sound (PipeWire; ALSA only by hand), and
    what isn't possible: systemd, musl, a BusyBox userland, mdev or eudev.
32. [~] **"How your desktop starts"** (`daily/guide-desktop-starts`) (the fork overview, first page under
    *Your desktop*): what a seat is (who gets the screen and keyboard),
    the session bus (D-Bus), where `XDG_RUNTIME_DIR` comes from, and how
    you log in (a TTY, greetd, SDDM, auto-login). Says what bunny does
    today (`[desktop] wayland = true`: elogind and D-Bus), which desktops
    need elogind (KDE Plasma), and that the other routes are coming
    (after-alpha item 16) with every combination tested. Says what each
    piece costs if you leave it out (no D-Bus: no portals, so no screen
    sharing or Flatpak file pickers; no NetworkManager; no Bluetooth).

**From the G16, December 20** (the #488 check on real hardware):

33. [~] **`bunny wifi` says "Connected" before you're online.** (`daily/wifi-online`) It prints
    `✓ Connected to <network>.` as soon as it joins, before the computer
    has an address and a DNS server, so a lookup right after can fail
    ("Temporary failure in name resolution"; a ping to an address worked
    seconds later). Fix: after joining, wait (up to about 20 seconds,
    with a line saying so) until a name resolves, then say "✓ Connected
    to <network>, and online."; if it doesn't, say what works and what
    doesn't in plain words ("joined the network, but no address yet:
    try `bunny wifi` again, or check the router"). Unit tests with a fake
    runner; the Guide's Wi-Fi steps show the new line. A fix, so it fits
    the fixes-only week.

**From the nightly runs, December 21 and 22:**

35. [~] **"VM didn't start": a VM left running blocks the next one**
    (`daily/runner-stale-vm`). #529 got "VM didn't start" in two runs in a
    row, #528 once, and the run of main on December 20 had 50 of its 87
    tests end that way, while its summary said only "5 of 87 failed". Each
    PR run ended with QEMUs still running and a lone swtpm for each VM
    that didn't start: a VM that didn't power off after its test kept the
    lane's port and firmware file, so the next QEMU couldn't start (and SSH
    could reach the old VM instead). Fix: the runner ends a VM's QEMU when
    it doesn't power off, gives up at once when QEMU ends and says why,
    refuses a VM an earlier test left running, and counts "VM didn't start"
    as a failure (✗) with the reason on the PR. Not a hotspot; it changes
    `tools/test-prs.sh`, which the runner uses from main.
36. [~] **Secure Boot tests fail on main: "no space left on device"**
    (`daily/fix-secure-boot-tests`). The run of main on December 22 had
    secure-boot-vm, secure-boot-attacks and secure-boot-honest-checks
    all stop at `bunny secure-boot enroll`: sbctl couldn't write the KEK
    variable because the firmware's variable store was full. The VM's
    firmware settings (OVMF_VARS.fd) aren't part of the disk snapshot, so
    whatever the daytime rounds and hand runs (one VM, no lanes) wrote there
    stayed for every later test, and each night's lanes start from that copy.
    Fix: a snapshot keeps its own copy of the firmware settings and
    restoring it puts them back; the tests print how full the store is at
    the start and before enroll; and bunny says what to do when a real
    computer's store is full (crash records, then a restart). Likely, not
    proven: the next run's LOOK lines say.
37. [~] **A system installed with Limine doesn't answer in the runner**
    (`daily/fix-limine-start`; main-test, December 21 and 22:
    limine-undo and boot-tools-first, and limine on the 21st). The firmware
    starts `\EFI\limine\BOOTX64.EFI` and nothing more showed, because
    Limine and the kernel wrote only to the screen. With the serial port on
    (this PR, December 23), it starts completely (sshd up) but dhcpcd says
    "no valid interfaces found": no network card, so no SSH. Not Limine's
    fault: a GRUB install did the same (rollback-no-gap, December 22), and
    the same test had network on its first run. The tests now also write
    the network's state to the serial port at the end of the start; the
    fix follows from what that shows. Separately, the runner's firmware
    settings store is the small 56 KiB one with 9 KiB free (Secure Boot's
    "no space left on device"): a fresh 4 MB `OVMF_VARS` for the runner.
38. [~] **apply-ctrl-c fails on main: the test looked for the old wording**
    (`daily/fix-ctrl-c-test`). The run of main on December 22 failed "it
    says how to finish it" and "it says how to undo it": the test looked
    for "  bunny switch" and "  bunny rollback", but `bunny status` prints
    "doas bunny switch" and "doas bunny rollback" (sudo on a sudo system),
    as its code, its unit tests and the Guide all say it should, since the
    commands need root. Fix: the test looks for the doas lines, at their
    exact indent. bunny itself is unchanged. Merged December 23
    (#538); the branch's own test, which only ran apply-ctrl-c a second
    time, is deleted.
39. [~] **Every test still starts with full firmware settings on the test
    machine** (`daily/blank-firmware`; main-test, December 24: the four
    Secure Boot tests found `Boot0007` and 9 KB free, after 36 was
    merged). `tools/bunny-vm.sh blank-settings` named the VM's own used
    `OVMF_VARS.fd` whenever the VM folder has its own `OVMF_CODE.fd`, as
    the test machine's does (send-vm.sh sends it), so the snapshot's
    "blank" copy was the used one. Fix: blank-settings finds the firmware
    package's blank file of the same set (the same code file, or the same
    sizes), or the one send-vm.sh now sends along, and stops with a plain
    message otherwise; never the VM's own. test-prs.sh replaces the used
    copy saved on the test machine once, by itself. Only shows on main
    after the merge: the runner's tests use main's tools.
40. [~] **An installed system that never answers, with a silent serial
    port** (`daily/installed-start-silent`; main-test, December 23 and 24:
    install-licences-prebuilt, and guide-install-run on December 23). The
    firmware failed to load an old `Boot0007` "Bunny Linux" (a disk that
    isn't there), started the disk's fallback copy of GRUB, and then
    nothing: GRUB draws only on the screen and the kernel had no
    console=ttyS0. The same old entry is in front of the starts that work
    (bunny-package, the same install, passes every night), so it's likely
    not the cause by itself; the cause isn't proven. Not fixed yet:
    install-licences-prebuilt now says which boot entry the firmware will
    start (and which old ones point at other disks), makes GRUB, the
    kernel and the end of the start write to the serial port, and the
    start that works says which entry started it. The fix follows from
    what that shows; it may be the no-network start of 42
    (`daily/start-without-network`) or go away with the blank firmware
    settings (`daily/blank-firmware`). Delete tests/vm/installed-start-silent.sh
    once the cause is known: it runs install-licences-prebuilt a second
    time.
41. [~] **update-keep-going fails on main when Gentoo's mirror is changing**
    (`daily/update-test-mirror`; main-test, December 24). The download
    caught the mirror mid-update ("Manifest verification failed"), bunny
    rightly refused it and changed nothing, and the test's five checks
    after the update failed without testing anything. Fix: the test waits
    three minutes and runs the update again, up to four tries in all, and
    prints a "NOT TESTED" LOOK line instead of FAILs when the mirror never
    settles (`tests/vm/helpers/update-retry.sh`). bunny is unchanged.
42. [~] **Some starts have no network card** (`daily/wait-for-udev`; found
    by rollback-no-gap from December 22, narrowed down by
    `daily/start-without-network` and `daily/drivers-at-start`). Gentoo's
    `udev` service (udev-init-scripts 35) starts udev with
    `command_background=yes` and doesn't wait until it listens, so
    `udev-trigger`'s request for the devices already there can be lost: no
    module is loaded, network and graphics drivers included. Seen only with
    several VMs busy at once; sixteen quiet starts in a row were fine. Fix:
    a `start_post` in `/etc/conf.d/udev` that waits for
    `udevadm control --ping` (`udev_ready.rs`), on new installs, by a switch
    and on the live USB. Worth reporting to Gentoo (the maintainer decides).
43. [~] **Tests ran half a bunny** (`daily/whole-builds`; PR tests,
    December 24, 12:55 UTC). Four of five builds were cut short on their
    way to the test machine, the download step still said "success", and
    every bunny command crashed ("Segmentation fault"), #298's included,
    whose same commit had passed 80 minutes earlier. Fix: each build carries
    its checksums; the test machine checks them, downloads once more, and
    otherwise says "not tested" (`tools/test-box/check-builds.sh`). bunny is
    unchanged. (42 is `daily/start-without-network`.)
44. [~] **A power cut while a switch removes a package leaves it half
    done, and the same command can't finish it** (found by
    `power-cuts-random`, #558's run of December 25, 12:53 UTC; serious:
    the promise is "run the same command again"). Step 3 writes the world
    file (Go gone) before step 6 removes anything, so after the cut the
    plan was empty, `bunny apply` said the system matches, and the note
    (`/var/lib/bunny/unfinished.toml`) stayed. PR:
    `daily/finish-unfinished-removal`: a switch's note makes the plan
    non-empty, the plan removes what the backup's world file still had
    installed, and `bunny plan` / `bunny diff` say a switch didn't finish.
    (#558's copy of this list has the same item as `[ ]`.)
    - [~] **A power cut while it installs: what was left never comes**
      (`daily/finish-the-install`; the daytime test `power-cuts-random`,
      December 31, worked out January 1 on the issue "Daytime tests"). The
      switch had written its files and installed the package you asked for,
      so nothing differed from the config: bunny said it was done, with other
      packages still waiting. Now finishing a stopped switch always asks
      emerge what's left. Not in this fix: a cleanup that emerge refuses
      still counts as success, with only a note that doesn't say why.
45. [~] **"VM didn't start": the VM's software TPM wasn't ready in time**
    (`daily/swtpm-ready`; the runs of main, six times up to December 25,
    10:20 UTC, boot-tools-first that time). `tools/bunny-vm.sh run`
    started swtpm and waited one fixed second; on the busy test machine
    QEMU sometimes came first and stopped at once ("Failed to connect to
    …/tpm/sock: No such file or directory"), so nothing of the test ran.
    Fix: wait until the socket is there (up to 30 seconds), stop with what
    swtpm said when it doesn't come, and end an swtpm left from the same
    VM's last start. Not a hotspot; the runner uses main's bunny-vm.sh, so
    it shows only after the merge. The other "VM didn't start" lines of
    those runs (no answer on SSH within 5 minutes) aren't this.
46. [~] **The daytime undo cycles fail the same 12 checks every time**
    (`daily/undo-cycles-first-lock`; issue "Daytime tests", December 19,
    21 and 25). After each undo, `bunny diff` found packages "locked, not
    installed" (`net-libs/nghttp3`, `net-libs/ngtcp2`). The test's mistake,
    not bunny's: `bunny import` writes no lock, so #507's "put bunny.lock
    back too" had nothing to put back, and the lock the first `bunny add`
    wrote (with what that add brought in) stayed after the undo. Fix: the
    round runs `bunny lock` before the first cycle and puts that lock back
    after each undo; the FAIL shows the start of `bunny diff`, not its end.
    bunny is unchanged. (44 is in #560.)
47. [~] **`bunny diff` says the system doesn't match, but lists nothing**
    (`daily/diff-lists-everything`)
    (found by #562's VM test, December 26). On a fresh test VM, `bunny
    diff bunny.toml` prints only "Comparing bunny.toml with this system."
    and "To make the system match your config: bunny switch", and exits 1.
    `Diff::is_empty` uses `Plan::is_empty`, which counts changes that
    `Diff::render` never shows: the check after a sync, firewall rules, the
    console font, waiting for udev, the start check, microcode, dark mode,
    the DNS cache, Flatpak, bunny's own copy, Secure Boot keys and the
    profile. Fix: every change that counts gets a line in `bunny diff`
    (a unit test that builds a plan with each one and checks the output
    isn't just the header), and the Guide's diff page says so. It also
    keeps the daytime undo cycles red after fix 46: the undo brings the
    fresh state back, with the same unlisted change.
48. [~] **"It didn't answer on SSH": say why** (`daily/failed-start-picture`).
    From December 23 to 26 a fresh test VM didn't answer six times, always
    in a test with a spare disk (those run first, three installs side by
    side), never in the others. Likely cause, not proven: fix 42's udev
    race, because the test VM's saved starting point was made before that
    fix. The runner only said "no answer". Now it also says which drivers
    run and keeps a picture of the screen. If the next one says "network:
    no driver", the starting point needs fix 42 too (a `bunny switch` in
    it, then `--setup` and `send-vm.sh` again); if not, the picture says
    where to look.
49. [~] **NVIDIA's `kernel-open` flag is gone from Gentoo**
    (`daily/nvidia-kernel-open`: the flag is out of `bunny hardware` and the
    Guide. Worse than the flag: the newest drivers don't work with cards
    from before the GTX 16 series, so those are told to stay on 580. Later:
    a setting in bunny.toml for that instead of a file by hand) (seen December
    27). Every driver from 595 on (the stable one included) always uses the
    open module, and the flag was removed. `bunny hardware` and the Guide's
    "Set up your graphics card" still tell people to add it, so they get a
    warning about a flag that doesn't exist. Suggest it only where the
    driver still has it.
50. [~] **A repository's server error stops Hyprland's install, and bunny
    blames your connection** (#566's run of December 28, `daily/hyprland-install`;
    likely also the `configs-each-night` FAIL on main of December 27).
    Codeberg answered hyproverlay's download with a 504. bunny said "Check
    that this computer is online", tried once, and the first switch
    stopped. Worse: the failed download left an empty
    `/var/db/repos/hyproverlay`, which bunny took for a finished one, so
    "run this again" skipped it. Now a 5xx answer is tried three times,
    30 seconds apart, and blamed on the server; an empty folder is
    downloaded again; and the VM test says NOT TESTED (not eleven FAILs)
    when the server never answers.
51. [~] **check-after-sleep failed once on main** (December 28;
    `daily/check-after-sleep`). A mistake in the test, not in bunny: the
    start check writes its log and then the notes `bunny status` reads, and
    the test asked for the status as soon as the log was there. On the busy
    test machine the notes weren't written yet. The test now waits up to 30
    seconds for them.
52. [~] **The install list hides a package you asked for with a slot** (the
    G16, December 29). With `www-client/firefox:rapid` in the config, bunny
    compares that name with emerge's `www-client/firefox` and finds no
    match. So Firefox was listed as something the others need, folded away
    under "… and 4 more", and the tip that a ready-made version exists
    didn't come (`render_merge_list` and `prebuilt_alternatives` in
    `emerge.rs`, "Install these?" in `apply/install.rs`). The same mistake
    is in `missing` (`install/first_config.rs`): a config that names a boot
    package with a slot looks as if it lacks it, and the first switch is
    skipped. Compare without the slot, as `left_out` already does, in one
    shared function, with a unit test for each place.
    (`daily/asked-with-a-slot`; it also reads emerge's own text right when
    a name there has a slot, the backup way bunny gets its list. And
    #605's VM test found the worst of these, December 30: with one slot
    installed and another one asked for, `is_installed` said yes, so bunny
    installed nothing and offered to remove the old one.)
53. [ ] **"Add this to your config" always shows the lines to write** (the
    maintainer, December 29: "it would have been more valuable if it just
    provided directly what it would need to be written"). One small shared
    function prints them, with the file they go in, so every message looks
    the same. In this order, a pull request each if it gets long:
    - [~] **"To install this, these settings need to change"** (`switch.rs`,
      `daily/show-the-lines`).
      Today it lists packages and `~amd64`, never the lines. Show the lines,
      then ask one question: add them for you (Enter), or write them
      yourself? No: show them again, with the file, and stop. Today a no
      only says "Nothing was changed.", and after four rounds it says "Add
      the settings above" with no lines either. A long list shows its first
      few packages above the question, and all of them after a no.
    - [~] **A setting to never be asked** (`[system] needed_settings =
      "show"`, `daily/show-the-lines`): bunny then only shows the lines and
      stops. The default stays "ask". No setting that writes them without
      asking.
    - [~] **"Add them to `services`" / `repositories` / `packages`** for what's
      set up but not in the config (`plan.rs`, `status.rs`,
      `daily/lines-for-lists`). A repository
      on Gentoo's list needs only its name, so show that line. For one that
      isn't, say to look at its own page or GitHub. bunny never adds a
      repository by itself.
    - **`bunny hardware`:** its block can be pasted, but the NVIDIA driver is
      only described in a sentence below it (goes with fix 49).
    - [~] **Named, but not shown, and mostly without the file:** Wi-Fi with no
      iwd (`commands/wifi.rs`), `getbinpkg` (`make_conf.rs`), `admins`
      (`security.rs`), Flatpak itself (`flatpak.rs`)
      (`daily/lines-for-settings`). The start check's advice to add yourself to
      `admins` was wrong: it only shows when there's no user at all.
    - **The same for the boot code's messages** (hotspot files, so a pull
      request of their own, after #653): Secure Boot (`secureboot.rs`,
      `commands/secure_boot.rs`) and `undo_entry` (`apply/boot_menu.rs`).
      `Lists::add_to_section` is for lists; these two are `true` or `false`,
      and `secure_boot` goes in this computer's own file.
    Already right, and the example to follow: a single USE flag, testing
    version or licence (`explain.rs`), the lock (`lock_hold.rs`) and
    developer mode (`commands/report.rs`).
54. [~] **When bunny.lock holds back several packages, ask once** (the G16,
    December 29: the newest Firefox needed newer nspr, nss and libaom).
    emerge names only the first package that's held back, so bunny asked
    about each in a round of its own: the whole plan again, "Apply these
    changes?" again, a search of a minute or two again. The rounds also
    count towards the limit of four (`RESOLVE_TRIES`), so a program that
    needs five packages from the lock stops halfway although every answer
    was yes. Find all of them first, then show one list and ask once: let
    them all through for this switch, or stop. Don't show the plan again
    or ask "Apply these changes?" again after a yes when only the lock's
    answer changed. bunny.lock still never lets anything through without
    asking. VM test: three held packages, one question; a no changes
    nothing (`tests/vm/lock-slot-choice.sh` has the stand-in packages).
    (`daily/lock-ask-once`. Found on the way, and fixed there: when a program
    needed a testing version as well, emerge words the lock's hold another
    way, and bunny didn't recognise it and stopped.)
55. [~] **The daytime undo cycles are still red after fixes 46 and 47**
    (issue "Daytime tests", December 29, twice: the same 12 checks). The
    undo itself works: the VM starts again and `tree` is gone. Now that
    `bunny diff` lists everything, it shows what's left: the start check and
    the console font, "still to set up by bunny". Likely the test's mistake,
    not bunny's (read in the code, not proven yet): the round
    (`tools/test-box/daytime.sh`) imports a config on a plain Gentoo VM and
    never runs a switch before the first cycle, so each undo rightly goes
    back to a system that bunny hasn't set up. Fix: run one `bunny switch`
    first and check that `bunny diff` finds nothing, then start the cycles
    from there. Keep the check after each undo as strict as it is.
    (`daily/undo-cycles-switch-first`)
56. [x] **No test started its installed system any more, and still said ✓**
    (from the night of December 30: 0 of 19 on `main`; `daily/own-run`,
    #613). `bunny install` shared `/run` with the system it runs on. A new
    openssh in the new system then restarted the SSH server outside it,
    which didn't come back. The runner took the VM's silence for "no start
    wanted". Someone installing over SSH was locked out the same way. #613
    (merged December 30) gives the new system its own `/run`, and the runner
    says FAIL when it can't start the system. A ✓ from a real install in the
    night of December 30 doesn't count as a full pass.

Added December 17 (late) so the two spare night sessions find problems
rather than add features: 6 and 7 are tests first.

Added December 30, for the fixes week of January 4 (an outside review: three
other AIs, each asked the same five questions; their claims were checked
against the code and the Guide):

57. [ ] **Test: a real GRUB update, then an undo, then a restart.** GRUB's
    boot code on the EFI partition is never rolled back (the Guide's "What
    bunny promises" says so), but the system it belongs to is. On a normal
    install the boot code, its modules and the menu are all on the EFI
    partition, so they should stay together. No test proves it:
    `unhappy-vm.sh` only makes `grub-install` fail. VM test, with GRUB as the
    boot menu: rebuild `sys-boot/grub` in a switch so bunny refreshes the
    boot code, `bunny rollback`, restart, and check that the older system
    starts and that `bunny status` is all ✓. The same again from the boot
    menu's undo entry. Then an encrypted install and one with Secure Boot on
    (is the refreshed boot code still signed after the undo?). If one of them
    doesn't start, the fix comes before anything else on this list.

Added December 30, from #594's VM test (reproduced by hand the same day;
the fix is in `daily/keep-glibc`):

58. [~] **A fresh install's first switch can stop on glibc, on days when
    Gentoo's package list is behind its ready-made packages.** The list is
    made once a day (00:45 UTC). On December 30, glibc 2.44-r7 was marked
    stable a few minutes later, and the ready-made packages were built
    against it right away. So `bunny install` took glibc 2.44-r7 (libksba's
    ready-made copy needs it), and then the first switch, with a list that
    still called 2.44-r7 a testing version, wanted to go back to 2.43-r8.
    glibc refuses to go back, so the switch stopped: the system starts, but
    without the packages in the config. `bunny switch` keeps stopping until
    a newer list is there. An installed system can meet the same after
    `bunny update`. Fix: never plan to take glibc back to an older version.
    Keep the installed one when Gentoo's ready-made package calls it stable,
    for as long as the list is behind, and say so in one line. If that isn't
    possible, say what happened and that `bunny update` tomorrow fixes it,
    not "remove glibc from your config". Check what other packages do in the
    same case (going back is allowed for them). VM test: a package list from
    before the change with today's ready-made packages, or a stand-in for
    both; the first switch finishes. And the install tests must fail when
    the first switch didn't finish: `own-run.sh` said ✓ the same day.
    (#618 accepted the installed version while the list called it testing.
    #605's test found the case that misses: a list so old that it doesn't
    have that glibc at all, on any computer that hasn't synced for a while.
    `daily/glibc-old-list` masks every glibc older than the installed one
    instead, which covers both.)

59. [ ] **The full VM test can run on a fixes branch, not only on `main`.**
    Needed before the first small release (January 9 or 10, see
    `docs/RELEASING.md`): that one is made from `fixes/0.3`, and the full
    test only knows `main` today ("VM tests of main", `tools/test-prs.sh
    --main`). Add the branch as an input when it's started by hand, run that
    branch's own tests on its own build, and say the branch's name in the
    result. Only `main` and `fixes/…` branches of this repository, nothing
    else, since it runs on the maintainer's computer. Nights keep testing
    `main`. Then make the branch and copy this cycle's fixes onto it, with a
    list of what's in and what waits, and why.

60. [ ] **`bunny update`: a "no" after Portage was updated leaves the old
    lock.** For the fixes week from January 4, before `bunny update <package>`
    is built. Found in the code on December 30, not tried on a system yet.
    `bunny update` updates Portage first, on its own, then shows the rest of
    the list and asks. Say no there, and bunny says "Nothing was changed."
    and puts back the pins of the old lock. But Portage was changed, and the
    pins now forbid the version that's installed, so the next `bunny switch`
    may want to go back to the older one. On December 30 that older one had a
    security hole (GLSA 202612-02). Fix: when Portage was updated first,
    write its new version into the lock and the pins, and say so: "Portage
    was updated to …. Nothing else was changed." VM test: an older Portage, a
    no at the list, then a switch that leaves Portage alone.

61. [ ] **A security review of bunny, part by part** (the maintainer, December
    30). From Monday, January 4, right after fix 60, so what it finds can go
    into the small release around January 9. It's done together with the
    maintainer, not by a daily session on its own. In this order:
    1. **Text that root acts on:** the config (also someone else's), host
       files, package, file and service names, and what other programs print.
       Can any of it become a command, or a line in a file that a shell or
       Portage reads?
    2. **Secrets:** the disk password, Wi-Fi passwords and Secure Boot keys.
       Not in logs, reports, recordings, the process list, backups or
       `bunny publish`.
    3. **Downloads:** the USB image, bunny itself, overlays, ready-made
       packages. What checks each one, and what happens when the check fails?
    4. **Files and rights:** who can write to the files and folders bunny uses
       as root, temporary files, links that point somewhere else.
    5. **GitHub and the test machine:** what a stranger's pull request, issue
       or comment can reach, what the workflows' tokens may do, and what the
       test machine lets in.
    6. **What happens half-way:** a step that fails or is cut off. Is
       something left open, unsigned or readable that shouldn't be, and does
       bunny say what's really there, or only what it meant to do?
    7. **Somebody else's config:** what does `bunny plan` show before a cloned
       config is applied, and can anything happen before you've said yes?
       Everything it can do as root has to be visible there.
    - (6 and 7 came from an outside review of this plan by other AIs, December
      30.)
    - Several reviewers per part who don't see each other's findings. A finding
      counts once a test shows it, and the test stays.
    - **Serious findings aren't written in public before they're fixed:** no
      issue, pull request, commit message or roadmap line. The maintainer
      hears first, and they go through GitHub's private reports.
    - At the end: what was looked at (with bunny's version and the commit),
      what was found and fixed, what wasn't looked at, and by whom, in
      `SECURITY.md`. It's a review, not proof, and it doesn't replace someone
      from outside.

62. [ ] **Turning on ufw allows SSH on port 22, also when sshd listens
    somewhere else.** Found in the code on December 30, after an outside
    review asked about it. With another `Port` in `sshd_config`, the plan says
    "allow SSH", but the real port stays shut, so someone connected over SSH is
    cut off. Fix: read the port(s) sshd really uses, including the files
    `sshd_config` includes, and allow those. VM test: sshd on 2222, ufw turned
    on over that connection, a new connection still gets in; and port 22 stays
    closed.

63. [ ] **gcc never updates on a processor with fast and slow cores when
    `cflags` has `-march=native`** (the G16, December 30). The two kinds of
    cores report different cache sizes, and gcc's ebuild stops on purpose:
    "Varying l1-cache-size found, aborting". bunny kept gcc back and said
    "Often a newer version fixes it: run `bunny update` again in a few days".
    That's wrong here: it stops the same way every time. Fix: recognise the
    message, say what it is in plain words, and give the line to write, with
    the processor's exact name (`-march=<name>`, which bunny can ask the
    compiler for; the Guide's "Your processor's exact name instead of
    -march=native" does it by hand). Better still, never get there: when this
    computer has both kinds of cores, the installer's starter config and `bunny
    hardware` write the exact name instead of `native`. The Guide's compiling
    page gets an "If you see this" box. Test: the explanation from a saved log,
    and the choice from a made-up list of cores (a VM has only one kind).

64. [ ] **Firefox starts clean: no Gentoo page, no Gentoo bookmarks** (the
    maintainer, December 31: "what if we just allowed it so that Firefox was
    just clean?"). For the fixes week from January 4, after fixes 60, 62 and
    63. No page of ours instead: that would be the same thing with another
    logo, and it would contact our website without anyone asking.
    - **The cause:** `www-client/firefox` installs a small file,
      `distribution/distribution.ini` in Firefox's own folder. It opens
      gentoo.org at the first start, and adds five bookmarks to the toolbar
      and a "Gentoo" folder to the bookmarks menu. `firefox-bin` doesn't have
      the file.
    - **Tried on December 31** with Mozilla's Firefox 162.0.2 and Gentoo's
      file, by hand, not on a Bunny system: the policies
      `OverrideFirstRunPage` and `OverridePostUpdatePage`, both empty, give
      the normal home page. They don't remove the Gentoo bookmarks (nor does
      `NoDefaultBookmarks`); only leaving the file out does. After an update
      no extra page opened, with or without the file.
    - **How:** when Firefox is in the config, bunny leaves the file out with
      `INSTALL_MASK`, for this package only, the way it already does for one
      of GRUB's files (`boot/tidy.rs`), and sets the empty first page in
      `/etc/firefox/policies/policies.json`. Check that it works for the
      ready-made package too, for the long-term Firefox, and for a Firefox
      that's already installed (its file is still there until the next
      reinstall).
    - **Clean without writing anything.** One line in the Firefox part of
      `bunny.toml` brings Gentoo's page and bookmarks back; its name is still
      to be chosen.
    - **Somebody's own `policies.json` is never changed**, whether it's there
      already or comes from `[files]`. bunny says so, and the Guide shows the
      lines to add.
    - The plan shows both changes before they happen, and undo takes them
      back. Bookmarks that are already in somebody's profile stay: bunny
      doesn't touch personal files.
    - Turning off tracking stays a choice (the Guide's "Quieter Firefox"
      page). Without it, Mozilla's own privacy notice still opens once, in a
      second tab.
    - VM test: a fresh Firefox profile opens one normal home page without
      Gentoo's bookmarks; the line in `bunny.toml` brings them back; and the
      failure case, somebody's own `policies.json` is the same, byte for byte,
      after the switch.
65. [ ] **The known problems next to the download, and two more questions in
    the bug form** (an outside review, January 1). For the fixes week from
    January 4, and merged together with the small release at its end, because
    the list has to match the version people download.
    - `site/download.html`, in "Before you install": the release's known
      problems, one line each in plain words, with a link to the release
      notes. Only what is still true: the unfinished package removal (fix 44)
      and `bunny diff` missing changes (fix 47) are fixed on `main` since
      0.3.0, so they leave the list when the release has them.
    - `docs/RELEASING.md`: one step, "the download page's known problems match
      the release notes", so the list doesn't go out of date.
    - `.github/ISSUE_TEMPLATE/something-went-wrong.md` also asks for the bunny
      version (`bunny --version`) and, for an install, whether it finished and
      where it stopped.
    - Test: `website-download-honest.sh` checks that the list is there and
      links to the release notes. Failure case: the test fails on a page
      without it.
66. [~] **The full test of `main` lost its results when its time ran out**
    (the night of January 1; `daily/main-test-time-limit`). The installs were
    slow that night. At 8 hours GitHub stopped the run: 14 of its tests were
    done, all real installs, and even those results were thrown away. The
    night before had finished with only 20 minutes to spare. Now no new test
    starts after 8 hours, the ones running get to finish, and the comment
    names what wasn't tested. The quick tests go first, so a slow night
    misses a few installs instead of everything else. Why the installs were
    slow isn't known yet. Still to do when that's known, or when normal
    nights reach 8 hours too: make the full test shorter (33 real installs
    take most of it).

66. [ ] **After a power cut, the same command doesn't install what was left**
    (the daytime test `power-cuts-random`, December 31; worked out January 1
    on the issue "Daytime tests"). The power goes while `bunny apply`
    installs several packages, after the one you asked for is in. The same
    command then says it finished, and never installs the rest: `needs_emerge`
    (`apply/mod.rs`) doesn't look at `plan.unfinished`. The next removal can
    fail quietly because of it. Ask emerge again when a switch was cut short,
    and correct the plan's words about it. VM test: a stand-in `emerge` that
    kills bunny when the real install starts, a changed USE flag on a small
    installed package, and after the same command the flag is really in
    `/var/db/pkg`. `power-cuts-random` should print what bunny said when Go is
    still there.

67. [x] **Two tests failed on main, and bunny was right** (the night of
    January 2; `daily/fix-two-main-tests`). `update-keep-going` wanted
    screen on exactly one line of `bunny.lock`; since #638 the lock also
    notes the USE flags, so there are two. It now looks for screen's version.
    `quieter-firefox` gave Firefox 60 seconds to answer, which is too short
    when the VMs are busy: 5 minutes now, and no answer still fails.
68. [ ] **One stray tap in Limine's menu starts an undo** (the maintainer, on
    the G16, January 2: "very sensitive to the point that I accidentally
    clicked undo"). Limine follows the mouse and the trackpad, and a tap on
    "Undo the last change" starts it right away. Nothing asks first. For the
    fixes week from January 4. The maintainer's design, the same day: a list
    of what you can undo, and each one asks before it starts.
    - One folder, "Undo a change", in place of "Undo the last change" and
      "Earlier versions". In it, the last five changes, newest first: the
      date, and what it was ("Jan 2, 9:12 AM   + blender").
    - Each change is a folder too, with two lines: "Yes, undo it" and "No,
      start Bunny Linux as it is". So no single tap starts an undo.
    - Going back to an older change undoes the newer ones as well, because the
      whole system goes back. Its line says so: "Yes, undo this and the 2
      newer ones above it".
    - The line at the bottom of the screen says it before anything is opened:
      "Goes back to before this. Newer changes go too. Asks first". Three AIs
      got the same menu without an explanation (January 2): one expected only
      that one change to go. All three understood the "Yes" line.
    - It also says that an undo can be undone. bunny keeps the system from
      before it, but nothing in the menu said so, and none of the three was
      sure. So "Yes" gets "Your own files stay, and you can come back from
      this too", and the system from before an undo is first in the list.
    - The mouse stays on: the maintainer likes it. Limine has a setting to turn
      it off (`mouse: no`), so that can be a line in `bunny.toml` later.
    - Limine 12.9.3 shows folders in folders well (tried in a VM), at most 11
      lines with everything open.
    - To settle while building: versions older than the five stay reachable
      with `bunny rollback list`, and the menu or the Guide says so; whether
      GRUB's menu, which has no mouse, works the same way.
    - The Guide's "Undo a change" page shows the new steps, and everything that
      names the old entries follows (`boot/limine.rs`, its tests, the VM tests
      that start them).
    - VM test: "Yes" on the newest change undoes it, and "Yes" on an older one
      undoes the newer ones too. Failure case: opening the list and a change
      and then picking "No" starts the current system, and nothing was undone.
69. [ ] **Each release shows its own test results, and its tag is signed** (an
    outside review, January 2: documentation alone doesn't prove that a
    release does what it says; the maintainer said yes the same day). For the
    small release around January 9. bunny itself doesn't change.
    - **A test report with the release:** every VM test runs on exactly the
      commit that's released (a small release comes from its own branch, so
      last night's test of `main` doesn't count), and the result is attached
      as a file: bunny's version, the commit, the date, every test with its result,
      and what wasn't tested (real hardware, what the tests skip). A test that
      failed is in there too, with why the release went out anyway. Today the
      results are public but only in a long issue (#495).
    - **A signed tag:** the maintainer signs it with their own key
      (`git tag -s`, with an SSH key GitHub knows as a signing key).
      `v0.3.0`'s tag isn't signed. The private key never leaves the
      maintainer's computer, and isn't in a workflow.
    - `docs/RELEASING.md` gets both steps, and the Guide's page about checking
      a download says how to check the tag and where the report is. "Can I
      trust it?" on the website (item 24 of the 0.3 list) links to them later.
    - Test: the report is made from a real result. Failure cases: a result
      from another commit is refused, and so is one that was cut short.

**First job of the fixes-only week:** the runner
can test `main`. Today `tools/test-prs.sh` and `pr-tests.yml` only run a
PR's own test on that PR's branch, so once six PRs are merged in a morning
(December 17) nothing runs their VM tests on the combined build. Add a way
to run chosen `tests/vm/*.sh` (or all of them, in lanes) against `main`,
each in a fresh VM, started by hand and every night of the fixes-only
week, with the result on an issue. No force-pushed branches or throwaway
PRs to get the same effect (the maintainer, December 17: "we won't force
bad methods; that's not part of stability").

The maintainer's part: the G16 fully set up and used every day (Firefox
and the apps, then Steam in its own switch); its restarts and `bunny
status` are this week's real-hardware test.

**Moved to the cycle after the release (from December 28), on purpose:**
the look (Limine's and GRUB's menus, the login screen, the console's
palette) and Binky (parts 1 to 4) as that cycle's main work, not squeezed
in beside fixes; the tidy install screen and the disk list (queue 16, 17);
the rest of Flatpak (`bunny update`, the lock, `import`, `add --flatpak`,
the portal warning); the Firefox `pgo` Guide box; 19c and 19e.

## The queue (the maintainer, December 15): work these in this order

This overrides "first unchecked item" until the list is empty. Each is one
PR with its VM test; the open-PR limit doesn't block this list. Items marked
**(G16)** or **(iMac)** need the maintainer's hardware and are skipped by
unattended sessions.

0. **From December 28: "Your files, back in time"** (the maintainer,
   December 23: "this should go as soon as after 0.2", ahead of Binky):
   item 19 of the after-alpha list, one PR per step in its order. Then
   item 18, tab completion, and item 20, the drive tool.
1. Finish the open PRs: #342 and #343 (real-install tests), #328 (read the
   page), #327 and #298 (their manual steps).
2. **Limine** as a bootloader choice (design: "Limine first, in 0.2" below).
2b. **bunny itself as a package on Bunny installs** (the maintainer, December
   15; daytime session, right after Limine; `daily/bunny-package`, overlay PR #10): today the installer copies
   bunny to `/usr/local/bin`, so `bunny update` never updates it and
   `--compile-all` doesn't compile it. A compiled release ebuild
   (`app-admin/bunny-0.2.0`), the installer adding `app-admin/bunny-bin` or
   `app-admin/bunny` to the config by its "ready-made or compile" answer,
   and the stale copy removed once the package works.
3. **Signed releases** (phase 8, the maintainer, December 15: "what can we do
   about this today"): the release workflow signs every download with
   GitHub's keyless attestations (Sigstore; no key to keep or lose), and the
   Guide's install page shows `gh attestation verify`. Done in the daytime.
4. [x] **Secure Boot in the VM** (part 1 merged December 16, #386: the installed system starts with Secure Boot on, with your own keys; the undo copies are signed in #415, the review's fixes in #420; part 2 below) (phase 8; moved first by the maintainer,
   December 15): OVMF with Secure Boot, sbctl keys, signed GRUB or Limine
   and kernel, `bunny status` says it's on. The G16 comes after. A signed
   gaming kernel for anti-cheat is not planned for now (decided December 15).
4b. **Flatpak in `bunny.toml`** (moved up by the maintainer, December 15: "I
   definitely like to get a look at that Flatpak thing going"): the
   `[flatpak]` items below, in their order, one PR each, starting with
   `[flatpak] apps` / `remotes` (system-wide, so undo covers them; design in
   DESIGN.md "Flatpak in bunny.toml").
4c. [~] **Check the stage3's GPG signature** (outside reviews, December 15:
   the install compares the stage3 with a SHA512 digest from the same
   mirror, so a bad mirror could change both). Verify the `.DIGESTS` (or
   `.asc`) with Gentoo's release key shipped on the USB (`sec-keys/openpgp-keys-gentoo-release`),
   refuse on a bad or missing signature with a plain message. Unit tests
   with a good, a bad and a missing signature; the VM install test shows
   the check. Same for `emerge-webrsync` (already GPG-checked: say so).
4d. [~] **The website's download section, honestly** (outside reviews,
   December 15): beside the download, a short "Before you install":
   alpha, try it in a VM first (link), it erases the whole disk you pick,
   what you need (UEFI, Secure Boot off, internet, a USB stick), back up
   first, and how to get back if it won't start. A "How it works" strip:
   `bunny.toml` → preview → apply (a btrfs snapshot first) → undo from
   bunny or the boot menu. A before/after: a real emerge error wall next
   to bunny's explanation. A link to the roadmap (issue #321).
4e. [~] **Review gates for the risky parts** (outside reviews, December 15):
   in CONTRIBUTING.md and CLAUDE.md, the files ROOT-PATHS.md marks as
   hotspots (disk selection and confirmation, `[files]` path checks, boot
   code and boot menus, rollback, the release workflows) need, in the same
   PR: a VM test of the failure case (not only the happy path), the
   reviewer checklist from ROOT-PATHS.md answered in the PR, and the label
   `root-path`. The morning review reads those PRs line by line; a human
   review joins when someone volunteers (GOVERNANCE.md).
4f. **From a debate with two other AIs** (GPT-6 Luna and Gemma 4 31B on
   Duck.ai, the maintainer's request, December 15; they converged on
   these three, in this order):
   1. **The lockfile as an integrity boundary**, not only a version list:
      per package its effective USE flags, whether it came from a prebuilt
      package or was compiled here, and for prebuilt ones the package
      file's SHA512 and the signing key that signed it (checked against a
      key bunny trusts explicitly, not only because the digest is in the
      repository's metadata); plus the profile and repository snapshots.
      On apply, a mismatch stops with a plain explanation (fail closed).
      Locally compiled packages also record the toolchain; bit-for-bit
      rebuilds stay a separate, stronger promise for later. Item 8 says
      which promise bunny makes.
      - [~] First step, `daily/lock-use-flags`: the lock notes each
        package's effective USE flags, and bunny says when they differ.
      - [ ] Next: compiled here or ready-made, and the package file's
        SHA512. Portage's `BINPKGMD5` can't tell the two apart (DESIGN.md
        "Lockfile"), so bunny has to note it while it installs. Stopping on
        a mismatch, and which signing keys to trust, need a design first.
   2. **Trial boots with automatic fallback:** a switch that changes the
      kernel or boot files marks the new generation "on trial"; a late
      OpenRC service marks it good once a clear health point is reached
      (the default runlevel's essential services started, the login
      screen up); if it isn't marked good, the next start picks the
      previous generation (GRUB's saved default / Limine's default entry),
      with a cap on retries and the manual undo entry still there. VM
      tests: a kernel that panics, power cut during the trial, a reboot
      loop, both boot menus.
   3. **Leftovers, shown and never removed by surprise:** `bunny status`
      lists config files in /etc that no installed package owns and bunny
      doesn't manage (`qfile -o`), and data left by removed packages, with
      exact paths and sizes; removing is per item, backed up first, and
      there's no "clean all". Its text says these are candidates, not
      proof something is safe to delete.
   Also from it: re-check the chosen disk's serial number right before
   wiping (item 17), and keep repositories to Gentoo's official list by
   name with the plan showing what each one supplies (already so).
4g. **From a second debate: keeping users safe if the project stalls**
   (GPT-6 Luna and Gemma 4 31B on Duck.ai, December 15: the bus factor,
   upkeep and Gentoo drift). Both agreed the floor is good (every Bunny
   system is ordinary Gentoo underneath) and converged on five cheap
   actions, in this order:
   1. **`bunny leave`**, tested: a preview, then it removes only bunny's
      own markers, blocks, hooks and timers, keeps every package and your
      files, and the result still starts and updates with plain Gentoo
      tools. A Guide page beside it: "Carrying on with plain Gentoo". VM
      test: leave, reboot, `emerge --sync && emerge -uDN @world` works.
   2. **A one-page support promise** (Guide): **Tier 1** is tested every
      night and blocks a release (GRUB, prebuilt packages, encrypted, KDE
      Plasma); **Tier 2** is "works, less tested", tested weekly, failures
      are known issues, never blockers (Limine, compile everything,
      Hyprland, Secure Boot); everything else is "experimental, may
      break". If Tier 2 can't be tested weekly, it says experimental
      instead. Also how long a release is supported, what happens if
      releases stop, and plainly that there's no second maintainer yet.
   3. **Every release says which Gentoo it was tested on:** the tree
      snapshot, profile and binary host it was tested against, in the
      release notes and `/etc/bunny-release`. Then the smallest weekly
      baseline one person can run: one candidate snapshot, one install →
      update → boot → rollback test (and the `bunny leave` test),
      promoted only when all pass, paused otherwise, with an
      out-of-schedule path for urgent security fixes.
   4. **The VM tests on a hosted runner too**, as a parallel check first
      (GitHub's standard runners' KVM support is disputed: one reviewer
      said it's unsupported, the other that only paid larger runners
      have it; try it before relying on it, keep the desktop runner).
      A paid KVM runner is the maintainer's call.
   5. **A release-stop checklist and a takeover page**: the checks before
      promoting a release or baseline, and in GOVERNANCE.md exactly what
      a second person would need to take over (access, the scripts, where
      the tests run).
4h. **A newcomer test kit** (a fourth debate, December 15: is Bunny really
   easier, or does it only feel easier to the people who built it? Nobody
   new has installed it while being watched). For the first 5 to 8
   testers before the 0.2 launch: `docs/NEWCOMER-TEST.md` with
   - **who:** a year or more of Linux (Ubuntu, Mint, Fedora, Arch), knows
     a terminal, never used Gentoo or NixOS (the Guide's own reader);
   - **setup:** the same VM image, the Guide only, no coaching ("use what
     you'd normally use; I'm watching"), screen-shared on the Fluxer
     server and recorded if they agree;
   - **tasks:** install and first start (90 min cap); find and explain a
     line of `bunny.toml` (a USE flag); make a change, read the plan,
     apply it; meet a staged package error and find the way out in the
     Guide; find and use "Undo the last change" in the boot menu (30 min
     cap for these);
   - **record:** time per task, done unaided or not, every help request
     and wrong turn, and after each task "what did you expect?";
     debrief: "what felt like a waste of time?" and "what was scary?";
   - **the bar, set before testing:** 5 of 6 (80%) finish the install and
     the change unaided, with at most 2 help requests each; every stall
     two people share is a fix-first issue.
   Kept separate from the "Tested on" page (hardware trouble would hide
   Guide trouble): hardware reports come after, as their own pilot.
   Frictions to watch for this reader, most likely first: how long a
   "compile everything" install takes (say it before they choose),
   turning Secure Boot off, `bunny.toml` and USE flags as ideas; the
   terminal installer and `bunny wifi` matter less for them.
4i. **Skip software that needs systemd** (the maintainer, December 16:
    moved into 0.2, then up to here; DESIGN.md "Init systems"): while `init = "openrc"`,
    `sys-apps/systemd` in `package.mask/zz-bunny`, the resolver keeping the
    `systemd` USE flag off (the elogind side of any either-or), and a plain
    explanation instead of emerge's blocker wall ("X needs systemd, which
    this system doesn't use, so it was left out"), with the rest of the
    request still installed. Guide box on "Install a program". Check: a VM
    `bunny add` of a package that hard-needs systemd next to one that
    doesn't; the second installs, the first is explained.
    (The explanation, the resolver's part and the Guide section are in
    `daily/systemd-flag-on-openrc`, fixes list 17. Still to do: the mask, so
    nothing can pull systemd in, and installing the rest of the request.)
4j. **Use the desktop's idle nights for more testing** (the maintainer,
    December 16: "push my hardware… I barely make use of it"). The PR tests
    already use 15 of the desktop's 16 threads, so more testing comes from
    the hours after them, not more VMs: once a run's PRs are tested
    (its page on GitHub says how long that took), the desktop sits idle
    for the rest of the night. Two
    items below were planned for the Dell; they move to the desktop runner
    (`bunny-vm`), one PR each, run after the PR tests in the same night:
    (1) **Nightly job, part 1: a full install in a VM** from the newest
    Preview image, the terminal installer, prebuilt; then once a week a
    compile-everything install (hours, so Saturday night only). (2)
    **Nightly job, part 3: the unhappy paths in a VM.** Each its own VM
    name and port, never while the PR tests run, and a run stops itself
    by 7 AM Toronto time so the computer is free in the morning. If the
    desktop freezes or crashes during a night (it has with a high
    MAKEOPTS), the VMs drop to 4 threads each before anything else is added.
4k. **A guest, not the landlord** (a debate, December 17: is Bunny narrower
    than Gentoo? GPT-6 Luna and Gemma 4 31B on Duck.ai, the second playing
    a ten-year Gentoo user; the filesystem left out). **After the 0.2
    release, not before.** Both agreed on the ground: underneath, nothing
    is lost (it is Portage, the Gentoo tree and ordinary files). What is
    narrower is the way of working: the lock stops a plain `emerge -u`,
    a package installed with plain `emerge` is offered for removal at the
    next switch, bunny's block in `make.conf` wins, and the way out
    (`bunny leave`) isn't built. So "Gentoo stays Gentoo" is true of the
    system and still a promise about the tool. In this order:
    1. **`bunny leave` first** (item 4g.1). Both reviewers, separately:
       until it is built and tested, the principle is a promise.
    2. **Changes made outside bunny are adopted, never offered for
       removal by default.** A package installed with plain `emerge`, or
       a line added by hand to `/etc/portage/package.use`,
       `package.accept_keywords` or `package.license`: `bunny status`
       shows it and `bunny switch` asks "add this to your config?" (one
       step, version and slot kept where they can be). Removing is a
       separate, explicit choice. Today both show as "a change not applied" and the next
       switch puts the system back to the config: the package is offered
       for removal, and a hand-written flag line is replaced by the
       config's (yours goes to the backup folder).
    3. **When plain `emerge` meets bunny's lock, say so in plain words.**
       A comment on bunny's lines in `package.mask/zz-bunny` (Portage
       prints the comment above a mask as the reason): this version is
       held by Bunny's lock, and the command that moves it
       (`bunny update`, or `bunny update <package>`).
    4. **The lock stays on by default, with an honest way out.** The
       advisory-lock idea was withdrawn in the debate (it gives up
       "the same system on another computer"). Instead: a per-package
       "let this one through" that is written into the config so it can
       be read back later, and a `[lock] enforce = false` that only
       reports the difference. Design it in DESIGN.md before building.
    5. **A Guide page: "What Bunny decides for you, and how to change
       it"**: each narrower thing above, what it buys, how to turn it
       off, and plainly which choices keep the system reproducible and
       which leave that behind (reported, not hidden).
    Not taken: "a config file fights a rolling, source-based system" (the
    file is written by `bunny add` and `bunny remove` as you go; it is the
    world file plus the flags and services that went with each choice).
    Left open, and fair: a newcomer who never read the Handbook has less
    to fall back on when bunny hits a case it doesn't know. The answer is
    the Guide's "why" under every block and item 4h (watching newcomers),
    not less bunny.
4l. **Build first, then install: Portage in its own box** (the maintainer,
    December 17: "I like this idea, and I think we should go for it";
    "we'll put this on the list"; "a little bit at a time while everything
    else is still going. Not during this stability week"). **The
    direction for Bunny's long-term shape. Not before the 0.2 release.
    After it: one small move per cycle, next to the look and Binky, never
    in place of them.**
    **Why:** today Portage builds and installs one package at a time,
    straight into the running system. When package 40 of 90 fails, the
    system is half-updated, and the snapshot is how you get back. Built
    first and installed at the end, a failed build changes nothing. That
    turns "Gentoo you can undo" into "Gentoo that can't half-break", and
    it keeps everything Gentoo gives (USE flags, compiling, OpenRC).
    `bunny.toml`, `bunny plan` and `bunny switch` look the same to the
    person using them.
    **Where it stops (decided with the maintainer, December 17):**
    Portage builds in the box and **Portage still installs** the finished
    packages. bunny's own installer and solver ("Long-term: Portage-free
    systems", below) stay a far-off maybe: installing means running each
    package's setup scripts, protecting config files and keeping the
    record of what's installed, and a mistake there fails quietly. It
    would also stop `bunny leave` from leaving plain Gentoo behind.
    **The moves, each one useful alone, each its own PR with a failure
    case in its VM test. Write the design into DESIGN.md before move 2.**
    1. **Keep a package file of everything Portage builds**
       (`FEATURES="buildpkg"`, in bunny's block of make.conf, with a
       setting to turn it off). Small. Measure the disk it takes on the
       laptop before making it the default, and let `bunny clean` clear
       old ones.
    2. **Fetch first.** Before anything is installed, `bunny switch` and
       `bunny update` download every source file and every ready-made
       package the plan needs, and check them (checksums, signatures). A
       failed download or a bad signature then stops before the system
       changes. For a system on ready-made packages only, this is already
       most of the win. **What it can't do on the running system:**
       compile everything before installing anything, because Portage
       only builds a package once the ones it needs are installed. That
       is what the box is for.
    3. **The box.** bunny makes a writable snapshot of the system, off to
       the side, and Portage builds inside it (installing there as it
       goes, and saving a package file of each). A failure stays in the
       box. When every package is built, the running system installs
       them from the package files: minutes, nothing compiles. Ready-made
       packages skip the box. To settle in the design: what the box needs
       mounted, where it lives, how it's thrown away, what Ctrl+C and a
       full disk do, and how this meets the "Clean build container" item
       in phase 6 (that one builds from a pinned stage3, for packages to
       share; this one builds from your own system, for your own update)
       and `bunny serve` (the same idea with the box on another machine).
    4. **Trust it before it's the default:** unhappy paths in the VM (a
       build that fails, a full disk, Ctrl+C, power off mid-install),
       then weeks on the laptop behind a setting, then the default.
    **Costs, guessed and not measured (measure in move 1):** a little
    more time per update (packing and unpacking each package), a few
    gigabytes for kept package files; the box itself is a snapshot and
    shares its space with the system.
    **Pictures** (in the maintainer's chat of December 17): "how an
    update moves, today and built first" and "the road"; the end picture
    is the November board "Bunny Linux: how it fits together" (the
    sealed-off build container), stopped one step short as above.
    The tested baseline (phase 6) is the other half of the same goal: a
    Gentoo change reaches people only after it has passed our tests.
    **Considered, kept as a note only (the maintainer, December 17):** a
    second box that becomes the next system: everything builds and
    installs into a copy, you look inside it or throw it away, and a
    restart moves you onto it (openSUSE's atomic updates). Not planned:
    every change, even adding one small app, would need a restart, and
    that feels like wrestling with the system rather than Gentoo's
    freedom. If it ever comes back, only as a choice, never the default.
5. **`bunny serve`, part 1** (phase 6): one machine shares the packages it
   built (Portage's binary packages, over HTTP, e.g. over Tailscale) and
   another uses them with `[build] binhost = "http://desktop:…"`. VM test:
   serve inside the VM and install from it.
6. [~] **A restart reminder** after a kernel or driver update (`bunny status`
   and the end of `bunny apply`/`update`: "Restart to use the new kernel").
7. **Wi-Fi signal bars** show as `#▆#` on the plain console: plain-text bars
   when the console font lacks the glyphs.
8. **"What bunny promises (and what it doesn't)"**: one Guide page (see #321,
   Trust). From the outside reviews (December 15), it must answer:
   **"the same system" means** the same package versions, repository
   snapshots, USE flags, profile, make.conf settings and listed files, not
   byte-for-byte builds; an example of two installs that match and one
   that won't (different CPU flags or `-march=native`, a file edited by
   hand, a package outside the config). **What undo restores and what it
   doesn't**: `/` is snapshotted; `/home`, logs and caches aren't; `/boot`
   (the EFI partition) has its own kernel copies; firmware and the boot
   entry aren't touched. And how to recover when it won't start. Linked
   from the undo and install pages, and `bunny rollback`'s preview names
   what it won't restore. Plus a VM test for a full `/boot`.

8b. **`bunny flags <package>`** (the maintainer, December 15, from a Gentoo
   video: the same flag means different things in different packages, e.g.
   Hyprland's `X` starts XWayland, and the wiki doesn't list them). Read-only,
   no root, no network: reads the package's own `metadata.xml` (its local
   flags) and the repository's `profiles/use.desc` (global ones), from every
   repository on disk, overlays included (the wiki can't cover those). One
   line per flag: on or off, where that comes from (profile, `bunny.toml`,
   the package's default), and what it does in plain words. A local flag
   that shares a global name gets marked: "In this package, X means: …".
   `bunny check`'s "closest real flag" hint and the "Finding and using USE
   flags" page point to it. Check: unit tests from fixture `metadata.xml`
   files; in the VM, `bunny flags gui-wm/hyprland` after `bunny repo add
   hyproverlay`.
9. [~] **Unhappy paths in the VM** (`daily/unhappy-vm`: one VM test, `tests/vm/unhappy-vm.sh`, for Ctrl+C, a full disk and a failed grub-install; the encrypted-rollback case is still to do) (Nightly job, part 3, below): a power cut or
   Ctrl+C mid-switch, a full disk, a failed bootloader update.
10. **Releases:** GitHub tags releases itself with compact notes.
11. **Guide rewrite, one page per PR:** GPU, make.conf and CPU, sound,
   firewall, security, kernel, services, "Reading Gentoo's docs the Bunny
   way". Each tested on a fresh install, and each following the page rules
   in CLAUDE.md ("The Guide": one path per page, and the rest).
11b. **Guide structure pass** (the maintainer, December 15, from the Gentoo
   Handbook complaints): bring the existing pages up to the same page rules.
   First the boot pages, since Limine makes them branch: a GRUB page and a
   Limine page, never both on one page. Then a "where am I" line at the top
   of every install page, and every "(optional)" heading saying what
   skipping it costs. One PR per section of the Guide.
11c. **Guide: "Share your screen"** (the maintainer, December 15: on Mango,
    sharing one window was only hinted at in a man page, and they found out
    it was possible from a stranger on Discord). The first page written
    to the "never assume" rules in CLAUDE.md. One page per desktop, after
    a short overview of how sharing works on Wayland (the app asks the
    portal, the portal asks the compositor, PipeWire carries the picture):
    - **Hyprland:** `xdg-desktop-portal-hyprland` (hyproverlay); windows
      and screens both work.
    - **Mango, Sway and other wlroots compositors:**
      `xdg-desktop-portal-wlr`. Whole screens work; slurp picks which.
      **One window** needs all of: xdpw 0.8.2 or newer, a compositor that
      offers `ext_foreign_toplevel_list_v1` and
      `ext_foreign_toplevel_image_capture_source_manager_v1` (check:
      `wayland-info`), and a chooser that can list windows. **slurp, the
      usual default, only picks a whole screen** (you click one); wmenu,
      wofi and bemenu show a menu of screens *and* windows (Arch wiki, XDG
      Desktop Portal, read December 15: said once, under Troubleshooting,
      as "several monitors"). The page says which chooser to install and
      how to set it (`chooser_type` in xdpw's config,
      xdg-desktop-portal-wlr(5)). Known bug as of 0.8.2: resizing the shared window can
      stop the share (upstream #340). xdpw's own FAQ still says only whole
      screens work: the page says so.
    - **Plasma:** works out of the box (its own portal).
    - **OpenRC block:** starting the portals without systemd user services
      (dbus activation, `XDG_CURRENT_DESKTOP`, and
      `dbus-update-activation-environment`), and an "If you see this" box
      for the usual blank share.
    Tested on a fresh install with Firefox, Discord and OBS. The Arch
    wiki's portal page is all systemd (`systemctl --user`, unit drop-ins);
    the OpenRC block is the part nobody has written.
11d. **"Something missing?" on every Guide page** (the maintainer,
    December 15: answers that live only in forums should end up in the
    Guide). Real problems decide what goes in: a gap that tripped a real
    person earns a page, a section or an "If you see this" box; something
    only theoretically possible gets a link out instead.
    - **Part 1 (now, small):** a footer line on every page, "Something
      missing or wrong here? Tell us", linking to a "Guide gap" issue form
      (page address filled in, what you tried, what you expected) and to a
      Guide-gaps channel in the Fluxer server, for people without a GitHub
      account. Reports get the `guide-gap` label; the two-week Guide review
      goes through them; whoever reported it is credited in the change.
    - **Part 2 (once there are users and bunnylinux.org exists):** a form
      on the documentation site itself, no account needed, no tracking,
      only what you typed, with spam protection, filing into the same
      queue. Ties in with owning the addresses (LESSONS-FROM-GENTOO-AND-
      GITHUB in the project notes), so reports don't depend on GitHub.
12. **Guide: X11 desktops** (i3, then dwm with `savedconfig`).
13. (Flatpak moved up to 4b, December 15.)

14. **Live USB: "cached"** (the maintainer, December 15; the entry is called
    "Bunny Linux (cached)", short for the menu): a boot
    menu entry that copies the whole USB into RAM first (dracut's
    `rd.live.ram=1`), so everything runs faster and the stick can be pulled
    out. One entry, not one per installer: graphical or terminal is chosen
    after it starts, either way. Check: `check.sh` / the ISO workflow boots
    it in QEMU.
15. **Pulled into 0.2** (the maintainer, December 15, for a fuller 0.2 while
    keeping stability first): the Flatpak items (13), package groups
    (`media`, `dev`, … so the list stays readable) and `bunny status
    --share` (one block to paste when asking for help). Each needs its
    design written in DESIGN.md first, then one PR each.
15b. **Disks and encryption, Guide first** (the maintainer, December 15;
    design: DESIGN.md "Disks, swap and encryption: the plan"). For 0.2,
    one PR each: the Guide pages "Encryption, explained", "Partitioning by
    hand" (`--mounted`, encrypted and not) and "Choosing your base"; the
    installer's password test before restarting; a recovery key at
    install; `[swap]` in bunny.toml. For 0.3: `[disk]` (with the graphical
    installer) and ugrd.
15c. [~] **Keeping the Guide current** (the maintainer, December 15; design:
    DESIGN.md "Keeping explanations current"). One PR each, in this order:
    (1) CI: every `bunny` command and option named in the Guide exists
    (checked against the built binary's help), plus a link check (built:
    lychee, in its own workflow `links.yml`, on every PR that changes the
    Guide or the website, and every Monday); (2) a weekly scheduled workflow that
    hashes the Gentoo Handbook and wiki pages the Guide links to and opens
    an issue when one changed; (3) "Last checked: <version>" at the bottom
    of each page. The two-week section rotation starts at alpha (see the
    cycle below).
    **From a fifth debate (December 16, the Guide itself; GPT-6 Luna, with
    Gemma 4 31B as a second opinion).** Both: keep the Guide and its rules,
    no word-count target; the gap is proving it's still right. Their
    points, in their order, folded into the parts above:
    - (1) goes further: the VM tests run the Guide's own commands for the
      busiest and riskiest paths (install, add/remove, switch, undo,
      recovery), not only check that the names exist. Today 2 of 30 VM
      tests run a Guide page's commands.
    - (3) is written by the tests, not by hand: a high-risk page, and each
      "If you see this" box, says which bunny version it was last run
      against (and on what: VM or real hardware), so nobody has to remember.
    - **Risk decides the order on a page:** on disk, boot, Secure Boot,
      firewall, kernel and undo pages, what it changes and the way back
      come before the block to paste; routine pages keep "block first".
      A change to the "Layer every page" rule in CLAUDE.md, for the
      maintainer to approve, then one PR for those pages.
    - **What undo can't undo**, in two or three lines, near the first
      command that changes the system (after-installing, install a program),
      linking to the promises page.
    - **A table of contents** at the top of the long reference pages
      (every setting, install in detail).
    - Cuts come from the newcomer test kit (4h): prose that two testers
      stumble on or skip is rewritten or cut, never by size alone.
16. **A tidy install screen (0.3, no rush)** (the maintainer, December 15,
    from the G16 compile: "as a new user this can feel confusing to look
    at"): the part of the install that runs inside the new system
    (`inside.sh`'s `emerge @world`) still prints emerge's own
    `>>> Emerging (40 of 109) …` lines. Instead, bunny reads that output
    and shows the same progress line `bunny apply` already has (spinner,
    `[40/109] Compiling …`, time, a percentage from the build log), with
    one plain heading per stage ("Building the base system", "Installing
    your programs"). The full output goes to the install log; on a failure,
    its last lines and the log's path. `--verbose` keeps today's view.
    Same for prebuilt installs ("Downloading", "Unpacking"). Check: a VM
    install's screen shows no `>>>` lines.
17. **The install's disk list says what's on each disk** (the maintainer,
    December 15: with several drives, telling them apart before choosing).
    Under each disk in `bunny install`'s list, what can be read without
    mounting or changing anything (`lsblk`/`blkid`): each partition's type,
    size and label ("NTFS, 400 GB, \"Windows\"", "ext4, 1.8 TB, \"Games\"",
    "encrypted (LUKS)", "empty"). A friendly hint only when it's certain
    (Windows: its EFI folder `EFI/Microsoft` or its reserved partition;
    an existing Bunny Linux: our labels and subvolumes); never a guess. The
    graphical installer shows the same. Check: a VM with two spare disks
    (one NTFS-labelled, one empty) lists both with their contents.
18. **Ctrl+C during the install's compile leaves the disk mounted and
    unlocked** (the G16, December 15): running `bunny install` again then
    says the disk is in use (`mounted at /mnt/bunny/boot`). After Ctrl+C
    (or any stop) inside the new system, bunny should stop what's still
    running in it, unmount `/mnt/bunny` and close the LUKS mapping, so the
    same command can simply be run again. Check: Ctrl+C a VM install during
    the boot-tools emerge, then the install runs again without help.

19. **Testing what the VM can't** (the maintainer, December 16, after a
    shaky evening on the G16: the console font, a machine-check crash from
    missing microcode, a lock blocking Firefox's LLVM, a config error that
    didn't name its file). Every PR's tests passed; they test a fresh,
    minimal VM, and check that bunny catches mistakes, not that it explains
    them. In this order:
    - [~] **19a. bunny checks the last start** (cheapest; helps every user).
      `bunny status` (and `bunny doctor`, its long form) reads the last
      boot: OpenRC services that failed (`rc-status --crashed`, the
      `* ERROR: … failed to start` lines in `/var/log/rc.log`), microcode
      not updated (`dmesg`: no "Updated early from" on an Intel computer
      with intel-microcode installed), a machine check or kernel oops in
      the previous start (pstore, `/sys/fs/pstore`, when the kernel kept
      one), firmware that didn't load. Each one plainly, with what to do:
      "consolefont failed at the last start: run `doas bunny switch`" or a
      link to its "If you see this" box. VM test: break a service, restart,
      `bunny status` names it. Part 1 (December 16): failed services
      (`/run/openrc/failed`) and microcode that didn't load, both readable
      without root. Part 2: a crash in the previous start (pstore, dmesg as
      root) and firmware that didn't load.
    - [~] **19b. It runs by itself, and reports** (automates real-hardware
      without root. Part 2 (`daily/last-start-crash`, PR open): a crash the
      kernel kept in pstore, a machine check at start, and firmware that
      isn't installed (as root; as your user it says `doas bunny status`).
    - **19b. It runs by itself, and reports** (automates real-hardware
      testing without a spare machine): a small boot service runs 19a's
      check after every start, writes it to `/var/log/bunny/boot-check.log`,
      and with developer mode on, sends anything new to bunny-reports (as
      `bunny report` does, personal details swapped). The night sessions
      read bunny-reports first and turn a new finding into a roadmap item.
      So every start of the G16 is a test, and nobody has to spot the
      error on screen.
    - **19c. A nightly rehearsal on real hardware, read-only**: when the
      G16 is on, charging and idle at night, it syncs and runs `bunny
      update --dry-run` (and `bunny plan` of its own config) and reports a
      plan that fails to resolve. Nothing is installed. Tonight's Firefox
      block would have shown up the night before. Off unless turned on
      (`[developer] rehearse = true`, or a setting in developer mode).
    - **19d. Error messages tested from your side**: a folder of broken
      configs (an empty `""` in a host file's services, a typo'd package,
      a USE flag on the wrong package, a package the lock blocks, a
      missing host file) run through `bunny check` and `bunny plan`; each
      message must name the file and line and say what to change. Unit
      tests plus one VM test, like the canary.
    - **19e. A lived-in VM** (needs the runner's disk space): a second test
      VM with a full desktop config like the G16's (Hyprland, NVIDIA's
      packages, Firefox, two LLVM slots), never reset, updated once a
      week by the nightly runner with `bunny update`; the result goes on
      an issue. Catches the lock and resolver problems a fresh install
      can't.
    - **From the outside review of this plan** (December 17; GPT-6 and
      Mistral on Duck.ai, asked to be harsh, then argued with):
      - **Taken, done:** hardware state changes are the gap (a clean start
        proves nothing about sleep, waking or the charger; December 16's
        crash came ten seconds after unplugging). A once-per-release
        walk by hand with `doas bunny status` after each step:
        `docs/RELEASING.md`, "On real hardware before a release". Not
        automated on purpose: nothing switches a daily computer's power
        by itself.
      - **Taken, for the fixes-only week (small):** the start check runs
        once, at the end of starting, so it never sees a failure after
        waking from sleep. Run it again after a resume (an elogind sleep
        hook, or the next `bunny status` noticing a resume in the kernel's
        log). And `bunny status` should tell "checked, fine" from "not
        checked" (as your user it can't read the kernel's log: it says so,
        keep it that way for every new line).
      - **Taken, into 19e:** take a snapshot of the lived-in VM before each
        weekly update, so a failure can be gone back to and looked at.
      - **Taken, into 19d:** only say a Fix when it's certain; a wrong fix
        is worse than none (the broken-config cases keep to this).
      - **An idea for after the release, not before:** rehearse the whole
        update, not just the plan, inside a throwaway btrfs snapshot of
        the root (the reviewer: useful as staging, but `/boot` is outside
        the snapshot and package scripts can reach shared folders, so
        isolate the mounts, never write the real boot files, and never
        make it the next start by default).
      - **Argued down:** cutting the start check (it's already one late,
        one-time service that counts each finding once: the reviewer took
        the cut back); cutting the nightly rehearsal 19c in favour of
        `emerge --pretend` in the fresh VM (a fresh VM has neither the old
        lock nor two LLVM versions, so it would have passed: the reviewer
        conceded, and called 19c the cheapest way to catch that kind).
    - **Not automated, said plainly:** a real install on real hardware
      needs a spare machine that can be erased every night (booting the
      USB image over the network). Without one (the maintainer chose not to
      buy one for now), real installs stay a hand test at each release.

Needs the maintainer's hardware: the console font on the G16 **(G16)**,
NVIDIA module signing and Secure Boot **(G16)**, Window Maker **(iMac)**.

## The 0.3 bulk, built at night (the maintainer, December 15)

"Get started and build a lot of the bulk for the appearance… so when we
finish 0.2, it'll be ready for 0.3. Doesn't need to be done." The night
sessions take these **after the queue above**, one per session. They don't
go into 0.2:

- **From the "is it just a script?" debate (December 16; GPT-6 Luna and
  Gemma 4 31B, with the code and the Guide to read):** both ended on
  *partly fair*: Bunny is a real Gentoo-based distro (its own boot menus,
  undo from the boot menu before the system mounts, Portage's own
  resolver through its Python API, an installer, a release process), but
  what a new user *sees* today is mostly Gentoo (OpenRC's text service
  list, a text login, no Bunny look yet), and its best work is less
  visible and more fragile than it should be. Their order for one
  maintainer with little money: (1) error explanations that can't
  silently break (see Known issues, "Error explanations against the
  newest Portage"); (2) a modest, coherent first start (graphical
  login and a working desktop first; the boot animation and artwork
  polish after, not before); (3) `bunny serve` before any Bunny-run
  package cache, which is too costly to promise yet.
- **Base branch `next/0.3`, not `main`.** Branch from `origin/next/0.3`, open
  the PR against it. After its automated VM test passes it's merged into
  `next/0.3`; `next/0.3` goes into `main` as one piece once 0.2 has
  shipped. The daytime session merges `main` into `next/0.3` now and then
  so it doesn't drift.
- **The look is already decided** (DESIGN.md "Look and feel" and "Boot
  experience", December 5): black and monochrome, the palette, Geist /
  Geist Mono, the placeholder logo. Build to that; no new design decision
  is needed for these. A screen a script can't judge gets a LOOK line and,
  where the VM can take one, a screenshot.
- Everything new has an off switch and is off on the terminal installer's
  systems unless asked for, so nothing changes for 0.2 systems.

1. [ ] **The boot animation, part 1 (Plymouth):** a `bunny` two-step theme
   built to the December 5 choices: the placeholder logo, a thin progress
   line (140 × 2 px, warm white on a dark grey track), a faint
   `esc · details`; the disk password as a row of dots with "Enter your
   password to unlock"; restart and shut-down with a small spinner and
   "Restarting…" / "Shutting down…". `[boot] splash = true` installs
   Plymouth (and its OpenRC plugin), sets the theme, adds Plymouth to the
   startup image and `quiet splash loglevel=3 vt.global_cursor_default=0`.
   Both GRUB and Limine. VM test: a start with it on, Plymouth ran, Esc
   behaviour as a LOOK line.
2. [ ] **Limine's look and its `menu` setting** (the maintainer, December 28:
   "the functionality of it, the ease of use matter the most"; after the
   backups). Tried in a VM with Limine 12.9.3, so all of it is possible:
   - **Plain black with off-white text.** The logo and "Bunny Linux" are in
     the background picture (`wallpaper`), with "Up and down to choose ·
     Enter to start" in place of Limine's help lines
     (`interface_help_hidden`). `interface_branding` empty. Terminus Bold as
     the font, with empty rows above and below each letter (`term_font_size:
     8x24`), so the lines have room; it needs a line in the Credits (OFL).
   - **Short names**, because one long line pushes the whole list to the left:
     "Undo the last change" and "Earlier versions", with the date and the
     reason in the `comment` line at the bottom. "Other kernels" goes last,
     and at most five earlier versions are listed, or they run into the logo.
   - The picture is stretched to the screen, so bunny makes it in the
     screen's own shape. With an enrolled Secure Boot hash, the picture and
     the font need their hashes in the menu too.
   - **`[boot] menu`, three choices:** shown (the default: 5 seconds, any key
     stops the countdown; it's 3 today), quiet (nothing on the screen; a key
     press in those seconds brings the menu up: Limine's `quiet`), or wait
     until you choose (`timeout: no`). Waiting is never the default: after a
     power cut the computer would stay at the menu.
   - **Undo is never out of reach:** in quiet mode the menu also shows by
     itself after a start that failed (the start check knows).
   - This replaces DESIGN.md's "hidden by default" (`[boot]` block and "Boot
     experience"): change it there in the same PR.
3. [ ] **GRUB's look:** the same black menu, the same names and the same
   `[boot] menu` choices (shown by default), after Limine's.
   `GRUB_GFXPAYLOAD_LINUX=keep` for a flicker-free handoff to Plymouth.
4. [ ] **The login screen, part 1:** greetd with a Quickshell greeter in
   the look (black, centred clock, the user, a password field, the accent
   on focus), `[desktop] login = "bunny"`; falls back to greetd's text
   greeter if Quickshell fails. VM test: the greeter starts and a login
   works (seatd/elogind in the VM).
5. [ ] **The console's look:** the console font fix (see "Needs the
   maintainer's hardware" below for the G16 findings) and bunny's palette
   for the plain console (`setterm`/`/etc/issue` colours), so the text
   before Plymouth and the live USB match.
6. [ ] **Secure Boot, part 2:** Limine (BLAKE2B hashes in its menu and
   `limine enroll-config`), and NVIDIA's module (`MODULES_SIGN_KEY` from
   sbctl's key). The undo copies are #415. From the milestone review
   (December 16), also:
   - **Prove the TPM claim:** a VM run that starts the installed system
     *without* a TPM (`bunny-vm.sh` without `-tpmdev`, a `# boot: no-tpm`
     marker for the runner). If GRUB starts Linux anyway, drop enroll's TPM
     refusal and the Guide's "not possible yet" row; if it refuses, the
     Guide quotes the real message.
   - **NVIDIA, checked on the G16 first:** the VM's kernel showed lockdown
     `none` with Secure Boot on (Gentoo's kernel doesn't lock down by
     itself), so NVIDIA's unsigned module may load anyway (tainting the
     kernel). Try it before building module signing; the Guide's NVIDIA
     row says "don't" until then.
     **Checked on the laptop, December 28** (its own compiled kernel,
     6.18.68): the driver isn't signed, and the kernel's config has neither
     `MODULE_SIG_FORCE` nor `LOCK_DOWN`. So this kernel doesn't check
     drivers' signatures, and NVIDIA's should load with Secure Boot on. Not
     tried yet, and it's the weaker way: any driver root installs loads.
   - **A kernel compiled here, with `secure_boot = true`, is untested and
     probably stops** (December 28, from reading Gentoo's
     `kernel-build.eclass`): its `secureboot` flag now needs `modules-sign`
     too, and bunny only sets `secureboot`. The VM tests use the ready-made
     kernel, so they don't see it. Test it, then turn `modules-sign` on with
     it. That flag also makes the kernel refuse unsigned drivers, so it has
     to go on for `nvidia-drivers` as well, which can sign itself with the
     same key. That may be all "signing NVIDIA's driver" needs. Until then
     the Guide's Secure Boot page should say "ready-made kernel only".
   - [~] **Don't advise what bunny then refuses** (`enroll` with Limine:
     `daily/enroll-your-keys`; warning about NVIDIA is still to do)
     (December 28, from the laptop): `bunny status` says how to turn Secure
     Boot on, also on a computer that starts with Limine or has an NVIDIA
     card. `bunny apply`
     refuses Limine, and nothing at all warns about the card. Say "not yet
     on this computer, because …" in its place, and have `apply` and `enroll`
     warn about NVIDIA too.
   - [~] **Keep keys you added yourself** (`daily/enroll-your-keys`).
     `bunny secure-boot enroll` runs `sbctl enroll-keys --microsoft`, which leaves out sbctl's custom keys.
     Someone who followed the Fortnite page has CachyOS's key there, and
     that start would stop working. Add `--custom` when there are any, and
     show them in the list. Never sign the files in `EFI/cachyos-eac`.
   - **How Limine gets tested:** in a VM with your own keys and Secure Boot
     on: it starts; after a kernel update it still starts; and with one
     changed letter in `limine.conf`, or a swapped kernel, it must refuse.
     Then one evening on the laptop, together with the NVIDIA try above.
   - **A unified kernel image** (kernel, options and startup image signed as
     one file) so GRUB's menu, `init=` and the initramfs can't be changed
     unnoticed; the Guide's warning box says what isn't checked until then.
   - **`bunny secure-boot enroll` through the Runner**, so `--root` tests
     see its command (it runs sbctl itself today; the VM test relies on
     `--root` doing it for real, so this needs a way to say "the firmware
     is this computer's" first).
7. [ ] **Fast installs: Bunny's own package cache, part 1:** the recipe hash
   (ebuild + USE + CFLAGS + dependencies) and a design note for the cache
   and `[build] sources`. Builds on `bunny serve` part 1.
   **Reconsider before starting** (December 20, a strategy review):
   Gentoo already serves prebuilt packages; a cache of our own means
   signing, freshness and uptime become Bunny's job. Decide whether it's
   worth it after 0.2, with numbers on how often installs compile.
8. [ ] **Binky, part 1: bunny writes its status file** (the maintainer,
   December 15: "I'll feel comfortable once we get Binky on Bunny").
   `/run/bunny/status` exactly as Binky's `docs/STATUS-FORMAT.md` says
   (format 1: state, doing, step/total over the whole job, package,
   started/finished, message, changed, updates), written beside and
   renamed into place, during `apply`/`update`/`add`/`remove` and their
   stops, from the progress line bunny already has. Readable by everyone,
   gone when idle. Unit tests for each state; VM test: `cat` it during a
   switch. This is what makes Binky's pill real.
9. [ ] **Binky, part 2: installing it.** `gui-apps/binky` in the overlay
   (cargo.eclass, like `app-admin/bunny`), and `[desktop] name = "bunny"`
   with `compositor = "mango" | "hyprland"` (DESIGN.md "Binky and both
   compositors"): installs Binky and the compositor, starts Binky with it
   (Mango's `exec_once`, Hyprland's `exec-once`), and the plan says so.
   VM test: the switch, then Binky starts on a headless Sway/Mango.
10. [ ] **Binky, part 3: polish what exists** (Binky's own rule: refine
   before adding). In the `bunny-linux/binky` repo, against its `main`:
   go through the pill's states, the launcher, media, volume and
   notifications with screenshots from a headless Sway, and fix layout,
   spacing, motion and wording that don't match the palette and the
   mockups' calm look. Screenshots in the PR.
11. [ ] **Binky, part 4: the power menu**, as decided December 5 (just
   above, "Restarting and shutting down, the macOS way"): a small confirm
   with a 60-second countdown, apps asked to close one by one, then fade
   to black into the boot animation. In the binky repo; Binky asks the
   system to restart through the normal session tools (elogind), never
   through bunny.
12. (Skipping software that needs systemd moved into 0.2, the queue's item
   4i, December 16.)
13. [ ] **COSMIC's apps without COSMIC** (the maintainer, December 16;
   DESIGN.md "COSMIC's apps without COSMIC"; after the queue's item 4i
   and package groups): check the Store, Files, Terminal, Text Editor and Media Player
   from the COSMIC overlay on OpenRC (any ebuild that wrongly needs
   systemd gets a `::bunny` copy), the `cosmic-apps` group, the Guide page
   "COSMIC's apps on Bunny" (what works, that they compile, how they look),
   and the Store's Flatpaks showing in `bunny status`. Later, Binky writes
   COSMIC's theme files so they match. VM test on a Mango or Hyprland VM.
14. [ ] **Prebuilt or compiled, per package** (the maintainer, December 20:
   "make it an option for per package binary or compiled"). Today
   `[build] features` turns prebuilt packages on or off for the whole
   system. Add it to `[pkg."<category/name>"]`: `prebuilt = true` (fetch
   it ready-made when Gentoo has one) or `prebuilt = false` (always
   compile it, like `-march=native` builds of a game engine). Plain-words
   preview in `bunny plan` ("firefox: prebuilt", "mesa: compiled for this
   CPU"), `bunny status` notes a package that was meant to be prebuilt but
   got compiled (no prebuilt for its USE flags), and the Guide's "How
   programs are built" page gets a recipe. Check first which emerge options
   do it (`--usepkg-exclude` for "compile these"; whether Portage can take
   only some packages prebuilt when the rest are compiled). Unit tests for
   the options bunny passes; a VM test that one package comes prebuilt
   and another compiles.
15. [ ] **Say the existing-Gentoo route out loud** (December 20): bunny
   already installs onto a running Gentoo ("Already on Gentoo? Getting
   bunny", "Moving an existing install"). Put it on the website's front
   page and the Guide's welcome page as a second way in: "Already on
   Gentoo? Try bunny without reinstalling."
16. [ ] **How your desktop starts: every route, every combination tested**
   (the maintainer, December 20: "I don't want only one extra option, I
   believe we should test these combinations and provide them"; Bunny's
   flexibility rule from December 15). Today `[desktop] wayland = true`
   always means elogind and D-Bus. Make each piece a choice in
   `[desktop]`, with today's as the default:
   - **seat:** `"elogind"` or `"seatd"` (the seatd service, the `seat` and
     `video` groups, `sys-auth/seatd` with `server`);
   - **runtime folder** (`XDG_RUNTIME_DIR`) without elogind: OpenRC's own
     user sessions (pam_openrc), or another way if that doesn't hold up
     (pam_rundir and turnstile aren't in Gentoo's repository: check GURU);
   - **D-Bus:** on (the system bus, and a session bus for the desktop) or
     off, with what stops working said in the plan;
   - **login:** a TTY with the desktop started from your shell, greetd
     (with tuigreet), SDDM (Plasma), and auto-login for each.
   A test matrix in the VM: each desktop (Hyprland, Mango, Sway, Plasma)
   with each seat and login that can work, started for real (the
   compositor runs and a Wayland client connects), suspend asked through
   the right tool; combinations that can't work (Plasma without elogind)
   are refused by `bunny check` in plain words, and the Guide lists them.
   One Guide page per route under "How your desktop starts", each with
   its own full recipe.
17. [ ] **The Handbook's other choices in bunny.toml** (from the same
   review; each one a recipe first, a setting once it's tested):
   `[system] locale` (and the installer asks; today it's always
   `en_US.UTF-8`), the logger, cron and time-sync alternatives, power
   management for laptops (power-profiles-daemon or TLP), a fixed IP
   address, file indexing (plocate), Portage's distcc and ccache, your
   own kernel configuration, and the Guide pages that go with them.
18. [~] **Tab completion for bunny** (the maintainer, December 22: "I
   definitely use that a lot"; right after 0.2, next to 19). Part 1: commands and
   options, generated with `clap_complete` from bunny's own command list
   (`bunny completions bash|zsh|fish`), installed by the `app-admin/bunny`
   ebuild so it works with no setup, with a Guide line and a VM test that
   presses Tab in bash. (Part 1 in `daily/tab-completion`: the command,
   the Guide pages and the VM test; the ebuilds' lines come with the next
   release, see `docs/RELEASING.md`.) Part 2 (`daily/tab-package-names`):
   package names for `bunny add` and `bunny remove` (short names like
   `firefox` complete too), and the generations for `bunny rollback`. Later,
   if it's missed: names for `bunny repo add` and `bunny repo remove`.
19. [~] **Your files, back in time** (the maintainer, December 23: Time
   Machine for the files in `/home`, such as Blender work). Today bunny
   saves the system, never your files. Three parts, each useful alone:
   - [x] **Part 1, on the same drive** (#588, merged December 30: `[backup]
     earlier_versions`, the `bunny-earlier-versions` service, `bunny
     rewind <file>` and `--restore`, the status line; the schedule
     choices and the leave-out list come with the drive steps). Snapshots of `/home` every hour (it's
     already its own btrfs subvolume, `@home`), thinned out as they age:
     hourly for a day, daily for a month, weekly after that, fewer when
     the disk fills up. A `[backup]` section in `bunny.toml` turns it on;
     one command lists the old versions of a file and puts one back as a
     copy, never over the file you have now without asking. bunny calls
     these "earlier versions", not backups: they bring back a file you
     deleted or saved over, but a dead drive takes them too.
     - [~] **`bunny import` leaves `earlier_versions` out**
       (`daily/import-earlier-versions`; found in part 1's review,
       December 29): on a system that has the service, the imported config
       doesn't say so, and the next switch would turn earlier versions off
       (the plan shows it; the ones kept stay).
       Import writes `[backup] earlier_versions = true` when the service
       is there.
   - [~] **Part 2, first step: one command, by hand** (`daily/backup-to-a-drive`):
     `doas bunny backup <folder>` copies `/home` to a mounted ext4 or btrfs
     drive that already has files, with a history. rsync, not `btrbk`
     (DESIGN.md says why). Next, each its own PR:
     - [~] On a full drive, name what a cut-short backup left behind
       (`daily/backup-full-drive`).
     - [~] `[backup]` names the drive (by its UUID, so bunny finds and mounts
       it), hourly by itself (`daily/backup-hourly`),
       "Backed up 20 minutes ago" in `bunny status`,
       and old backups thinned out like the earlier versions. The first part,
       naming the drive, is in `daily/backup-named-drive` [~]; the `bunny
       status` line is in `daily/backup-status` [~]. Before
       anything is thinned: two computers with the same name must not share
       a folder.
     - [~] How far along the first backup is, as a percentage
       (`daily/backup-percent`).
     - [~] Folders left out of it, `[backup] leave_out`
       (`daily/backup-leave-out`).
     - [~] Two computers with the same name each keep a folder of their own
       (`daily/backup-same-name`), so old backups can be thinned out safely.
     - [~] Old backups thinned out like the earlier versions, after each new
       one (`daily/backup-thin-out`).
     - [ ] `bunny import` leaves `drive`, `every` and `leave_out` out of the
       config it writes, so the next switch would turn hourly backups off
       (the plan shows it). bunny keeps the config of the last switch
       (`applied.rs`): take them from there.
     - [ ] A drive in Windows' format (exFAT, NTFS).
     - [~] Your bunny config (`/etc/bunny`) goes along in each backup, and
       the Guide says how to install a new computer from it
       (`daily/backup-config`).
       - [ ] `bunny install --config <folder>` takes the whole folder (host
         files, `[files]` sources, the lock), like a git repository. Today
         it takes only the `bunny.toml` from a drive, and the rest is a
         second command after the restart.
   - **Part 2, on another drive or a NAS.** The same snapshots copied to a
     second drive in the computer, a USB drive (it carries on when you
     plug it in) or another computer over SSH. Compare `btrbk` with doing
     it in bunny before choosing. A drive that isn't btrfs needs another
     way (copies in a plain folder). `bunny status` says when the last
     copy was made and warns when it's old. The copy is encrypted, or
     bunny says plainly that it isn't.
   - **Part 3, setting up the drive without partitioning by hand.** You
     pick a drive; bunny says what's on it and picks the safe answer, so
     you can just press Enter (or Next, in Binky):
     - **It already has files bunny can read:** the default is to keep it
       as it is and put the backups in a folder on it. Nothing is
       formatted. Formatting is offered, never the default: it lists what
       would be erased and asks you to type the drive's name.
     - **It's new and blank:** the default is to format it for backups
       (btrfs, encrypted if you say so), after a preview and a yes.
     - **Something is on it that bunny can't read** (locked, part of a
       RAID, an unknown format): never called blank. bunny says what it
       found and leaves it alone.
     - The drive your system runs from is never offered for formatting.
     Then **how much space**: "all of it" (the default for a drive that's
     only for backups) or a slider, "use 100 GB of this drive", changed any
     time. On btrfs that's a limit on the backups' subvolume (measure what
     btrfs quotas cost in speed first); on other drives bunny keeps count
     and deletes the oldest copies. Making room by shrinking a partition
     that's in use isn't planned: it can lose data.
   - [~] **Which `note.txt`?** (`daily/which-file`; the maintainer, December 29: "How does it
     know which is which that I want to pull?") Right after part 1 (#588)
     is merged, before the drive steps, in one small PR:
     - **The Guide page** ("Get back an earlier version of a file") says
       that you name the folder as part of the path
       (`bunny rewind ~/Documents/note.txt`), that only a name means the
       folder your terminal is in, that the first line of the answer
       gives the full path, and that a file you moved keeps its older
       versions under its old path.
     - **When `bunny rewind <file>` finds nothing,** it looks in the newest
       earlier version for the same name in your other folders and lists
       a few, each as a command to paste. Only in your own home folder,
       it stops looking after a second or two, and it never picks one for
       you.
     - The VM test: the same name in two folders, asked for from a third.
   - [~] **Everything back from a backup, in a new folder**
     (`daily/backup-restore`): `bunny backup --restore` copies one backup
     into a new folder in your home folder, `laptop 2026-12-28`, never over
     what's there. For a computer that's in use.
     - [ ] On a new install with nothing in `/home` yet: put the files back
       where they were. Today that's the Guide's `rsync` line. It needs a
       sure way to tell that `/home` is still as the install left it.
   - **Always:** going back never mixes the two. Undoing an update leaves
     your files alone, and bringing back a file leaves the system alone.
   - **Order: first after 0.2, ahead of Binky** (the maintainer, December
     23; Binky still starts that week). One PR per step: part 1; then a
     drive that already has files; then a blank drive; then the NAS; then
     the space limit. `[backup]` names its own drive, so none of it waits
     for `[disk]` (0.3), which takes the drive over later. Formatting a
     drive is a hotspot: CLAUDE.md's review gates apply. Binky shows it
     later: the last copy, and the slider through time. VM tests: a deleted
     file brought back, a full disk, the backup drive pulled out halfway,
     and a drive with files on it left untouched by just pressing Enter.
20. [~] **A simple drive tool, `bunny disk`** (the maintainer, December 23:
   Linux has many partitioning tools and none is easy to use; macOS's Disk
   Utility comes closest but is very limited: "I don't want to reinvent
   it. I just want to refine it"). Right after 19, whose drive setup is its
   first piece.
   - [~] **First step: see your drives** (`daily/disk-look`). `bunny disk`
     shows each drive as a bar with plain names and changes nothing. The
     code that reads the drives moved out of the installer, so both use it.
     Next, each its own PR:
     - [~] Ask "which drive?" and "what would you like to do?", with "use
       it as it is" (mount it, and say how to keep it that way) as the
       first job: `bunny disk --use` (`daily/disk-use`). The second question
       comes with the second job.
     - [ ] `bunny backup`'s hint to run `lsblk` can say `bunny disk --use`
       (after the open backup PRs, which change the same lines).
     - [ ] Unlock an encrypted drive, then open it. Later: Windows on the
       system's own drive, and a folder of your choice.
     - [ ] Erase it and start fresh. Before that, two things the first step
       showed: **a blank from lsblk isn't proof** (`disks::look_closer` asks
       udev or the drive itself; the installer should use it too: a real
       install runs as root, where lsblk knows, but `bunny install
       --dry-run` as your user can say "no filesystem" for a drive with
       files on it), and
       **a btrfs over two drives** shows as mounted on only one of them, so
       `Disk::unusable` would offer the other one for erasing (the
       installer too, when it's run on a system that's in use; on the live
       USB nothing is mounted, and the preview still lists it). [~] The
       second is in `daily/joined-drives`, for the installer and `bunny
       backup` too.
   - **Terminal first, then Binky on top** (decided): everything works as a
     bunny command, with no desktop, over SSH and on the live USB. Binky
     shows the same thing and bunny does the work.
   - **It starts from the job, not the partition.** Each drive is one long
     bar with plain names ("Bunny Linux, 400 GB", "Backups, 100 GB",
     "Free, 3.5 TB"), and device names only if you ask. Then: use it as it
     is (the default), use it for backups, erase it and start fresh
     ("where will you use it?" picks the format), or split the space (the
     slider; on btrfs a size limit, not a partition).
   - **No hidden queue:** one job, one preview, one button or question that
     says what it does. Erasing asks you to type the drive's name. On a
     running system, the drive it runs from is never offered.
   - Resizing real partitions stays with GParted at first: it's the
     riskiest part.
   - **Shared with `bunny install`** (the maintainer's idea, December 23;
     the details are still being worked out). The installer already reads
     the drives, leaves out ones in use, lists what will be erased and
     asks for the drive's name (`disks.rs`, `install/layout.rs`).
     Step one moves that into code both use, with the installer behaving
     exactly as before (every install test passes before and after). Later
     the installer can show the same bar, offer a second drive for
     backups, and install next to another system in free space; each is
     its own PR. Pressing Enter all the way through stays the guided
     install. The live USB, where nothing runs from the drives, is the
     place for jobs a running system can't do.
   - **Several formats, each one tested** (the maintainer, December 23: it
     has to stay as flexible as Gentoo). bunny recommends one and says why;
     the others are there to pick:
     - only used on Linux: btrfs (recommended), ext4 or XFS;
     - shared with Windows or a Mac: exFAT;
     - FAT32 for small USB sticks and devices that need it;
     - NTFS drives are used as they are; making new ones comes later, and
       so do F2FS and ZFS (ZFS isn't part of the Linux kernel).
     A format counts as supported only with its own VM test: make it, copy
     files on, restart, find the same files; and what happens on a full
     drive, a drive pulled out, and a missing program (bunny offers to
     install the format's tools).
   - **During an install, the same choices for every other drive.** The
     system's own drive keeps btrfs as the answer Enter gives, because undo
     needs it. ext4 and XFS become a choice there too, under
     "Advanced", saying plainly what you give up: no undo, no earlier
     versions of your files. Each is a real install test, so they come
     last, one at a time. Until then `--mounted` is the way.
   - Hotspot: CLAUDE.md's review gates apply to every step.
21. [ ] **The bunny logo in fastfetch, everywhere** (the maintainer,
   December 23). `fastfetch` shows your system's details next to a logo.
   Ours shows only because `bunny-release` adds a settings file. Someone
   with fastfetch settings of their own would probably see Gentoo's logo
   (Bunny says it's based on Gentoo), because fastfetch doesn't know Bunny.
   - **A version made of plain letters** (after 0.2), like Arch's and
     Gentoo's: it works with any font and on the plain console, where the
     dots probably don't show. A draft exists (41 characters wide, 19 lines
     tall, shaped from Nataliia Fedorova's logo). `bunny-release` ships it
     beside the dots. Check on a real console first what the dots do there.
     The spinner bunny shows while it works uses the same kind of dots:
     check it too, and give the console a plain one.
   - **Send the logo to the fastfetch project, once Bunny Linux is stable.**
     Their logo form (read December 23) needs a yes to "out of beta, alpha,
     RC", so not during alpha. It also asks for the public repository, a
     website with an ISO to download, art smaller than 50 by 20 characters
     with fastfetch's own colour marks, a link to the original picture, and
     a promise to tell them if the distro ends. An issue first, then the
     change itself, linked to it.
   - **Before sending: the logo's licence.** fastfetch would ship a copy
     with its program, so `branding/logo/LICENSE.md` has to allow that. The
     maintainer decides; Nataliia Fedorova stays credited.
22. [~] **Fortnite on Bunny Linux, by hand first** (the maintainer, December
   27; the page first, `docs/fortnite-page`; the VM test in
   `daily/fortnite-guide`, after 0.2). Epic opened Fortnite on Linux on
   December 2, and
   [Gentoo-EAC-v2-Fortnite](https://github.com/firesand/Gentoo-EAC-v2-Fortnite)
   (MIT) runs it on Gentoo with OpenRC, next to the normal start, with
   CachyOS's signed kernel.
   - **The line (the maintainer): never bypass the anti-cheat.** Only make
     what already works elsewhere work on OpenRC (CLAUDE.md, "Never work
     around an anti-cheat").
   - **Check before relying on it:** the helper gives Epic's setup program a
     systemd version number so it will install. That's about starting the
     service, not a check of the game's, but the clean end is Epic
     supporting OpenRC, or saying it's fine with this. Raise it when Bunny
     Linux writes to Epic.
   - **Now:** a Guide page for NVIDIA (out on December 27), and a VM test of
     everything that needs neither an NVIDIA card nor Epic's own files (not
     passing yet, so it isn't on `main`). **It worked on
     the laptop on December 27** (NVIDIA, encrypted, Limine): all checks
     passed and the game runs well. The page is marked experimental.
   - **Then:** AMD, on the desktop's free drive, as its own page.
   - [~] **Found on the way:** `bunny status` took the `-cachyos-eac` kernel
     for a newer kernel of Bunny's and asked for a restart forever
     (`daily/status-gaming-kernel`).
   - **Later, only if it keeps working by hand:** the OpenRC helper as a
     package in Bunny's repository, one line in bunny.toml, a check that says
     what's missing. The installer last, if ever.

23. [ ] **Update one program: `bunny update <package>`** (outside review,
   December 30; the maintainer said yes the same day). **When:** the first new
   feature of the building week from January 11, after fix 60, which is in the
   same code (the maintainer, December 30). `bunny update` always
   updates everything, so a security fix for one program means taking every
   other update too. Update only the named package and what it needs, show
   the plan and ask as usual, save a generation first, and change only those
   lines in `bunny.lock`. If it needs newer versions of other packages, list
   them all and ask once (fix 54). When a Gentoo security advisory names an
   installed package, `bunny status` can then give the exact command. A word
   after `update` is a config file today, so decide first how the two are told
   apart. The short name works as well as the full one (`bunny update
   portage`, `bunny update sys-apps/portage`: the maintainer asked on
   December 30); when two packages share a short name, bunny lists both and
   asks. VM test: one package moves and the rest of the lock stays the same;
   a name that isn't installed changes nothing and says so.
24. [ ] **"Can I trust it?" on the website** (same review; two of the three
   said things were missing that exist, such as the bug tracker, the security
   policy and the move from an existing Gentoo: they're hard to find). A
   short part on the front page, mostly links: what's tested every night and
   what isn't, the computers it was tested on, what an undo doesn't cover,
   how to report a problem (and a security problem, privately), how to check
   a download, how AI is used, and plainly that there's one maintainer and no
   outside review of the code yet. One line each. Do it together with 4d
   ("The website's download section, honestly"), so each thing is said once.
   - **Plain links, no live panel** (another outside review, January 1, asked
     for a status panel). The newest release, the open issues, the nightly
     test results and how security problems are handled: links only. A panel
     with live numbers would load something from another site for every
     visitor, or go out of date.
   - **The tested computers in short** on the download page: machine,
     graphics, Wi-Fi, Secure Boot and the date, taken from "Tested on" in the
     Guide, with a link to the whole list.
25. [ ] **Games need more memory pieces: on by default, in plain sight** (the
   maintainer, December 30). Linux limits how many separate pieces of memory
   one program may map (`vm.max_map_count`, 65530 unless something raises
   it). Some Windows games need more and simply close: Fortnite did, when
   leaving a match, and nothing on screen says why. Fedora, Ubuntu and Arch
   already set 1048576 for everyone; Gentoo doesn't. It's a limit, not
   memory: a program that doesn't need it never notices.
   - A new install's `bunny.toml` has it as a line of its own, with a comment
     saying what it is. Take the line out and it goes back to Linux's own
     limit. Nothing is guessed from the programs in the config, and nothing
     happens out of sight. The setting's name is still to choose.
   - An existing system isn't changed by itself. The Guide says which line
     to add.
   - Someone who already sets it with their own file (as the Fortnite page
     says today) keeps their value, and bunny says so if the two differ.
   - The Fortnite page and any other page about games explain what it is, why
     it matters and how to check it, and drop the steps done by hand.
   - VM test: a new install has 1048576 after a restart; with the line taken
     out, a switch and a restart give Linux's own limit back; an own file wins.
26. [ ] **A new front page for the website** (the maintainer, December 31, after
   a design of it). **When:** the building week from January 11, next to item
   23. The Guide's new look comes later, as an item of its own, because mdBook
   builds its own sidebar.
   - The headline, "Build it your way. Break it. Go back.", becomes three
     parts to press. Each shows that moment: the plan, a screen that stays
     black, and the boot menu. The rabbit from the logo makes one small hop to
     the change and back. Nothing moves by itself, and nothing moves for people
     who asked their computer for less motion.
   - Below it, only real things: an error from Portage next to what bunny says
     about it, a `bunny.toml`, and "What works today, and what doesn't yet",
     checked again at every release.
   - A light look and a dark one, following the computer's setting, and a
     second dark theme to pick. The choice stays in the browser and is never
     sent anywhere.
   - The download, help and news pages share the same style file, so they get
     the same colours in the same PR.
   - **"A good fit" and "Not yet"** (an outside review, January 1): two short
     lists near the top, so people know before they download. Good fit: you
     like Gentoo or NixOS, you're fine in a terminal, you have a VM or a spare
     computer. Not yet: you need a graphical installer, your only computer, or
     Secure Boot on from the start. Checked again at every release.
   - Items 4d and 24 change this page too, so each thing is said once.
   - **Afterwards, a pull request of its own: a first try in pictures.** Real
     screenshots from a VM, in the new look: install, write the config, see
     the plan, change something, undo it. Each step says whether it's only
     looking or changes the computer.
   - Credits page: the keycap set the colours come from (GMK Olivia).
   - Check: every page on a phone and on a wide screen, in each look, with the
     keyboard only, and with JavaScript off (the text and the download still
     work).

27. [ ] **Three everyday recipes for Hyprland in the Guide** (the maintainer,
    December 31, after a look at what a small desktop lacks: "just things
    that are essential and kind of make the quality of life"). For a building
    week, from January 11. A full desktop does these by itself; Hyprland
    doesn't. One recipe each, with ready-made tools, in this order:
    1. **Copied text stays after you close the app.** On Wayland it's gone
       with the app you copied from. `gui-apps/wl-clip-persist` (GURU),
       started with Hyprland. Say that it's not a history: only the last
       thing you copied. Check what it does with a password copied from a
       password manager, and say so on the page.
       Test: copy, close the app, paste. Failure case: without the tool the
       paste is empty, so the test really tests it.
    2. **A warning before the battery runs out, and sleep before it dies.**
       `sys-power/upower` with `sys-power/poweralertd` (GURU) for the
       warning. What puts the laptop to sleep on OpenRC still has to be found
       out and tested: UPower does that part through the login manager. If the
       laptop can stop charging at 80%, show that too (by hand; a line in
       bunny.toml would be a feature of its own). Test with a pretend battery
       in the VM, and the real thing on the maintainer's laptop. Failure case:
       a computer without a battery shows nothing.
    3. **Plug in a USB stick: open it, and take it out safely.**
       `sys-fs/udiskie`: it opens the stick, says so, and "eject" says when
       you can pull it out. It needs a notification program and, for some
       sticks, a password prompt; both are in the same table on the Hyprland
       page. Failure case: ejecting while a file is still being copied says
       no, and why.
    - They go on "What to add next" on the Hyprland page, each with its own
      short page only if it needs more than a few lines. Check whether Sway
      and Mango can use the same three.
    - The tools were looked up on December 31, not tried on Bunny yet.
    - Credit each one on the Credits page when its recipe goes in.

### The first ten minutes: a brainstorm (the maintainer, December 17)

Ideas only, kept for consideration ("we'll keep it all in consideration").
Nothing here is decided or built, and none of it goes before the 0.2
release. Mockups come at the end of the discussion, starting from the
earlier boot, login and desktop mockups (the maintainer liked their
animations).

- **Binky's own identity (the maintainer, December 17):** take ideas from
  macOS and Windows, never copy them; Claude says so when a proposal
  drifts that way. Test for every screen: could someone mistake it for
  macOS, Windows or GNOME? What's Bunny's so far: the snowy night sky,
  cream with one soft lavender, an italic serif for the big moments
  (Cormorant Garamond in the mockup, the maintainer's pick) with a mono
  for anything that is "the system", water for motion (the ripple, the
  pill that squishes), the bunny as a character, and undo you can see.
  The pill is the piece closest to Apple's, so it earns its place by
  behaving like water, not like Apple's island.
- **The newest direction: "an evening, made for you" (December 17, later
  that night; replaces the snow and the lavender below).** The mood:
  slow, intimate, evening, personal; "come back and see me" (the
  maintainer). Plum night `#140D12`, velvet `#261922`, cream words
  `#F1E6D6`, one wine accent `#9E3A57`, gold `#C9A96E` rarely, amber
  `#E8A44A` only for "this needs you". Italic serif for big moments,
  Geist for everyday words, Geist Mono for the system. Motion like wine:
  the bloom (a drop of wine in water) from the login into the desktop,
  the pill that pours open and splits into two drops, shutting down as
  the bloom in reverse. A greeting that follows the time ("Still up?"
  late at night), the bunny asleep on the lock screen. The Guide
  takes the same palette but stays light and readable (serif for titles
  only); the website can carry the animations. Mockup: "Bunny Linux: an
  evening, made for you" (13 screens, installer to goodnight). Binky in
  the installer: offered but off while it's young, ticked and
  recommended once it's solid (to settle, maybe with the other AIs).
  Wallpaper brief for an artist: wine and plum slowly turning into
  cream, soft, with a little grain; or a quiet room at night with the
  bunny tiny on a velvet chair. Still ideas, nothing decided.
- **Tonight's refinements to the evening look (December 17, late).**
  Ideas only, nothing decided.
  - **The feeling to keep:** warm, intimate and grown-up, an
    opinionated desktop with its own mood. Warm light, slow motion, a
    voice that talks to you; never crude, never a gimmick.
  - **One look; time gives it variety.** The design language stays one
    thing. The colours follow the day, fading so slowly (over an hour
    or two) that you never catch them moving: **Sun-kissed** in the
    morning (warm sand, rosé, plum words), **Golden hour** in the
    afternoon, **Afterglow** at dusk (pinks and plums), then night:
    **Lamplight** (Bordeaux, the evening in, the default) or
    **Moonlight** (indigo, silver words, a cool berry accent, silver in
    place of gold; the evening out, where the snow can come back). Stop
    at those; more and you'd never notice any of them. Every shade in
    between must stay easy to read, and there's an off switch for one
    look all day.
  - **Each mood keeps one temperature.** The first Aubergine try looked
    off because cool purple sat next to warm cream; Moonlight is all
    cool, Lamplight all warm. Amber means "this needs you" in every
    mood.
  - **Lamplight, to refine next:** a real lamp glow, a touch warmer and
    brighter near the top, darker toward the edges, not flat Bordeaux.
  - **The pill follows the mood.** Apple's island is black because it
    hides a camera; Binky's pill hides nothing, so it takes each mood's
    "velvet" (deep Bordeaux, cool indigo, warm sand by day), always a
    touch lighter than what's behind it so it stands out.
  - **The launcher opens like a water drop:** a bead forms under the
    pill, lets go, and swells into the card with a soft wobble; at rest
    the card sits on its own with a clean gap under the pill. A proper
    motion mockup comes later, separate from the screens.
  - **A comparison once the look is put together:** Bunny next to macOS,
    Windows 11, KDE, GNOME and COSMIC, same screens side by side.
  - Mockup: the "Evening palettes" and "Fonts" pages of "Bunny Linux:
    an evening, made for you".
  - **Settled later that night (still ideas until the cycle after 0.2):**
    - **Retro in the feeling, modern in the form.** Keep the warm lamp,
      the dark room and the serif greeting; make everything you look at
      crisp: no film grain, no glow on letters, frosted glass cards with
      a hairline edge, lots of empty space, the big greeting set to the
      left, gold shrunk to a dot. The maintainer picked this over the
      1960s-lounge version.
    - **The day's lights, renamed:** Sun-kissed (morning), **Siesta**
      (afternoon; "Golden hour" is dropped), Afterglow (dusk), then
      Lamplight or Moonlight.
    - **Sun-kissed is a muted warm sand, never white.** No flashbang:
      the morning light rises over the first minute after login, and
      before sunrise where you live it stays night.
    - **Afterglow is the bridge,** a dusky rose mid-tone (about
      `#7A4A56`) between the light afternoon and the dark night: pink and
      coral glow from the bottom, dusk-blue from the top.
    - **Words switch quickly; the light drifts slowly.** Fading text
      colour slowly makes it unreadable halfway (seen in the dusk GIF).
      The background drifts over an hour or two, but words and cards
      switch together in a couple of seconds, at the one moment when dark
      and light text both read well on that sky.
    - **Dawn is the dusk in reverse.** From Moonlight: the stars fade,
      the blue pales, warm light comes in from the side and settles into
      Sun-kissed, with the same quick text switch. From Lamplight: the
      lamp dims as daylight takes over.
    - **Start-up is always night.** Plymouth and the disk-password screen
      run before the system is up and can't follow the clock (as far as
      we know; to check), and boot code is the riskiest place for
      cleverness. So the start is always the dark room, and the light of
      the hour comes up after the password, at the login (greetd and the
      Quickshell greeter can follow the day fully).
    - **The sun times come from the time zone picked in the installer;**
      no location tracking. The graphical installer (0.3) keeps a time
      zone picker; look at it again when the installer is refined.
    - **Settings › Appearance** holds "The light follows the day" (on by
      default, off keeps one light) and a choice of Lamplight or
      Moonlight for the night.
    - **The name:** "Bunny Linux" whenever it explains what it is (titles,
      the first mention on a page, the Guide's introductions, anything
      official or searchable); "Bunny" in the friendly, everyday places
      after that.
    - Mockup pages: "Through the day" and "Real screens, all day";
      the GIF "Bunny dusk transition".
  - **The design debate (December 17, late; GPT-6 Luna and Gemma 4
    31B on Duck.ai, one round of push-back each).** Ideas to take into
    the look's cycle, nothing built:
    - **Both agreed:** the identity holds (one north star, intimacy);
      the warmth works because it comes from restraint, space and
      pacing, not cute words; the pill is the part most like Apple's
      island; Bunny's strongest difference is the greeting, the room
      and the History page with undo in plain words.
    - **Cut the pill splitting into two drops.** For two things at
      once, the pill widens instead ("♪ Blue in Green · Updating"),
      with a maximum width; Gemma's orbiting satellite was turned down.
    - **One family of metaphors:** liquid (the drop, the bloom). Snow
      only in Moonlight; fewer named effects overall.
    - **The pill's jobs must not be hidden:** a clear hover and focus
      state, keyboard and screen-reader access, "Super+Space" shown in
      the empty launcher, a first-run card. The pill stays crisp; the
      light around it is atmosphere, never the thing you click.
    - **"Safe Type":** a switch that swaps the italic display face for
      bold Geist (thin italics can shimmer with astigmatism).
    - **"Steady light"** offered during setup, next to the off switch.
    - **Contrast and motion:** check every in-between shade for
      contrast; reduced motion turns off the bloom, the drift and the
      snow; never colour alone for state (the amber dot also says it).
    - **Sound (Gemma's idea):** a soft wooden "thunk" when the launcher
      opens, a rising swell for the login bloom; never a ping, ding or
      pop.
    - **Copy:** "come back and see me" is the intent, never words on
      screen. Keep "You're here". Open question for the maintainer:
      Luna would make greetings like "Still up?" opt-in because from an
      OS they can feel like a comment on you; Claude would keep them on
      by default, kind and never judging, with an easy off.
    - **Round two, with the mockups as pictures** (five lights, the
      Lamplight and Afterglow screens, the comparison, the dusk frames):
      - Both: Settings › Appearance is the weakest screen (a plain theme
        picker). Replace the small swatches with a large live preview of
        the light across the day; make "follow the day" versus one fixed
        light clearer. (Gemma wanted soft blurred shapes instead of
        boxes; the live preview is the stronger fix.)
      - Both: the small grey labels are too faint, worst on Lamplight and
        Afterglow. Raise their contrast; no see-through grey in place of
        real hierarchy. Gemma: brighten the words on Afterglow too.
      - Both: the daytime lights read "boutique hotel" more than
        intimate. Gemma: the night lights need deeper shadows and a
        tighter, more concentrated light source.
      - Both: the bunny is more name than identity; one sleeping bunny
        is an Easter egg. Give Bunny one or two quiet signatures in how
        things behave, or let the name stand.
      - Split on the pill: Luna saw a small status control, not Apple's
        island; Gemma still saw the island and suggested a less uniform,
        hand-blown-glass shape.
      - The comparison table is shorthand, not fact: say so on it, and
        admit the trade (no dock or panel: atmosphere over efficiency).
    - **Later that night: a summer day by the pool.** The maintainer
      asked for more warmth by day, a summer story. Now: Sun-kissed is
      warm bronze with one crisp pale line of light; Siesta is deep honey-bronze; Afterglow is copper and wine
      (the cool plum broke the one-temperature rule) and keeps the line
      of light under a silk wrap, "something warm after swimming"; night got
      deeper shadows and a tighter lamp. Each light got three versions
      of its signature (mockup page "Every light, three ways").
    - **Round three (pictures of all fifteen):**
      - Luna: morning A line of light, afternoon C pool light, dusk A silk
        wrap, night A lamp overhead, Moonlight B moon through the window.
        Candlelight is a romance cliché; snow is out of season for a
        summer story; pool light could compete with the greeting.
      - Gemma: morning B linen curtain, afternoon B leaf shadows, dusk A,
        night B lampshade cone, Moonlight B. Defends candlelight's
        flicker; agrees snow should go; city lights look like a stock
        photo; the line must stay subtle or it turns literal; pool
        light is too busy next to the text.
      - Both: dusk A (silk wrap) and Moonlight B (window). Both against
        snow in the summer story and against the city lights.
      - Still the maintainer's choice: morning (line of light or curtain),
        afternoon (pool, leaves or blinds), night (lamp, lampshade or
        candles).
    - **Round four, and the conclusion: one line of light all day.**
      The maintainer leaned on the line of light and asked for the same
      idea at every hour, then for finer textile details after dark.
      Tried: the line at every light, lace as light through lace, and
      five details at night (lace edge, sheer, satin ribbons, the curve,
      curve plus lace edge).
      - Luna and Gemma agree: the line holds up as the signature; Siesta
        was weakest (several bands read as generic wallpaper); the door
        line at night needs a visible spill or it reads as a divider;
        only door-through-lace earns a place, now and then; cut the
        ribbons (too literal) and the sheer panel (reads as a
        fabric sample, not light); the curve is the find.
      - Readability test (WCAG contrast on every bit of text): the
        greetings passed everywhere; the Sleep / Restart / Shut down
        buttons failed where the light lands, worst in the afternoon,
        and the afternoon Wi-Fi status failed narrowly. Fixed with a
        small frosted backing behind the buttons and full-strength text.
      - **Decided by the maintainer:** morning, the line of light; afternoon,
        one beam of honey light, no bands; dusk, the line under a silk
        wrap; night, the line curves, and a faint lace shadow fills the
        curve's light, kept close to the line so the screen keeps its
        space (the wider and bigger versions were tried and set aside;
        no lace strip along the bottom: it read as a border sewn on); Moonlight, the same curve in silver;
        now and then, a door left ajar with its light through lace on
        the floor (replaced December 17: see "Now and then, settled"). Lace only ever as light through lace. Mockup page
        "The conclusion".
      - Next, after 0.2: put these versions on the real screens (login,
        desktop, launcher, lock); keep the curve big on the login and
        lock screens and quieter behind open windows.
    - **Round five: "Still up?", after midnight.** The maintainer asked
      for Moonlight to feel bolder, still professional: a hint, never a
      picture of anything. Tried on the silver curve: a wide diamond
      mesh, black gloss with a red edge, a cord, a satin ribbon; then the
      mesh breathing, the mesh with silk, and smoked glass.
      - Luna and Gemma: the mesh first (faint, or it turns literal);
        the cord fails (too literal); black gloss reads as a club flyer.
        Boldness works as an undertone, never the headline. Gemma: a slow
        breathing light; Luna: smoked glass. Both warned that a personal
        late-night greeting can embarrass on a shared screen, and that
        Gentoo users may see the look as decoration.
      - **Decided by the maintainer:** mesh and silk: the silver
        curve's light falls through a faint diamond mesh, and below it a dark
        silk shimmer drifts slowly and brightens when the mouse moves
        (still under reduce motion). Greeting "Still up?", with
        "Come in quietly." under the password.
      - Must come with it: one plain switch for the late-night look and
        the name in greetings (shared screens), and the whole look easy
        to turn off for people who want a plain desktop.
    - **Dusk, settled (December 17, late).** Dusk was the hardest screen:
      a clean drawn line kept feeling rigid next to the others. Both
      debate AIs pointed to motion and timing over shapes, and the
      maintainer's own reference was a water-ripple lamp in his room:
      slow, warm light moving on a wall.
      - **Decided by the maintainer:** dusk is slow, silky flames in
        copper and gold, many and of varied width, flowing diagonally up
        from the bottom right, with warm light filling the spaces between
        them, on the copper dusk. A still by default; slow motion as an
        option you switch on (stopped under reduce motion). The flames
        fade out behind the words and the power buttons; every bit of
        text passes the contrast check. Mockup: "Dusk · the flames,
        still, gaps filled" and the moving version beside it.
      - Thin strands are out (they read as unsettling); the motion
        version costs a little battery, so it stays opt-in.
    - **Now and then, settled (December 17, late).** The door left ajar
      felt stiff next to the softer screens. The maintainer asked to stay
      with the materials the day already uses (lace, sheer, silk, the
      line of light) and to try textile details instead of a scene.
      Tried: a lace band, a seam, a seam under lace, silk with a lace hem;
      then four takes on the lace band (bolder, its edge lit, with a seam,
      with a little silk).
      - **Decided by the maintainer** (with a second opinion at home): a
        band of lace curving in from the bottom-right corner, its top
        edge catching the day's line of light, a faint sheer below it.
        The line of light carries through to the last screen of the day.
        Mockup: "6 · Now and then · lace, its edge lit (chosen)".
      - Set aside: the seam (too short to read), the silk version (lovely
        but too quiet), the bolder band (louder than the rest of the day).
      - Then put on the same arch as 10 pm and after midnight: it rises,
        crests and falls away, so the last three screens share one shape.
    - **Dusk, changed (December 17, later still): one curve.** Seen next
      to the rest of the day, the flames felt busy. The maintainer asked
      for less: polished, sun-warmed, classic, with definition rather
      than haze. Tried: fewer flames, one satin sheen, golden hour with
      one line, palm shade, then a single sculpted curve.
      - **Decided by the maintainer:** dusk is one long, flowing curve
        down the right side, lit crisply along its edge by the low sun
        and falling into soft shadow, with a matte warmth just inside the
        lit edge (a glossy sheen was tried and read as glass). It
        replaces the flames; the moving flames stay in the mockups as a
        set-aside idea. Mockup: "3 · Dusk · one curve, matte warmth".
      - **Every greeting one weight heavier** (Cormorant Garamond italic
        at 600 instead of the lighter weight): the thin weight felt too
        delicate; the heavier one is more sure of itself and still
        elegant. Check it against the boot and installer type when the
        look is built.
    - **After midnight, one addition (December 17, late).** Polished
      versions of 10 pm (black satin) and after midnight (a fine gold
      chain instead of the mesh) were tried. The maintainer kept the
      earlier designs, with one change: after midnight keeps the faint
      diamond mesh and the silk, and adds a fine gold chain lying along
      the silver curve, catching the light in a few places. The greeting
      stays "Still up?". Mockup: "5 · After midnight · ... and a gold
      chain".
    - **Morning, one addition (December 17, late).** The same fine gold
      chain appears in the morning, draped like a necklace across the
      bronze and crossing the line of light, catching the sun in a few
      places with a faint shadow under it. So the chain opens the day
      and comes back after midnight. Mockup: "1 · Morning · the tan line,
      a gold chain across it".
      - Set aside: the chain lying along the line (reads as a cable).
      - **Planned, special days only:** a small gold bunny charm hanging
        from the chain (birthday, release day), drawn from the final
        logo once the artist's files arrive. Not before: no guessed
        bunny.
    - **The day is five screens (December 17, late).** Morning,
      afternoon, dusk, 10 pm, after midnight. "Now and then" is dropped:
      the day tells the whole story without it, and the bunny charm on
      the chain is the special-day moment. The afternoon stays as it
      was (a deeper bronze and crisp-edged beams were tried; the soft
      beam reads most like real light).
    - **After midnight says "Late night" (December 18).** The greeting
      becomes "Late night, *name*." with "Come in quietly" under it. A
      question about why you're awake ("Still up?") reads as a comment
      on you by the hundredth night; "Late night" just names the hour.
      "Still up?" can stay as a choice in Settings. Mockup: "3 · After
      midnight · "Late night"" on the "Fixes from the third debate" page.
- **The interface: a line of light along the top (proposed, December 18;
  built after 0.2).** Instead of the pill, one thin warm line of light
  along the top edge, the same line as in the wallpapers. Pointing at
  it, clicking it or pressing Super+Space opens a card with the time,
  quick switches, what's playing and missed notifications. A download
  fills the line; it hides completely in fullscreen games; a line on
  every screen, notifications only on the one you're using; a clarity
  mode with solid, larger type and no motion. Tested in mockups
  ("The line of light: three tests") and talked through with other
  models; what's settled so far:
  - **The time and battery are cut out of a soft swell in the line**,
    so the line never breaks: it widens gently into a lens of light
    where the words sit, dark letters on cream.
  - **Quick switches are gold when on**, with dark letters. Wine and red
    are kept for real problems, so they still mean something.
  - Still open: how the card opens (spreading rather than sliding), and
    exact speeds for every motion, measured so nothing feels slower.
- **Colour: a blend, to try in the mockups.** Keep the black and cream
  base (DESIGN.md "Look and feel"); a deep purple as the one accent (the
  boot line, the focused password field, the pill when it's busy), a
  pinker, brighter one than Gentoo's so it reads as Bunny's; orange-red
  only for "this needs you". DESIGN.md already lists Lilac `#C6B6FF` as
  an accent choice; this would make a deeper purple the default.
  Decided only after the mockups.
- **Power on:** Limine's menu hidden; the bunny on black with a thin
  purple line, no text. The disk's password field lives inside that same
  screen. Esc shows the real messages.
- **The boot menu shows itself after a change, then hides again.** After
  an update or a switch that touches the next start, the menu appears on
  that start with the new version picked; once the desktop is reached,
  the start is marked good and the menu hides on later starts (as
  Fedora does). Goes with queue item 4b.2, trial boots. While the menu
  is hidden, the boot screen shows "hold Esc for options" for a moment.
- **Login:** carries on from the boot screen (same black, the falling
  snow from the old mockup), a big quiet clock, the password field with
  a soft purple glow. A Settings choice, off by default: skip this login
  when the disk password was just typed at boot.
- **Login to desktop: a ripple.** On the right password, a ripple spreads
  from the field to the edges of the screen, showing the desktop as it
  goes, and gathers into Binky's pill at the top. (A field that floats up
  into the pill was considered and dropped: it might look odd.)
- **Binky is a choice in the installer, off by default,** and can be
  turned on or off later in Settings (one line in `bunny.toml`).
- **First start only:** the pill grows into a short hello card (the
  launcher's keys, the corner for Wi-Fi, sound and battery), then
  shrinks away for good.
- **Installing an app (parked, to look into later):** a store that is
  one more editor of `bunny.toml`. For Gentoo packages it needs its own
  backend calling `bunny add` (Gentoo has no maintained one for the
  COSMIC or KDE stores, as far as we know; check). Under the install
  button, one line saying ready-made or built for this computer, with
  roughly how long, and a switch; the default follows the install's
  choice. Flatpaks from the store should land in the config by
  themselves (today `bunny status` shows them and `bunny add --flatpak`
  keeps them). Whether COSMIC's Store can show any of this, or Bunny
  needs a small store of its own, is the open question.
- **Updates:** no pop-up; a small dot on the pill (cream for normal
  updates, orange-red for a security fix). Clicking it shows the updates
  in plain words and roughly how long, one button; the pill shows
  progress while you work; at the end, "up to date", a quiet "restart
  when you're ready" after a kernel change, or an orange card that says
  what failed and that nothing changed.
- **When something goes wrong:** Settings › History (mockup "Bunny Linux:
  History, undo you can see"), or the boot menu if the computer won't
  start. Notifications say a version was saved first and carry **no
  Undo button** (decided December 17: going back is too big for one
  stray click; it happens in History, where you see what's undone).
- **Power menu and shutting down:** opens from the pill or Super + Esc;
  the pill grows into four choices (lock, sleep, restart, shut down).
  Any message ("An update is waiting. Restart to finish it.") is one
  centred line under all four, never under one button, so the row stays
  even (the maintainer, December 17). Shutting down is a quiet fade to black, **no countdown**
  (decided December 17). It only stops to ask when something would be
  lost ("Kitty is still running something. Close it anyway?").
- **Mockup:** "Bunny Linux: the first ten minutes" (eight screens, the
  night-sky look; the ripple plays). The first purple, `#B05CF0`, was too
  strong and neon ("Tron vibes", the maintainer, December 17); the mockup
  now uses a soft pastel lavender, `#C9B8E2`, with no glows, to sit with
  the cream. For judging, not a decision.

## Where we are

| Phase | What it gives you | Status |
|---|---|---|
| 1. Read a system | `import`, `check`, `plan` | ✅ Done, tested on a real desktop |
| 2. Change a system | `switch`: packages, USE flags, services, backups | ✅ Done, tested in the VM |
| 3. Undo | snapshots, `generations`, `rollback`, `clean`, boot-menu undo | ✅ Done, tested in the VM |
| 4. Same system everywhere | lockfile, `update` | ✅ Done, tested in the VM |
| 5. Understandable errors | plain-English emerge errors, `status`, `diff` | ✅ Done |
| 6. Fast installs | prebuilt package cache, `bunny serve` | 🟡 Gentoo's own binary packages by default (`getbinpkg`); Bunny's cache and `bunny serve` not started |
| 7. Installing Bunny Linux | installer, ISO, hosting | 🟡 Live USB (about 840 MB) with the terminal installer (the graphical one is off the USB until it's finished, decided December 12); installed on real hardware November 23 (the test machine) and November 29 (the G16); three clean installs in a row in the VM on December 5 and 6 |
| 8. Security | SECURITY.md and a dependency check (December 14); signed releases (0.2); Secure Boot (a gaming kernel waits on news about anti-cheat on Linux) | 🟡 SECURITY.md, private reporting, cargo-deny done; signed releases and Secure Boot next |
| 9. The look | boot animation, GRUB theme, login screen | ⬜ |

**Version 1** (phases 1–5, running on an existing Gentoo install) is **done**.
The **whole vision** (all 9 phases) is roughly **two fifths done**.

**Order agreed with the maintainer (November 2026):**

1. ~~Code cleanup so other people can review the code, then an independent
   review~~ (done; its fixes tested and merged)
2. ~~A first, minimal ISO (terminal installer, no desktop)~~ (done)
3. ~~The maintainer's dry run in the VM~~ (done, November 2026)
4. ~~Guide and bunny fixes from what the dry run found~~ (done)
5. **Now: the "Stability first" gate below**: fixes from real-hardware
   installs (the clean install pair passed December 5 and 6), `make.conf` in
   `bunny.toml`, and a week of daily use on the maintainer's new laptop (the
   G16; see its section), which started December 6
6. The rest of the Portage helper
7. **KDE Plasma as the default desktop** (decided December 5, 2026; see
   DESIGN.md "Desktop"): both installers ask "Desktop: KDE Plasma
   (recommended) / Hyprland / No desktop" (Hyprland back in the list, the
   maintainer asked on December 11: plain Hyprland with a working starter
   config, a terminal and a launcher, no Bunny shell yet; never anyone's
   own dotfiles in the USB image or the installer, the maintainer adds
   theirs after installing), and `[desktop] name = "plasma"` installs
   Plasma from prebuilt packages with a login screen (SDDM) that starts it.
   Then the **boot animation** (Plymouth), with no console text anywhere
   on graphical installs: starting, the disk password, restarting,
   shutting down and the restart after installing (DESIGN.md "Boot
   experience", "No text, start to finish"). Esc still shows the text.
   Bunny Desktop, Binky and the login screen's own look come after alpha.

**When 0.1 alpha is tagged (the maintainer's checklist, December 11):**

- [ ] **Everything shows the current status**: the GitHub repository (README:
      what works, what doesn't yet, how to try it; the About text and
      topics), the Releases page (a real "0.1 alpha" release with notes,
      the binary and the USB image, next to the rolling Preview), the Guide
      (every page matches what bunny does at that version; the front page
      says alpha), this roadmap's "Where we are" table, DESIGN.md, the
      CHANGELOG's `[0.1.0]` section, and the overlay's `bunny-bin` ebuild.
- [x] **The maintainer's personal statement** on the GitHub page, written
      together as the finishing touch (asked December 11): their take on
      AI in this project, and looking for a community around it. Remind
      the maintainer when the alpha release is being prepared. **Written
      before the tag** (decided December 11), even if the tag waits a day
      or two after the G16's week.
- [x] **A friendlier CONTRIBUTING page**, written with the maintainer
      next to the statement (asked December 11: it reads cold and too
      much at once, and could turn people away). A short, warm page in
      the maintainer's voice: what Bunny Linux is for, ways to help that
      aren't code (trying it, reporting what confused you, the Guide,
      art), one easy first step, where to ask; the module map and the
      rules move to a separate `docs/ARCHITECTURE.md` for people who
      want to dig in. Also: "good first issue" labels on a few small
      items, and issue templates (bug, idea).
- [x] **A community chat** (the maintainer, December 11; to revisit
      together): a Bunny Linux server on fluxer.app (hosted, not
      self-hosted), with a simple layout (welcome and rules, announcements,
      general, help, show your setup, development) and layered spam
      protection (a wait for new accounts, filters for mass mentions and new
      members' links, slowmode, a few trusted moderators). The invite goes in
      the README and CONTRIBUTING. (December 13: the server exists; its
      never-expiring invite is in the README, CONTRIBUTING, the statement,
      the Guide and the issue templates.)
- [ ] **Two version numbers** (decided December 11): the distro is "Bunny
      Linux 0.1 alpha" (`/etc/os-release`, the USB image, the release's
      title); the bunny tool keeps counting from its own `v0.1.0`
      (November 17), so it's `v0.2.0` in the same release. The release
      notes, the README and the Guide say both and why.
- [ ] **Release steps** from `docs/RELEASING.md`, with the image names from
      the "Names for the USB images" item.
- [ ] **First tests after the tag:**
  - [ ] A terminal install in the VM, then **Hyprland** added by
        following the Guide, to see it start and work. (Was a graphical
        install; the graphical installer is off the alpha USB.)
  - [ ] **The G16, installed by hand following only the Guide** (the
        maintainer's second time), to find what the Guide leaves out.
        Back up `/home` and `/etc/bunny` first; the laptop's own
        `bunny.toml` brings the rest back.

**After alpha, in this order (the maintainer, December 11):**

- **One release, seen together**: the desktop choice (Plasma, vanilla
  Hyprland, none), the boot animation and the installer's new look (the
  graphical installer back on the USB, finished, with Wi-Fi; it may slip to
  0.3, and that's fine) land as
  one visible step (0.2), not a little at a time. How (the maintainer,
  December 11): each piece is still its own PR, tested on its own, but
  merged into a `next/0.2` branch instead of `main`. When all of them are
  in, a USB image built from `next/0.2` is installed start to finish in the
  VM (and on the G16) to see it as a whole, and only then does `next/0.2`
  go into `main` as one PR. Fixes found along the way go into `next/0.2`
  too; `main` keeps getting urgent fixes only.
- **The manual install, refined and stable, also in 0.2** (the maintainer,
  December 12): the config-first install ("Config first, then install,
  like NixOS" in phase 7: `--new-config`, edit with nano or vim, then the
  install follows the file from the first package, compile everything
  included), and installing by hand with the Guide, tested on the G16
  until it's smooth. Part of the same whole-0.2 test.
- **A practical Guide, part of the 0.2 manual install** (the maintainer,
  December 12, after reinstalling the G16 by following the Guide): every
  step is something to copy and paste, with what it does and what you
  should see; the Guide never assumes you know Gentoo or NixOS and teaches
  as it goes (Gentoo's Handbook for detail, NixOS's manual for working
  examples, neither one's gaps). "Add a desktop" becomes a choice with a
  full recipe for each (Plasma, Hyprland, Mango, Sway, …: packages, the
  `bunny.toml` lines, first start, what to check), so not wanting Mango is
  never a dead end. Common detours get the same treatment (NVIDIA, Wi-Fi,
  Flatpak, gaming, a login screen), each with "If you see this" boxes for
  the errors people actually hit.
  - [~] **Guide: "Add a repository (GURU, hyproverlay and others)"**
        (December 13): what a repository is and the trust warning, bunny's
        own offer, adding GURU and hyproverlay by hand, testing versions,
        checking it worked, removing one. (PR open.)
  - [~] **Guide: "Software that isn't in Gentoo"** (December 13): the
        order to try things in (a package or another repository, Flatpak,
        AppImage, `/opt`, distrobox, pipx and npm), what each one means for
        `bunny.toml` and rollback, and keeping a note of what's outside it.
        AppImage and distrobox not tested on Bunny yet. (PR open.)
- **Binky (Bunny Desktop): not in 0.2, a later version** (moved December
  12). Still worked on slowly on the G16 once it runs alpha; when it's
  done it becomes the recommended choice, and vanilla Hyprland stays as
  its own choice.
- [ ] **`bunny add` and `bunny search` look in other repositories too**
      (the maintainer, December 12, reinstalling the G16). Today bunny only
      knows a short list of packages that live elsewhere (Mango, Hyprland,
      Howdy). It should find any package in GURU (and other repositories
      in Gentoo's list), say where it is and whether it's only a testing
      version, and ask, the same way it does for Mango.
- [ ] **The Guide, offline, on the USB** (the maintainer, December 12,
      found reinstalling the G16: the USB only shows the Guide's address,
      so someone with one computer has nothing to read it on). A `bunny
      guide` command shows the Guide's pages in the terminal from a copy
      built into the USB (a few MB of text); the graphical installer can
      open the same pages. Not urgent: a phone works for now.
  - [~] **Guide: apps and GTK** (December 13): "Install a program" made
        practical (in short, finding a package elsewhere, checking it worked,
        Flatpak step by step) and a new page, "Make apps look right on a
        Wayland desktop" (`[desktop] dark`, fonts, portals, themes; what
        bunny does and what your dotfiles do). (PR open.)
- [ ] **Later, not important: install from any live Linux USB** (Arch's,
      Fedora's…), not just Bunny's or Gentoo's. bunny checks first that the
      tools it uses are there (cryptsetup, btrfs, sgdisk…) and says plainly
      what's missing.
- [ ] **More desktops, later, each tested before it's offered:**
      Wayland: Sway, niri, Mango; X11: Xfce, i3, Window Maker; maybe MATE or
      Cinnamon (they work with OpenRC and elogind). Not GNOME while bunny is
      OpenRC-only.
  - [~] **Guide: a page per desktop** (December 13): a new "Desktops" part
        with full recipes for KDE Plasma, Hyprland, Mango and Sway, and "Add a
        desktop" as a short chooser. Plasma and Hyprland are written from
        the documentation, not yet tested on Bunny. (PR open.)
- [ ] **Bare-metal tests on the desktop's spare SSD** (the maintainer's
      idea, December 11, if Windows moves into a VM with GPU passthrough):
      real AMD hardware next to the G16's Intel + NVIDIA. The spare is the
      **Samsung PM981 NVMe** (Windows today, freed once Windows is a VM).
      Never the Lexar NS100 SATA SSD (Fedora, which stays) or the Samsung
      MZVLB512 NVMe (the desktop's Gentoo); all three are 512 GB, so pick
      by model in the installer. Expect the firmware to start the new
      install first afterwards.
- [ ] **The maintainer's desktop PC**: first `bunny import` on its existing
      Gentoo (version 1's job: nothing is reinstalled, and the VMs and the
      4 TB drive stay as they are), once the G16 has run alpha for a few
      weeks. A clean reinstall only after Steam and gaming are tested (it's
      the gaming machine) and the VM setup has a backup.

**Stability first (decided November 21, 2026).** The graphical installer
(#96) stays at part 1, plain, while everything gets as stable as possible.
Its next parts (Wi-Fi, the top bar and step counter, the map, the
`bunny.toml` panel) wait for this gate, and sessions don't start them before
the maintainer says go. Tell the maintainer when the gate looks met:

- [ ] Every "Fixes from the …" list above is empty (or only has items the
      maintainer moved to later).
- [x] Two fresh installs from the USB in a row with nothing new found: one
      with the terminal, one with the graphical installer.
- [x] The encrypted laptop-shaped VM passes (#47 and #74 passed November 24:
      conversion, then undo from the boot menu with `/boot` on the EFI
      partition, kernel put back on the next start).
- [ ] The maintainer's laptop (the G16) runs Bunny Linux day to day for about a week
      with developer mode on, and the reports show nothing new that's
      serious.
- [ ] No open PR older than a few days that's waiting on a fix.
- [x] `make.conf` in `bunny.toml` (below), decided December 6: it closes
      another "lives outside bunny.toml" gap like the G16's GRUB settings.
  - [x] Part 1 (#245): `[build] makeopts` and `cflags` (MAKEOPTS, CFLAGS and its
        C++ and Fortran twins), in bunny's own block of make.conf.
  - [x] Part 2 (#255): global USE flags (estimate 46 vs Portage 51 in the VM). These do rebuild packages, so the plan has
        to say roughly how many, and which would no longer be prebuilt.
        (`[build] use`; the plan's count is an estimate from each installed
        package's recorded flags, not Portage's own answer.)
  - [x] Part 3a (#261): `[build] languages` (`L10N`) and `rustflags` (`RUSTFLAGS`).
  - [x] Part 3b (#263): `FEATURES`. Careful: bunny's line comes last in make.conf,
        so a list without `getbinpkg` would quietly stop prebuilt packages.
        The plan has to say so (or bunny keeps `getbinpkg` unless asked).

**After about a month of daily use (around early January 2027): reinstall
the G16 from scratch** (the maintainer offered, December 7). A clean install
of the newest live USB on real hardware, restoring from the G16's own
`bunny.toml` (host file, kernel options, `[build]`), to test that bunny really
reproduces a lived-in system. Compile everything from source for this test
(no binary packages: `FEATURES="-getbinpkg"` / `--getbinpkg=n`), so the whole
system is built the way `[build]` says, not just the packages compiled after
it. Expect it to take most of a day. Back up `/home` and `/etc/bunny` first. Remind
the maintainer when the month is up, and write down anything that didn't come
back by itself.

**Met: Bunny Linux 0.1 alpha was released on December 13, 2026** (with
bunny v0.2.0). Before that it was pre-alpha: it installs and boots, but fresh installs still find bugs and
nobody uses it day to day yet. At alpha: tag and release 0.1 (see
`docs/RELEASING.md`), say "alpha" in the guide's introduction, and remind the
maintainer about hiring the artist (`docs/ARTIST-BRIEF.md`).

- [ ] **GitHub tags releases itself** (the maintainer, December 13: the AI
      workspace can't push tags, so 0.1 alpha needed the desktop for that
      one step). A workflow on `main` notices when `Cargo.toml`'s version
      changes, creates the tag `v<version>`, then runs the Release and ISO
      jobs (as one workflow, since tags made with GITHUB_TOKEN don't start
      other workflows). Merging the release PR becomes the only step;
      docs/RELEASING.md updated to match.
- [ ] **Compact release notes** (the maintainer, December 13: 0.1 alpha's
      notes were the whole CHANGELOG section and far too long). Each
      release's CHANGELOG section starts with a short part (intro, how to
      get it, highlights, known issues) and the release workflow puts only
      that on the release page, with every change underneath in a
      collapsed "All changes" section (`<details><summary>`), plus a link
      to CHANGELOG.md.

- [x] **`[desktop] wayland = true` turns on the `wayland` USE flag for
- [x] **`bunny update` keeps going when one package fails** (0.2, issue
      #321; NixOS's top complaint): `emerge --keep-going=y`, then "⚠ Updated,
      except N packages" and which were held back and why. (merged December 15;
      December 14.) Still to do: the same for `bunny switch`, if wanted.

- [ ] **`[desktop] wayland = true` turns on the `wayland` USE flag for
      every package** (serious; December 13, the G16 with Hyprland: kitty
      failed with "The DISPLAY environment variable is missing", then, built
      with `wayland`, with "EGL: Failed to initialize", because Mesa was
      built without it too). Bunny's minimal profile leaves `wayland` off,
      so every Wayland app fails until the user finds `[build] use =
      ["wayland"]`. Needs a design for global USE that bunny adds on top of
      the user's own (package.use `*/*` lines aren't read back or imported
      today; make.conf's USE is "the whole list"). The plan says how many
      packages rebuild. Then check the other flags a desktop needs (`X`
      for XWayland, `pipewire`, `dbus`, `vulkan`).
      (PR open, December 14: `wayland` added on top of the user's own
      flags, `USE="${USE} wayland"` when `[build] use` isn't set; see
      DESIGN.md "Desktop". Still to do: the other flags.)

**After alpha: a two-week cycle** (decided December 9, 2026, like the
Linux kernel's merge window). Until alpha, PRs are tested and merged as they
come. From 0.1 on:
- **Week 1, the merge window:** the PRs waiting since the last cycle are
  tested in the VM and merged, in one session or a few.
- **Week 2, fixes only:** `main` runs on the laptop and in the VMs; only
  fixes are merged. The daily task picks only fixes from the roadmap and
  the reports this week. **Guide review:** one Guide section is read in
  full, in rotation (Start here → Desktops → Everyday tasks → Going
  further), fixed where it's wrong or stale, its pages' "Last checked"
  line updated; and the test machine runs a fresh VM install using the
  install page's own commands (decided December 15).
- **End of week 2: a small release with only fixes** (the maintainer,
  December 30: testers get a fix within days): version tag, release notes, a
  new live USB image. How: `docs/RELEASING.md`, "A small release after every
  fixes week". New features come in the big releases, when they're ready.
- A serious bug (security, data loss, a system that doesn't start or
  install) is merged right away, with a hotfix release (Bunny Linux 0.1 → 0.1.1, bunny 0.2.0 →
  0.2.1; see `docs/RELEASING.md`, "Two version numbers").

Change at alpha: the "two open PRs" rule in `CLAUDE.md` (the daily task
needs room for about two weeks of PRs, so stop at about ten instead), PRs
kept independent so they merge in any order (rebased by Claude before the
merge session), the daily task's instructions, and `docs/RELEASING.md`.
- [~] `CLAUDE.md`: "ten or more" open PRs, and the two-week cycle in "Daily
      work sessions" (December 14, with the trust docs; PR open). The
      scheduled daily task's own prompt is the maintainer's to change.
      `docs/RELEASING.md` already mentions the cycle.
- [~] **Docs that help people trust the project** (the maintainer, December
      13): "Tested on" in the Guide (every machine and what works there),
      `docs/ROOT-PATHS.md` (every place bunny changes a system as root, its
      safety net, and what a reviewer should read first), and
      `GOVERNANCE.md` (who decides, a second person for each key: planned,
      looking for people). (PR open.)

**Before alpha (moved December 6, 2026; first decided November 23 for
right after alpha): `make.conf` in `bunny.toml`.** Global USE flags, CFLAGS/CXXFLAGS, MAKEOPTS and the like are
where most Gentoo tuning happens, and today they're the biggest thing outside
the single file: edited by hand, not shown in `bunny plan`, not undone.
Design it as "your layer" from docs/DESIGN.md (Baseline, then your USE and
CFLAGS): bunny writes `make.conf` from the config, shows changes in the
plan, backs it up, and undo restores it. Warn when a change rebuilds a lot
(new CFLAGS or global USE means recompiling), and say that changing CFLAGS
means no more prebuilt packages for what it affects. (Checked for part 1:
Portage does neither for CFLAGS. It doesn't rebuild for them and still takes
prebuilt packages, so the plan says that instead. It's true of global USE.)

**After alpha, to investigate (decided December 6, 2026): atomic
switches.** Today a switch changes the running system in place, with a btrfs
snapshot to go back to; a switch that stops halfway leaves a half-changed
system until it's undone. NixOS builds the new system to the side and flips to
it. On btrfs the known way (openSUSE's transactional updates) is: make a new
snapshot, install into it (emerge with `--root` or in a chroot) while the
running system stays untouched, then start into it at the next restart; if
anything fails, the running system was never touched. Questions to answer
first: services and config that must change *now* (a new user, a firewall
rule), how the lock file and the plan read the new snapshot, `/boot` on its
own partition (the startup image and kernel for the new snapshot), the time
and space of a full second copy, and whether it's the default or an option
(`bunny switch --next-boot`). A design note in DESIGN.md before any code.

**Learning to customize, without examples that go stale (decided November
23, 2026).** Teach people to read Gentoo's own information instead of
copying flags that change:

- [x] **Guide page: "Finding and using USE flags"** (Everyday tasks). How to
      read a package's flags on packages.gentoo.org and the Gentoo wiki,
      what `+`/`-` and defaults mean, and how to write what you found in
      `bunny.toml`; then `bunny plan` to see the effect. Use Firefox as the
      worked example, but teach the method, not a fixed list of flags.
- [x] **Starter `bunny.toml`: a few commented-out examples** showing how
      each thing is written (a package with USE flags, a testing keyword, a
      service), each pointing to its Guide page. Only stable, structural
      examples; a test uncomments them and runs `bunny check`.
- [ ] **After alpha: `bunny check` reads Gentoo's own flag list** (Portage's
      metadata on this computer) and warns about a flag a package doesn't
      have ("firefox has no USE flag `pgoo`; did you mean `pgo`?"), plus a
      way to list a package's flags with Gentoo's descriptions. Then a
      renamed or removed flag is caught on your own system, with nothing
      for Bunny Linux to keep up to date by hand.

**Flatpak in `bunny.toml` (brainstorm, November 23, 2026; no rush, after
`make.conf`).** NixOS's `services.flatpak.enable` only installs Flatpak; apps
are declared with community modules (nix-flatpak), which are deliberately
"convergent": they manage the apps you list and don't claim to describe
everything. Bunny's likely shape, to be designed properly first:

- A `[flatpak]` section: `enable`, `remotes` (Flathub by default) and
  `packages = [...]`; `bunny plan` shows Flatpak installs and removals next
  to Portage ones, and `bunny switch` applies them.
- Convergent by default: bunny only installs or removes the apps *it* lists
  and never touches ones you installed by hand (an opt-in
  `remove_unmanaged` later, like nix-flatpak's).
- System-wide installs first (bunny runs as root); per-user later.
- Open questions: does undo rewind Flatpak apps (is `/var/lib/flatpak` in
  the snapshots, or on its own subvolume)? Should `bunny.lock` record
  Flatpak commits, or are they honestly "latest from Flathub"? Update
  schedule on OpenRC (cron or a bunny service; NixOS uses systemd timers).
  Flatpak's dependencies (dbus, xdg-desktop-portal, elogind) and how
  `[desktop]` covers them.
- **Answered December 15** (the maintainer: "look into what we should do for
  Flatpak … I trust your judgement"); the design is in DESIGN.md, "Flatpak
  in bunny.toml". Ready to build, in this order, one PR each:
  - [~] `[flatpak] apps` / `remotes`: parsed and checked (`bunny check`:
        an app ID looks like `org.videolan.VLC`), shown in `bunny plan`,
        installed and removed (asking) by `bunny switch`, system-wide.
  - [ ] `bunny update` updates them after Portage; `bunny.lock` records
        each app's commit; `bunny status`/`diff` show drift.
  - [ ] `bunny import` writes the system's Flatpak apps into `[flatpak]`;
        `bunny add --flatpak <id>` (and `remove`). (`add --flatpak` comes
        with the outside-the-config item below; `import` and `remove`
        are left.)
  - [ ] The plan warns when no portal backend is installed (file pickers
        and screen sharing need one); Guide page updates (#328's recipe 2).
  - [~] **Apps installed outside the config** (December 15; DESIGN.md
        "Flatpak in bunny.toml"): `bunny status` lists them with where they
        came from, offers to adopt a developer's own repository into
        `remotes` and `apps`, and says plainly that an app installed from a
        bundle file won't update or come back on a reinstall; `bunny
        import` puts bundle apps in a comment. Guide: a "Flatpaks from a
        developer's website" section with an "If you see this" box. Tested
        with a local bundle built by `flatpak build-bundle` in the VM.
        First part (December 17, `daily/flatpak-outside-config`): the
        `bunny status` line with each app's origin, `bunny add --flatpak`
        as the one "keep it" command for Flathub apps, the Guide section.
        Left: adopting a maker's repository (needs a remote per app, and
        the `.flatpakrepo` address, which Flatpak doesn't keep), and the
        `bunny import` comment.
- Fits docs/DESIGN.md's order for apps (Gentoo packages first, Flatpak for
  large GUI apps such as Steam).

**From an outside review (November 23, 2026), worth keeping in mind:**

- [~] **The lock records versions, not build settings.** `bunny.lock` has
      each repository's snapshot and each package's version; USE flags live
      in bunny.toml, but Gentoo's profile defaults, `make.conf` and CPU or
      video-card flags don't appear anywhere a second machine can compare.
      After `[hardware]` and `make.conf` are in bunny.toml, have `bunny lock`
      also record each package's effective USE flags (from
      `/var/db/pkg/*/USE`) so `bunny plan` can say "same versions, different
      build options" instead of calling two machines the same.
      (`daily/lock-use-flags`: the USE flags, shown by `diff`, `plan` and
      `status`. Compiler options aren't in it.)
- [ ] **Say plainly what's not part of "the same system":** user data,
      secrets and keys are a third layer (after bunny.toml and the host
      file), backed up and restored separately, never put in the config. A
      Guide page on moving to a new computer: copy the config, install,
      restore `/home` from a backup.
  - [~] **Guide: "What bunny promises (and what it doesn't)"** (December
        14, for outside reviewers): what the lock pins and doesn't, what a
        generation holds, that a switch isn't atomic, and recovery steps for
        a stopped switch, Ctrl+C, a power cut and a system that won't start.
        (PR open.)
- [ ] **Publish the reproducibility test**: one config installed twice
      (two VMs), `bunny plan` on each says they match, then an update and a
      rollback on both. The home test machine's nightly job can run it.

### Done so far

- [x] `bunny import`: write a `bunny.toml` from the current system (world set,
      services, package.use incl. versioned and USE_EXPAND lines)
- [x] `bunny check`: plain-English config mistakes (incl. the TOML section trap)
- [x] `bunny plan`: packages, USE flags in effect, services, leftover services
- [x] `bunny switch`: snapshot, backups, package.use takeover, world, emerge,
      depclean (always asks), enable + start services, doas self-elevation
- [x] `bunny generations` / `rollback list`: numbered, with notes and a
      "running now" marker
- [x] `bunny rollback`: swap to a snapshot (undoable), carries nested
      subvolumes like `/srv`
- [x] `bunny clean`: remove old generations and leftovers safely
- [x] `bunny lock`: exact installed versions and package-tree snapshot in
      `bunny.lock`; `bunny plan` shows drift from it
- [x] Version pins: `bunny switch` keeps to the lock and updates it;
      `bunny update` syncs, updates everything and relocks
- [x] `bunny explain`: emerge messages in plain English with a fix; risky
      live/`**` versions flagged
- [x] Automatic explanations: `switch`/`update` explain emerge failures
      themselves, turn its notices into tips, and catch misspelled package
      names before changing anything
- [x] `bunny search` / `add` / `remove`: search names and descriptions,
      short names and typo suggestions, config edits that keep comments
- [x] Boot-menu undo can't walk further back: the entry is removed after
      any rollback, and picking it twice does nothing
- [x] VM tools: `tools/bunny-vm.sh` (UEFI, Secure Boot, TPM, snapshots) and
      `tools/vm-install-gentoo.sh` (the Bunny Linux disk layout)

## Version 1 — still to do

Order agreed with the maintainer: search/add/remove, then the rest of the
list, with the CI check along the way. (The Guide was moved up and is done;
feature PRs now update it as they go.)

- [x] **Lockfile, part 1:** `bunny lock` writes `bunny.lock` next to the
      config: the `::gentoo` snapshot (git commit or timestamp) and the exact
      installed version of every package (from `/var/db/pkg`). `bunny plan`
      shows packages whose installed version differs from the lock. Tests on
      fake roots. **(VM)**
- [x] **Lockfile, part 2:** `bunny update` syncs the tree, runs the switch, and
      rewrites the lock. `bunny switch` refuses to silently drift from the lock
      (explains what changed). **(VM)**
- [x] **Error translation, part 1:** recognise emerge's "USE changes are
      necessary", masked/keyworded package, slot conflict, blocker and fetch
      failure messages and explain each in plain English with the fix. Use real
      outputs as test fixtures (see `tests/fixtures/` once created). Live
      `9999` / `**` suggestions must be flagged as risky, never auto-applied.
- [x] **Error translation, part 2:** run emerge so bunny sees its output
      (while still showing it live), and explain failures automatically at the
      end of `switch` / `update` instead of asking the user to paste them. **(VM)**
- [x] **`bunny search`, `bunny add`, `bunny remove`:** the everyday commands.
      `search` finds packages fast (by name and description, from a local
      index of the package tree) and shows plain-English descriptions.
      `add <name>` and `remove <name>` edit `bunny.toml` for you (keeping your
      comments and layout, via `toml_edit`), accept short names when they're
      unambiguous (`firefox` → `www-client/firefox`), show the plan, and run
      the switch. "Installing" stays declarative: it's always "add to the
      config, then switch". **(VM)**
- [x] **`bunny status`:** one screen saying whether everything is in order:
      config applied (packages or flags added outside bunny show up here),
      services enabled by hand, versions vs the lock, the last change,
      undo available, and when the package tree was last synced. Read-only.
- [x] **`bunny diff`:** the config and the system side by side: packages,
      USE flags (only the flags that differ, in words), services and
      versions, each marked "config only" or "system only", with both ways
      to fix it (`bunny switch`, or config edits + `bunny lock`). Exits 1 when
      they differ.
- [x] **Quieter emerge output:** a dry run first, shown as a short list
      (with dependencies marked), one progress line while installing, the
      full output in `/var/log/bunny/`, package messages summarised at the
      end, and the same for removals. `--verbose` shows everything. Also:
      sudo without a mail server, no sudo lecture. **(VM)**
- [x] **`[security]` section:** `privilege` ("sudo" by default, or "doas"),
      `persist`, `admins`. Installs the tool, writes and checks
      `/etc/sudoers.d/bunny` or `/etc/doas.conf`, adds admins to `wheel`, never
      locks you out. bunny's own messages use whichever tool you have. **(VM)**
- [x] **GRUB "Undo last switch" entry:** `[boot] undo_entry = true` adds a
      dracut step (the same swap as `bunny rollback`, before mounting) and,
      after each switch, a GRUB entry that boots the generation's own kernel
      with `bunny.rollback=<generation>`. **(VM)**
- [x] **The Bunny Linux Guide, part 1:** an mdBook site in `docs/guide/`,
      published to GitHub Pages by a GitHub Actions workflow. Two tracks:
      "Start here" (dummy-proof, task-based: what Bunny Linux is, first steps,
      install/remove a program, update, undo a mistake, what the lock is) and
      "Going further" (full `bunny.toml` reference, pins, generations, how bunny
      drives Portage). Plus a glossary of Gentoo/NixOS terms. Written for an
      experienced Linux user who has never used NixOS.
- [x] **Undo restores the config too:** a generation is saved after `bunny
      add`/`remove` (or your own edit) has already changed `bunny.toml`, so
      after an undo (`bunny rollback` or the boot menu) the config still lists
      the change. Save the config from *before* the change with each
      generation (next to its note in `/.snapshots`), and put it back on
      rollback, so `bunny status` is ✓ right after an undo. Update the guide's
      "Your config file after a rollback". **(VM)**

## Code cleanup and review (before the ISO)

Agreed with the maintainer: make the code easy for other people to read and
review before the installer adds a lot more of it.

- [x] **Split the big files:** `apply.rs` (about 1,800 lines) into smaller
      modules (the switch steps, quiet install and removal, package.use
      takeover, admin rights), and the command handlers out of `main.rs`
      into their own modules. Long functions (`switch`, `install_quietly`)
      broken into named steps. No change in behaviour; all tests still pass.
- [x] **`CONTRIBUTING.md`:** a code map for human contributors: where to
      start, what each module does, how a `bunny switch` flows through the
      files, how to run the tests and the VM, and the rules from
      `CLAUDE.md` that apply to everyone. Comments on each Portage call in
      `bunny-portage.py` explaining what it asks Portage and why.
- [x] **Independent review:** (done; #47's fixes passed the VM test November 24) a separate agent that hasn't seen the code
      being written reads the whole repo (Rust, the Portage helper and the
      shell scripts, especially the ones that touch disks) and files each
      finding as an issue. Real bugs get fixed before the ISO work.

## A first ISO (next)

Agreed with the maintainer: a plain, working ISO before the graphical
installer, so Bunny Linux can be installed from scratch and learned the way a
new user would. It boots to a terminal and installs a **minimal** system: the
Bunny Linux disk layout, encryption, OpenRC, a kernel, networking, one user,
sudo and bunny. No desktop: adding one with bunny is the first thing a new
user learns. Packages come from Gentoo's binary host, one by one (the
prebuilt Baseline image comes with phase 6). Not styled yet.

- [x] **`bunny install`, part 1 (guided):** turn `tools/vm-install-gentoo.sh`
      into a real installer for any disk: lists the disks, asks which one,
      shows exactly what will be erased and asks to type the disk's name.
      Standard layout, LUKS2 encryption on by default. Options for the common
      changes: `--no-encrypt`, partition sizes, a swapfile for hibernation,
      `/home` on a second disk. Refuses to touch a disk that's mounted or in
      use. **(VM)**
- [x] **`bunny install`, part 2 (the config):** writes a starter
      `bunny.toml` from your answers (user name, password, time zone,
      keyboard, host name), with comments pointing to the Guide. Disk details
      (partition IDs, encryption) go in a separate host file,
      `hosts/<host name>.toml`, so the main config works on any machine.
      `--edit` stops so you can edit the config before installing;
      `--config <file>` installs from your own (written by hand or from a git
      repo). Then runs the first `bunny switch` and `bunny lock` inside the
      new system and turns on boot-menu undo. **(VM)**
- [x] **`bunny install`, part 3 (manual partitioning):** (merged with the chain; the `--mounted` VM test from #51 is still to do) `bunny install
      --mounted /mnt` for people who partition and mount everything
      themselves. bunny doesn't touch the disks: it reads what's mounted,
      writes the host file from it, and explains anything that limits it
      (ext4: no undo; btrfs without subvolumes: offers to add them). Allowed
      and checked, but not every layout is tested. **(VM)**
- [x] **The live USB image:** a script that builds a small bootable image
      (UEFI, GRUB) with bunny, `bunny install` and the tools it needs. It
      boots to a terminal welcome: what this is, `bunny install` to start,
      the Guide's URL, and how to get online (Ethernet works by itself;
      Wi-Fi with `iwctl`). **(VM)**
- [x] **ISO in CI:** a GitHub Actions workflow builds the ISO on a tag (and
      by hand), with SHA256 sums, attached to the GitHub Release.
      `tools/bunny-vm.sh` can boot it (`ISO=…`).
- [x] **Guide: "Install Bunny Linux":** writing the USB, booting it,
      `bunny install` step by step, first boot, and "what to do first" (add a
      desktop, set up your config in git). Plus a page on turning on
      developer mode during the dry run.
- [x] **Dry run** (the maintainer, November 2026; notes below): install from the ISO in the VM, then use
      it for a day or two following only the Guide, with developer mode on
      and notes on anything confusing. Each confusing spot becomes a Guide or
      bunny fix below.

### Fixes from the dry run

(Filled in from the maintainer's notes and developer-mode reports.)

- [x] **Bug: the time zone from `bunny install` isn't set.** After the
      install, `/etc/timezone` is missing and `/etc/localtime` still points
      to `zoneinfo/Factory` (from the stage3), so `date` shows `-00`.
      `inside.sh` writes `/etc/timezone` and runs `emerge --config
      sys-libs/timezone-data`, which no longer sets the zone on current
      Gentoo. Fix: make the link the way Gentoo's handbook now says for
      OpenRC (`ln -sf ../usr/share/zoneinfo/<zone> /etc/localtime`), and
      check it with a test.
- [x] **Bug: `bunny status` shows ⚠ right after installing.** "Also starting
      at boot, not in your config: local, netmount". Those two are in the
      stage3's default runlevel, and the starter config doesn't list them.
      Fix: list them in the starter config, or have bunny treat OpenRC's own
      default services as part of the base system.
- [x] **`bunny repo add`, `list`, `remove`** (asked December 13, 2026):
      add a repository you name yourself (checked against Gentoo's list,
      with who runs it and a trust note), see them, take one out (with a
      warning about packages installed from it). bunny still never adds one
      on its own guess. Afterwards: lead the Hyprland and Mango pages with
      `bunny repo add`.
- [x] **Bug: `bunny report` swaps every "bunny" when your user name is
      `bunny`.** The report read `/etc/you/you.toml`, `you update`, `you
      rollback list`. Replace the user name only where it's a user name
      (`/home/<name>`, `<name>@`, a login line), never inside bunny's own
      name, paths and commands. Add a test with the user name `bunny`.
- [x] **"(rebuild)" with no reason.** `bunny add dev-util/github-cli` also
      reinstalled curl, gettext, iputils, libb2 and portage-utils, shown as
      "(rebuild)". Say why (a USE flag changed, a library they use changed).
- [x] **26 unread Gentoo announcements on a fresh install.** They're all
      older than the system. `bunny install` should mark them read
      (`eselect news read --quiet all`), so only new ones are mentioned.
- [x] **Guide, What to do first: the git steps don't work as written.**
      `git init` makes a `master` branch (the page later pushes `main`), and
      the commit fails with "Author identity unknown" because root has no
      git name or email. Then `sudo git push` would fail too: the GitHub
      sign-in belongs to your user, not root. Fix the page (`git init -b
      main`, set a name and email for the repository, sign root in with
      `sudo gh auth login` + `sudo gh auth setup-git`), or better:
- [x] **Idea: `bunny install` makes `/etc/bunny` a git repository** itself
      (branch `main`, a first commit "As installed", identity from the
      install's answers), and a later `bunny git`/`bunny publish` connects it
      to GitHub with your own sign-in. Then the Guide's git section is one
      command.
- [x] **Guide, What to do first: Hyprland isn't in Gentoo's tree any more** (#56, now Mango).
      It was masked in February 2026 and removed in March; it now lives in
      the community `hyproverlay` repository (testing versions only). The
      page's `bunny add gui-wm/hyprland` fails with "There's no package
      called". Change the example to a desktop in Gentoo's tree, and say how
      to get Hyprland once repositories are in `bunny.toml` (below).
- [x] **Repositories (overlays) in `bunny.toml`** (#56). Maintainer's idea: when a
      package isn't found, say which overlay has it. Plan: a `repositories`
      list in `bunny.toml` (enabled with eselect repository, synced, and
      pinned in `bunny.lock` like `::gentoo`), so overlays are part of the
      one file instead of a step done by hand. When `bunny add` can't find a
      package, it checks a short list of known overlays and Gentoo's
      registered ones, and offers to add the repository, with a plain
      warning that Gentoo doesn't check community overlays. Testing-only
      packages need `[pkg] keywords` too (not in `bunny.toml` yet).
- [x] **Mango (any Wayland desktop) says "XDG_RUNTIME_DIR must be set".**
      (`[desktop] wayland = true`, PR open)
      The install uses Gentoo's base profile, where logins don't go through
      elogind (`sys-auth/pambase` without `USE=elogind`), so no
      `/run/user/<id>` is made. Fix in the Guide now (add
      `[pkg."sys-auth/pambase"] use = ["elogind"]`, the elogind service, log
      in again), and have the future `[desktop]` section do it. Next layer,
      same cause: "libseat: No backend was able to open a seat", because
      libseat is built without elogind (`[pkg."sys-auth/seatd"] use =
      ["elogind"]`). The fix should turn elogind on everywhere a desktop
      needs it at once (likely a desktop profile, or a set of USE flags).
- [x] **A switch that failed early leaves a generation behind.** The
      switch that stopped at Gentoo's list (before changing anything) kept
      its snapshot, so `bunny generations` shows #6 and #7 with the same
      description, and #6 is a copy of the system before nothing happened.
      Delete the snapshot when a switch fails before changing anything (a
      cancelled one already does), or mark it "(stopped early)".
- [x] **Idea: Bunny Linux's own name and logo (fastfetch and friends).** (bunny-overlay #3 and this repo's PR; placeholder logo)
      Tools like fastfetch read `/etc/os-release` to know which system they're
      on, and Gentoo's says Gentoo, so they show Gentoo's logo. Plan: a small
      `bunny-release` package in `::bunny` with Bunny Linux's os-release
      (`NAME="Bunny Linux"`, `ID=bunny`, `ID_LIKE=gentoo`) and a logo file,
      plus a system-wide fastfetch setting that uses it; later, offer the
      logo to fastfetch itself. It replaces a file from Gentoo's baselayout,
      so it's the first entry in OVERRIDES.md. Needs the logo (design work).
      **The real logo arrived (December 19):** `branding/logo` (full
      illustration, solid and outline icons, with and without whiskers).
      Still to do: swap it in for the placeholder (fastfetch, the boot
      screen, the installer, the site).
- [x] **Downloading a repository prints emaint's raw output** (git clone
      lines, "Performing Global Updates", every `profiles/updates` file,
      "Action: sync … returned code = 0"). Show one line per repository
      ("Downloading guru… ✓ 17.5 MB") and keep the rest in the log, like
      emerge's output.
- [x] **The repository trust warning counts as a problem in developer
      mode.** Its ⚠ made `report = "auto"` send a report for a switch that
      worked. Use a symbol that isn't a problem marker (or skip plan
      warnings when deciding to auto-report).
- [x] **Guide, Helping test: sign in to GitHub before turning on
      `report = "auto"`.** Otherwise the first ⚠ (like the one above) prints
      "Couldn't send a report (the GitHub CLI isn't installed)". Swap steps 1
      and 2. Also say that without a desktop, `gh auth login` warns it can't
      copy the code or open a browser, which is expected: open
      github.com/login/device on another device and type the code.
- [x] **Live USB welcome says "Not online yet" when it is online.** The
      welcome checks once, 3 seconds after login, by pinging
      `distfiles.gentoo.org` (needs DNS too). In the VM, `ping 1.1.1.1`
      worked right after. Likely the network or DNS wasn't up yet at that
      moment. Fix: wait up to ~15 s ("Checking the connection…"), check the
      address and DNS separately (so "online, but names don't work" is its
      own message), and say "type welcome to check again".
- [x] **The live USB console can't draw ✓ or ✗** (they show as `v` and
      `x`, e.g. "v Dry run finished"). Check which symbols the console font
      has (✓ ✗ ⚠ ·) and load a font that has them on the USB (or fall back
      to plain text when the terminal is the Linux console).
- [x] **"Welcome to your new account!"** appears above the welcome on the
      live USB, which is confusing there (it isn't a new account). Find what
      prints it at the first login and turn it off on the USB.
- [x] **`bunny install --dry-run` is a wall of commands.** Every
      `(would run)` line is shown, and long ones wrap. Decided with the
      maintainer: by default, the steps in plain words (each step's name and
      what it does); the exact commands only with `--dry-run --verbose`.
- [x] **A clean boot menu, soon (not waiting for phase 9).** The maintainer
      found the menu overwhelming: the Gentoo logo behind it, "Bunny Linux
      GNU/Linux", and every firmware entry (UiApp, DVD-ROM, PXE and HTTP
      boot, a second "Bunny Linux (EFI BootNext)"), with the Undo entry last
      under all of them, so it's easy to miss before the countdown. Agreed
      design (mockup shown in the dry run):
      - **Main page:** Bunny Linux · Undo the last change ("back to before
        7:59 PM") · Earlier versions ("11 saved") · Advanced options ·
        Firmware settings. Nothing else; no Gentoo theme (plain dark until
        the real look).
      - **Earlier versions** (a GRUB submenu that bunny writes): the newest
        ~10 generations, newest first, in local time with the generation's
        summary ("Today, 7:03 PM · Mango from GURU", "As installed").
      - **One version** (a submenu): what that change did, one line each
        (`+ mangowm 0.18.6`, `~ pambase: now uses elogind`), then "Go back
        to this version" (the existing boot-menu rollback) and later "Just
        look around" (start that copy read-only, nothing kept; new work).
      - Named "Earlier versions", not "backups": they don't include your
        files in /home.
      - GRUB can't show plain text lines, so the change lines are entries
        that do nothing when picked. Hidden menu (Esc to show) and the
        real theme stay in phase 9.
- [x] **The Undo entry's kernel line has `rootflags=subvol=@` twice**
      (once from GRUB's settings, once added by bunny). Harmless; add it
      only when it isn't already there.
- [x] **The Undo entry's time is in UTC** ("back to 2026-11-18 21:46:15 UTC")
      even though the install asked for a time zone. Show local time, and for
      the first generation say "as installed".
- [x] **`tools/bunny-vm.sh ssh` warns "REMOTE HOST IDENTIFICATION HAS
      CHANGED" for a new VM.** Every named VM (`VM=laptop`, `VM=fresh`, …)
      uses port 2223, so SSH remembers the last VM's key and refuses the new
      one. Fix: keep each VM's key in its own known_hosts file
      (`$VM_DIR/known_hosts`), or give each VM its own port.
- [x] **Developer mode can't record `bunny install`.** It's set in
      `bunny.toml`, and the live USB has none, so the install itself (the
      part being tested most) isn't recorded. Idea: preview ISOs record by
      default, and the recording is copied into the new system so
      `bunny report` sends it after the first start.

### Fixes from the Friday test

(Found while testing the dry-run fixes together, on the `test/friday` branch.)

- [x] **The boot menu's leftover clutter** (the rest of "A clean boot menu"):
      the Gentoo theme (`GRUB_THEME=…/gentoo_glass` in `/etc/default/grub`),
      "Bunny Linux GNU/Linux" (GRUB's `10_linux` always adds " GNU/Linux";
      bunny writes the main entry itself instead), and every
      "(EFI BootNext)" entry (`/etc/grub.d/31_efi_bootnext`; turn it off,
      keep "UEFI Firmware Settings").
- [x] **`git log` in /etc/bunny fails as your user** ("detected dubious
      ownership"): `/etc/bunny` belongs to root. `bunny install` (and
      `bunny publish`) add `/etc/bunny` to git's system-wide
      `safe.directory`.
- [x] **Install asks about encryption and swap** (#95) (/home on a second disk:
      on hold, decided Saturday; `--home-disk` still works) (agreed with the
      maintainer): a few questions after the disk, each with a recommended
      answer and one line of why: encrypt? [Y/n], swap (Enter for none, a
      size, or "hibernate"; encrypted with the disk), and /home on a second
      disk when there is one. Enter through everything = today's install.
      No partition sizes, mount points or filesystem menus (btrfs is needed
      for undo, said in one line). At the end, print the same choices as
      options (`bunny install --no-encrypt --swap 8G`) to repeat it. Full
      control stays `--mounted` (the Guide's "Installing by hand").
- [x] **Short passwords: warn, don't refuse.** Under 8 characters, say it's
      easy to guess and suggest a longer one, then carry on.
- [x] **`bunny install --dry-run` asks for a password** although nothing is
      encrypted on a dry run. Skip it.
- [x] **`bunny plan` without sudo says the undo entry can't be set up**
      (it can't read `/boot`). Say "run with sudo to check the boot menu"
      instead of guessing.
- [x] **`bunny plan <copy>` silently drops the host file.** (#102) A copy of
      `bunny.toml` elsewhere has no `hosts/` next to it, so this computer's
      packages (GRUB, the kernel…) show as "would be removed". Use this
      computer's host file, or say clearly that it isn't included.
- [x] **Developer mode reports your own mistakes.** Pressing Ctrl+C at
      sudo's password and a package name that doesn't exist each sent a
      report. Only bunny's own problems should.
- [x] **`bunny remove` asks twice** (#101) ("Apply these changes?" then "Remove
      them?"). One question for a plain remove.
- [x] **`bunny status` shows times in UTC** (#100); the boot menu now uses local
      time. Use local time everywhere (and "as installed" for the first).
- [x] **"before − tree" in Earlier versions reads oddly.** (#104) Find clearer
      wording for "the version before this change".
- [x] **The install's recording says "0 s"** (#105), and the first
      `bunny report --dry-run` seemed to hang (Ctrl+C) before working the
      second time.
- [x] **Two test VMs can't run at once** (#107): both use port 2223. Give each
      named VM its own port (with its own known_hosts).

### Fixes from the Saturday test

(Found while testing #78–#93 together on `test/saturday`, issue #91.)

- [x] **The live USB's normal entry shows OpenRC's start-up lines** (#106)
      ("Starting dbus … [ ok ]"). Only "show start-up messages" should.
- [x] **⚠ shows as `!` on the console.** The new console font has ✓ and ✗
      but not ⚠: add the glyph, or use a mark the font has.
- [x] **`bunny install` prints raw tool output** (#108): wipefs (in red),
      mkfs.fat, btrfs's whole table. One quiet line per step, like the
      emerge part, with the full output in the log.
- [x] **The first switch on a fresh install rebuilds packages** (#109) (curl,
      gettext, iputils, libb2, portage-utils) for USE changes. Find why the
      starter config and Gentoo's prebuilt packages disagree, so a fresh
      install rebuilds nothing.
- [x] **Existing systems don't get the console font** (#103); only `bunny install`
      sets it. A switch should set it up too.
- [x] **Reports under `sudo bunny` use root's GitHub sign-in** (#99) ("gh isn't
      signed in"). Use the sign-in of whoever ran sudo or doas, like
      `bunny publish` does.

### Fixes from the terminal install test (November 23)
- [x] **SSH from kitty (and other new terminals) gets "cannot initialize
      terminal type xterm-kitty"** on a Bunny system: nano and other
      full-screen programs refuse to start. Add the terminfo of common
      terminals to the base system (`x11-terms/kitty-terminfo`, and check
      foot, alacritty and wezterm), so SSHing in from any of them just works.
- [x] **"Use the terminal instead" leaves a terminal you can't type in** (#185; checked on the G16 from the USB, November 30)
      (real hardware, November 23, and again on an Asus laptop; picking the
      terminal entry in the boot menu works). The graphical installer takes over the console in
      graphics mode and exits with `std::process::exit` without giving it
      back. Restore the console when it leaves (the VT's text mode and
      keyboard mode, e.g. let Slint shut down cleanly instead of exiting
      the process, and reset with `kbd_mode`/`setfont` in
      tools/iso/bash_profile as a fallback). Workaround until then: Ctrl+Alt+F2.
- [x] **Pulling the USB stick out says nothing.** The live system just stops
      working. Notice the live image disappearing (dracut's live device, or
      a read error) and show "The USB stick was removed. Put it back and
      restart the computer." in the installer and on the console; during an
      install, say the install stopped and nothing was finished.
- [x] **The graphical installer's "Install Bunny Linux" button is hard to
      read on real hardware** (faint text on the white button, an Intel UHD
      620 laptop screen). Check the button's text colour and contrast; it
      looked fine in the VM.
- [x] **`bunny wifi`: join Wi-Fi without remembering iwctl** (asked for by
      the maintainer). On the live USB and on installed systems: finds the
      Wi-Fi device itself, scans, lists networks by signal strength with
      numbers ("1. Home-5G ▂▄▆█ secured"), asks "Which one? [1]", asks the
      password without showing it, connects, and says "✓ Connected to
      Home-5G." in plain words (or why not: wrong password, out of range).
      `bunny wifi` with no Wi-Fi device says so. iwd remembers the network.
      On an installed system, if `iwd` isn't in the config's services it
      offers to add it (shown like a plan, applied with a switch), so it
      reconnects after a restart. The live USB's welcome says "Not online?
      Plug in a cable, or run `bunny wifi`." instead of the iwctl lines,
      and the Guide's install page uses it too. Later: the graphical
      installer can use the same code for its Wi-Fi screen.
- [x] **`lspci` isn't on the live USB** ("command not found"). Add
      `sys-apps/pciutils` and `sys-apps/usbutils` (`lsusb`): they're the
      first thing anyone checks hardware with, and small. Make sure the
      image-shrinking step keeps them (and the PCI ID list they read).
- [x] **"There's no disk Bunny Linux can be installed on" could say why.**
      When only USB sticks are found, add the likely causes in plain words:
      the internal disk isn't connected, or the firmware's storage mode is
      RAID / Intel RST (set SATA Operation to AHCI), which hides it from
      Linux on many laptops. (Tested November 23: Ventoy's stick was
      correctly refused as the live system's own disk.)
- [x] **Installing over Wi-Fi leaves the new system offline.** iwd is
      installed but not in the starter config's services (only dhcpcd, for
      a cable), and the Wi-Fi network joined on the live USB isn't carried
      over. When the install ran over Wi-Fi: add `iwd` to the services and
      copy the network iwd saved (`/var/lib/iwd/<name>.psk`, say so in the
      preview) into the new system, so it's online after the restart.
- [x] **Booting the USB from Ventoy**: check the live system starts that
      way (dracut finds its image), and that the installer leaves the
      Ventoy stick out of the disk list like it does a plain USB stick.
      (December 12, on the G16 with Ventoy 1.1.18: the USB's own menu and
      the installer's welcome screen came up fine.)
- [x] **Update Portage first when a new version is available** (the
      maintainer, December 12, high priority, before alpha). Gentoo asks for
      `emerge --oneshot sys-apps/portage` before anything else, because a
      new Portage can fix problems that would break the rest of the update.
      `bunny update` notices this after the sync, says so ("Portage itself
      has an update (A → B)…"), updates it on its own, then plans the rest
      with the new version. Skipped with nothing to say when Portage is
      current or on a test root. Only `update`: `switch`, `add` and
      `remove` don't sync, so Portage doesn't change under them.
      (Done in #288, December 12: tested in the VM, 3.0.82.2-r1 → 3.0.83-r2
      first, then 33 packages; a second update had no Portage step.)
- [x] **Names for the USB images** (the maintainer, December 12: a Ventoy
      stick full of `bunny-linux-live-preview-old.iso` and the like is
      confusing). Releases: `bunny-linux-0.1-alpha-x86_64.iso`; the rolling
      preview: `bunny-linux-preview-2026-12-12-x86_64.iso`, with the same
      date in the live system's `/etc/os-release` (`VERSION="preview
      2026-12-12"`). Keep a fixed link to the newest preview for the Guide.
      (Done in #286, December 12: booted from Ventoy on the G16, the name and
      `/etc/os-release` both say preview 2026-12-12.)
- [~] **Refuse usernames like `sudo`, `doas`, `root` and `wheel`** (found
      December 12, reinstalling the G16: the installer accepted `sudo` as
      the user's name). Both installers refuse names that are also commands
      or system groups, and say why in plain words ("`sudo` is the name of
      a command, so `sudo reboot` would look like it's about your account.
      Pick another name.").
- [x] **A refused `--user` comes too late** (issue #321, 0.1.x): `bunny
      install --user sudo` showed the erase summary and asked for the
      disk's name before refusing the name. The options (`--user`,
      `--hostname`, `--timezone`, `--keymap`, and what `--yes` needs) are
      now checked first, before the disks are listed. (PR open, December
      14.) Typed answers are still asked after the confirmation, and
      re-asked until valid.
- [x] **The graphical installer comes off the USB until it's finished**
      (the maintainer, December 12, after the offline install below: it
      can't join Wi-Fi, and Ctrl+Alt+F2 didn't get out of it). The USB
      starts at the terminal (`bunny wifi`, then `bunny install`); the
      boot menu loses its "(terminal)" twin. The finished installer, with
      Wi-Fi, comes back in 0.2 or later, whenever it's ready (no rush).
- [x] **An offline install erased the disk, then waited forever** (December
      12, the graphical installer on the G16, no Wi-Fi joined): it stopped
      at "Setting the clock". `bunny install` now checks it's online before
      asking anything, and the clock step gives up after a minute.
- [~] **`bunny status` warned about Wi-Fi firmware that had loaded**
      (December 17, the G16, the first real run of the start check): Intel's
      Wi-Fi driver asked for `iwlwifi-bz-b0-fm-c0-c99.ucode`, didn't find
      it, and loaded `…-101.ucode`; status said "a file didn't load" and to
      update. Now a failed file doesn't count when the same device says
      further down that it loaded firmware, and "-c99" and "-101" count as
      one family of files. Same photo: Secure Boot's note ran past the
      window's edge (now wrapped).
- [~] **`bunny status` lines wider than the window** (`daily/status-fits-80`; December 17, found
      by a VM test): some lines still pass 80 columns ("⚠ Updates  package
      list from 31 days ago; there may be security fixes waiting", the
      security line that ends in `glsa-check --dump <number>`, the Flatpak
      "To keep them" line). Don't wrap blindly: a wrapped command can't be
      copied. Each one becomes a sentence that wraps and, where there is
      one, the command on a line of its own (as "Last start" and
      "Repositories" do). Then a test that every status line fits.
- [~] **Choosing download servers (mirrors)** (the maintainer asked,
      December 17). **The Guide page is done** (`daily/guide-mirrors`,
      December 17: "Pick faster download servers (mirrors)", by hand, all
      three kinds, with checks and the way back; the maintainer asked for
      it before the release because Gentoo's Handbook has the step).
      **Still to do, after the release: the `mirrors` setting.** **When
      work on the setting starts, tell the maintainer first** (asked
      December 17: "remind me when we actually start tackling this and
      having it in the .toml"): say so in the session, and put it in the
      first line of the PR's description. When it's built, the Guide page
      becomes "one line in your config" and its by-hand steps move under
      "Going further". As asked on December 17: bunny picks none today. Gentoo's
      defaults are used for all three kinds: the package list (the sync),
      source downloads (`GENTOO_MIRRORS`, unset, so Gentoo's own address
      hands out a nearby mirror) and ready-made packages (the binhost in
      `binrepos.conf`). Someone can still set them by hand (bunny leaves
      the rest of make.conf and repos.conf word for word), but it isn't in
      `bunny.toml`, so it doesn't come to the next computer, and the Guide
      has no page for it. Wanted: `mirrors = ["https://…"]` in the host
      file (it depends on where the computer is), shown in the plan like
      the other make.conf settings; a Guide page, "Pick faster download
      servers", with how to find them (Gentoo's mirror list, and
      `mirrorselect`), what skipping it costs (nothing for most people;
      slow downloads far from a mirror) and how to check; maybe later
      `bunny mirrors`, which times a few and suggests the fastest.
- [ ] **Firefox opens on Bunny's own pages** (the maintainer asked,
      December 17; after the release, with the look): Gentoo's Firefox
      opens on gentoo.org. A policy file (`policies.json` in Firefox's
      `distribution` folder, which `[files]` may already write) can set the
      first page and the home page to the Guide's "Your first five
      minutes" (and nothing else: no changed search engine, no add-ons).
      With `[desktop] name`, or when `www-client/firefox` is in the config;
      one line in the config to turn it off.
- [~] **A preview bunny never updated itself** (December 17, the G16:
      `emerge --oneshot =app-admin/bunny-9999` by hand after every fix,
      because a version without a number never looks newer to Portage).
      `bunny update` now asks the repository for the newest commit and
      rebuilds bunny when yours is older (`live_bunny.rs`). The overlay's
      ebuild should note the commit it built in `/usr/share/bunny/commit`
      (branch `daily/bunny-9999-commit` in bunny-overlay, waiting to be
      merged); until then bunny reads git-r3's `EGIT_VERSION` from the
      saved build, or its own note. Later: `bunny status` says when a
      preview is behind (needs the network, so only after a sync).
- [~] **A preview install got an older bunny than the USB** (December 16,
      the G16 with Limine, compile everything): the USB wrote
      `loader = "limine"`, the system got the 0.2.0 release (from before
      Limine), and every bunny command failed with "unknown field `loader`".
      Serious: bunny is unusable until fixed by hand. Preview installs now
      get bunny compiled from git (`app-admin/bunny-9999`, accepted in the
      host file); a config of your own with `app-admin/bunny-bin` stops
      before the first switch and says what to change. Later: preview
      builds say "0.2.0+preview" in `bunny --version`, so the gap shows.
- [x] **Processor microcode on Intel computers** (December 16: the G16
      crashed with a machine check, "Not all CPUs entered broadcast
      exception handler", when the charger was pulled; it ran its firmware's
      microcode 0x11b because intel-microcode wasn't installed, and then
      wasn't in the startup image). bunny installs it on Intel computers
      (`[hardware] microcode`) and rebuilds startup images older than it.
      Confirmed on the G16, December 17: with microcode 0x122 loaded, the
      charger was pulled and plugged back and it stayed up.
- [x] **The console font doesn't load on the G16** (December 13; fixed by
  #428, confirmed on the G16 December 17: `bunny status` says "every
  system service started" after a restart): the live
      USB shows "setfont: ERROR … Unable to load such font with such kernel
      version" and "consolefont failed to start" at boot, and the installed
      G16 also used the kernel's default font (fastfetch: "VGA default
      kernel font 16x32"), so `bunny wifi`'s bars showed as `#▆#`. Fine in
      the VM. Likely the service runs before the graphics driver's console
      is ready; find out, then load it once that console is up (and on the
      live USB at login too).
- [~] **`bunny wifi`: a shorter list** (December 13: 32 networks in an
      apartment building). Show the 10 strongest, then "Type m for more".
      (PR open, December 13: "Type m for more (32 networks)."; `m` shows
      all of them, and any number works, even one not shown yet.)
- [x] **`bunny wifi`: see the password as you type** (the maintainer,
      December 12: "my only disappointment"). It asks "Show the password
      as you type? [y/N]" first, and after a failed try offers to type it
      again, shown. (Done December 13 in #299, #300 and #301, all tested
      on the G16.)
- [~] **The graphical installer is tiny on sharp screens** (December 12,
      the G16's 16" 2560×1600 panel). It now works out the size from the
      screen's EDID before the window opens, so it never jumps while you
      watch.
- [ ] **The pointer lags on the "Erase and install?" popup** (December 12,
      on the G16). Likely the full-screen see-through dimming layer over
      everything, redrawn by the software renderer at 2560×1600 as the
      pointer moves. Check in the VM at a high resolution, then try an
      opaque backdrop or a smaller dimmed area.
- [~] **Re-run grub-install when GRUB updates** (the maintainer, December
      12, seen in the VM: GRUB's message "Re-run grub-install to update
      installed boot code!"). bunny already rebuilds the boot menu, but the
      boot code on the EFI partition stays old, and old boot code with new
      GRUB files can leave the computer unable to start. When a switch or
      update installs a new `sys-boot/grub`, bunny runs grub-install with
      the same options the install used (both EFI copies), then the menu,
      and says so in plain words. With Secure Boot, the new file is signed
      again. Works with `--root`.
- [~] **Don't sync more than once a day** (the maintainer, December 12).
      Gentoo's mirrors ask for at most one sync a day and can ban for a
      while. `bunny update` checks the tree's last sync
      (`/var/db/repos/gentoo/metadata/timestamp.chk`) and, if it was within
      the last few hours, skips it and says "The package tree was synced
      at 14:52, so bunny uses that." `--sync` syncs anyway.
- [x] **vim on the live USB**, next to nano (the maintainer, December 12;
      split out of "Pick your editor" so it's on the alpha USB). (Done in
      #293: vim 9.2 runs on the USB, booted from Ventoy on the G16.)
- [~] **The USB's boot menu entry "load everything into memory, then the USB
      can be removed" is cut off** on the G16's screen. Shorter: "Bunny
      Linux live USB (run from memory)", with the rest in the Guide.
      (`daily/usb-menu-short`: the new name, the Guide's table of entries,
      `tools/iso/menu-check.sh` in the image build and the ISO workflow,
      which now also starts the run-from-memory entry.)

- [x] **A fresh install compiled `sys-libs/zlib` (1.3.2-r1 → 1.4)** because no
      prebuilt package was available. Find out whether the binhost is behind
      Gentoo's tree, and make a fresh install compile only bunny's own
      packages (`bunny-release`). **Found (November 25):** the binhost was
      behind. Its zlib 1.4 packages were built on November 23 between 09:11
      and 12:21 UTC, the day of the install; with the tree of November 24 and
      bunny's exact settings, the install's world update takes zlib 1.4 (and
      everything else) prebuilt. Nothing in bunny's settings differs from
      the prebuilt one, so no change in bunny; the install reference says
      why it can happen.
- [x] **The "Note: If this change stops the system from starting…" line wraps
      mid-word** at the console's edge ("star ting"). Wrap at word breaks.
- [x] **A smaller live USB** (asked for by the maintainer): it was about
      1.45 GB, near its budget. Measure what takes the space and remove what
      the USB never needs, keeping network and graphics drivers and
      firmware. Now 826 MB; installed from it in the VM on November 23.
- [x] **The live USB's boot line uses a renamed dracut option**: "Kernel
      command line option 'rd.live.overlay.overlayfs' is deprecated, use
      'rd.overlay' instead." Update tools/iso/grub.cfg (every entry) and
      check dracut's docs for the new spelling.
- [x] **Early-boot lines still show on the quiet entries**: `insmod
      /lib/modules/…/asymmetric_keys/pkc…` and a few more, before OpenRC
      starts (so #106's quiet start doesn't cover them). Find what prints
      them (dracut's module loading, the kernel's log level) and quiet them
      on the normal entries only; "show start-up messages" keeps them.
- [x] **`bunny status` on a brand-new install says "Updates: last checked
      18 hours ago"**: it counts from the package list's date, which reads
      oddly on day one. Say something like "package list from 18 hours ago"
      or count from the install.
- [x] **The graphical installer leaves developer mode off**, while the
      terminal install keeps it on ("Keeping the recording of this install").
      Make them behave the same (check how the terminal path decides, and
      what `bunny install --yes` from the graphical installer misses).
- [x] **Switching on the console font prints OpenRC's raw lines** ("service
      consolefont added to runlevel boot", "WARNING: you are stopping a boot
      service", "Caching service dependencies … [ ok ]"). Run rc-update and
      the service quietly and say it in bunny's own words, keeping the
      output in the log.

## Talk to Portage directly (after the dry run and the laptop)

Agreed with the maintainer: version 1 reads emerge's screen text, which breaks
whenever emerge changes its wording. The design always said bunny should ask
Portage for structured answers instead.

- [x] **Developer mode:** `[dev] report` records every command as it looked
      in the terminal; `bunny report` files them as an issue in a private
      repo (personal details swapped out); `"auto"` sends problems by
      themselves. Daily sessions read the reports and turn bugs into PRs.
- [~] **Portage helper:** (merged: part 1, the install list, #18; part 2,
      depclean, #66; part 3, problems as data, with error explanations for
      keywords, masks and USE changes, #80. Still to do, no PR yet: slot
      conflicts and blockers) a small Python script shipped with bunny that uses
      Portage's own library (the code emerge uses) and prints JSON: what a
      switch would install or remove (with versions, prebuilt or compile),
      and, when it can't, the structured reason (needed USE changes, rules
      a package's flags must meet, masks, keywords, slot conflicts,
      blockers). bunny calls it instead of `emerge --pretend` and
      `--depclean --pretend`, and builds its explanations from the data.
      Reading emerge's text stays as the fallback (and for `bunny explain`,
      which is pasted text). Start with the install list and depclean, then
      move error explanations over one kind at a time. **(VM)**

## Upkeep (after the Portage helper, before phase 6)

Agreed with the maintainer: automate what would otherwise be weekly chores,
so the maintainer's time goes to testing and decisions.

- [x] **Releases:** version tags (`v0.1.0`, …), a `CHANGELOG.md`, and a
      GitHub Actions workflow that builds bunny and attaches it to a GitHub
      Release when a tag is pushed. Write down the release steps in
      `docs/RELEASING.md`. Release when a few features have piled up and have
      run on a real machine for a while, not on every merge.
- [x] **Weekly canary check:** a scheduled GitHub Actions job runs bunny in a
      fresh Gentoo container (`gentoo/stage3`) against the latest package
      tree: `bunny import`, `check`, `plan`, and a dry-run install
      (`emerge --pretend`) read by bunny. If anything breaks (emerge changed
      its messages, a profile moved), it opens an issue so the daily session
      picks it up.
- [x] **Security advisories in `bunny status`:** a line saying whether any
      Gentoo security advisory (GLSA, via `glsa-check`) affects installed
      packages, and to run `bunny update` if so.
- [x] **`bunny` ebuild in a Bunny Linux overlay** (`bunny-overlay` repo, GPL-2):
      a release ebuild and a `-9999` one, so bunny installs with `emerge`.
      Moved up from the installing phase.

## Repository housekeeping

- [x] `main` protected from force pushes and deletion
- [x] GitHub Actions check that runs `cargo fmt --check`, `clippy` and
      `cargo test` on every pull request; then require it in the ruleset
- [~] **SECURITY.md and private reporting** (the maintainer, December 13):
      how to report a security problem privately, what counts (bunny, the
      installers, the USB image build, release files) and what goes to
      Gentoo's Bugzilla; only the latest release gets fixes. Private
      vulnerability reporting turned on in Settings → Security. Linked from
      the README, CONTRIBUTING and the Guide's "Helping test" page.
- [~] **Dependency check in CI** (December 13): `cargo deny check` on every
      pull request, on `main` and once a week (`deny.toml`): RustSec
      advisories, GPL-3.0-compatible licences, crates.io only; duplicate
      crate versions are warnings only.

## After version 1

Rough order. These get split into PR-sized items when we reach them.

**Function first (decided November 2026):** each thing is made to work well,
plainly styled, before it gets its finished look. The mockups ("Bunny Linux:
boot, installer and desktop mockups") are the reference for later, not the
to-do list. Appearance work comes last and a little at a time.

### Phase 6: fast installs
- [ ] **Clean build container** (`[build] isolated = true`): compile inside
      a throwaway container made from a pinned stage3, so the live system's
      state can't leak into builds. Works locally or on a build server.
- [ ] Recipe hash for binary packages (ebuild + USE + CFLAGS + deps)
- [ ] `[build] sources` / `mode`: download from a cache, compile as fallback
- [ ] `bunny serve`: share one machine's builds (e.g. over Tailscale)
- [ ] Per-host CPU targets so one builder can build for another machine
- [ ] **Tested baseline ("channel"), like NixOS channels:** once a week a
      build machine syncs the tree, builds the Baseline package set, boots it
      in a VM automatically, and only then publishes it (tree snapshot +
      binary packages). `bunny update` moves to the latest published
      baseline instead of whatever the tree had that morning. Off-baseline
      setups still work; they just aren't tested by us.
- [ ] **Catching up after a long break** (the maintainer, December 27). A
      laptop left in a drawer for a year, or a server nobody updated for
      five: it should still be possible to go from something really old to
      something current, and get its fixes. It doesn't have to work the way
      Windows does it. Today bunny updates Portage first and saves the
      system, so you can go back; nothing more, and a jump that big has
      never been tested.
      - **First, say it:** `bunny update` notices how old the system is and
        says what to expect, before anything changes. (How old is too old:
        measure it.)
      - **Months to about a year: in steps.** Move the package tree forward
        a few months at a time, Portage and the build tools first at each
        step, with a saved system per step. Gentoo's history is in git, so
        this can start before the tested baseline exists; with it, every
        step is a baseline known to work. Prebuilt packages for old steps
        may be gone, so expect compiling.
      - **Years: build it fresh, beside the old one.** Your `bunny.toml`
        already says what the system should be. bunny builds a new system
        from it (today's versions, not the old lock's), next to the one you
        have, brings the settings it doesn't cover to look over, and
        switches at the next restart. `/home` isn't touched and the old
        system stays in the boot menu. Close to "Reset the system, keep my
        files" (DESIGN.md), but with your own config. Needs free disk space.
        A database or website in `/var` or `/srv` needs its own plan: list
        them and stop, never guess.
      - **Also breaks with age:** Gentoo's signing keys expire, package
        names and USE flags in `bunny.toml` change, the profile is retired,
        and bunny itself is too old to know any of this. So an old bunny has
        to be able to fetch a new bunny first.
      - **Tested by keeping old systems.** Save the disk of a real install
        with every release and, once a month, update each saved one to
        today. Bunny's oldest promise is then a number in the Guide ("we
        test systems up to N months old"), not a hope. **Start saving from
        0.2:** that part is cheap now and can't be done later.

### Phase 7: installing Bunny Linux
- [x] **Tidier generations** (the maintainer, December 15): after each
      switch, keep the newest 10 (`[generations] keep`, 0 = off) and say how
      many went; a warning in `bunny status` and after a switch when the disk
      is nearly full; `bunny apply` as another name for `switch`.
- [~] **Licences and prebuilt-or-compile, asked at install** (the
      maintainer, December 13: a must in every way of installing). The
      terminal installer asks both; `--licenses free|firmware|all`,
      `--compile-all`; written to `[system] licenses` and the host file's
      `[build]`; applies from the first package (the kernel too). Guide page
      "Licences". Still to do: the graphical installer's Advanced panel (0.3).
- [ ] **`[disk]` section (0.3; redesigned December 15, see DESIGN.md
      "Disks, swap and encryption: the plan"):** describe the disk in the
      host file, like NixOS's disko and `hardware-configuration.nix`
      together. `bunny install` partitions to match; after install it
      manages mounts, subvolumes and the unlock chain. Destructive parts
      stay install-only.
- [ ] **One-step install from a config:** `bunny install --config
      github:you/my-system` partitions from `[disk]`, writes the Baseline
      image and switches to your config and lock in one command, compiling
      only what isn't prebuilt (in the build container). Needs phase 6.
- [ ] Baseline system image built on the server
- [~] **Config first, then install, like NixOS** (the maintainer, December
      12). Part 1 done: `--new-config`, `--editor`, `--config` followed from
      the first package, `--edit` before anything is installed. Still to do:
      the graphics card and CPU flags filled in. `bunny install --new-config bunny.toml` writes a full starter
      config for this computer (graphics card and CPU flags filled in, disk,
      encryption, swap, `[build]`, kernel, packages; every line commented),
      you change it by hand, then `bunny install --config bunny.toml`
      follows it **from the very first package**: compile everything,
      `-march=native` or a compiled kernel all count from the start.
      `--edit` moves to the same point (before anything is installed), as
      the one-command version. Covers the terminal side of "Installer:
      compile everything".
  - [~] **Pick your editor:** nano by default (the maintainer's choice),
        vim for those who prefer it. `--editor nano|vim`, or `$EDITOR`;
        the live USB gets vim alongside nano, and the Guide shows both.
- [~] Slint installer (straight to the installer, no desktop): centered, one
      decision per screen, Utilities menu. Working and plainly styled first;
      the mockups' finished look comes in phase 9. Part 1 (merged, #96): the screens
      over `bunny install`, `--demo` and `--screenshots`, on the live USB.
      Still to do: the next item, and a searchable time zone and
      keyboard-layout list (plain text fields for now, noted in testing
      November 23, 2026)
- [ ] **Graphical installer: next parts** (planned November 30, 2026; gone
      through again with the maintainer, screen by screen, on December 31).
      **Off the USB from December 12 until it's finished**; it comes back in a
      later version, whenever it's ready. The measure for every part (the
      maintainer): "functional, make sense, are important, not gimmicky".
  - [x] **Mockups** (December 31, clickable from start to finish, in the
        maintainer's Claude artifacts: "Installing Bunny Linux"). They replace
        the ones from November. Decided in them:
    - **One full screen, no desktop behind it, and one question at a time.**
      The start is black with the logo and a thin line, no text. The
      installer has the website's colours: charcoal with lavender, and a
      light look.
    - **Six steps:** place, Wi-Fi, disk, you, desktop, check. A line along
      the bottom shows them, and the rabbit from the logo hops from one to
      the next. During the install the same line shows how far it is. Nobody
      waits for the hop, and it stands still for people who asked for less
      motion.
    - **Welcome:** "Start", and "I'll do it myself", which opens the terminal.
    - **You:** one password unlocks the disk and logs you in, said on screen.
      The keyboard is suggested from the country.
    - **Desktop:** Hyprland, Mango, Plasma, Sway or none, each as it comes
      from its makers, as if installed by hand. Programs ready-made or
      compiled.
    - **Check:** the answers with "Change" on each, and `bunny.toml` behind
      "Show the file this writes". **Only the last button erases anything,**
      it says what goes ("Windows 11 and everything else"), and it's the only
      thing in that colour.
    - **Done:** take the USB stick out, restart.
  - [ ] **Where are you?**, before Wi-Fi, because the country decides which
        Wi-Fi channels Linux may use. A map and two menus, country and closest
        city, that do the same thing: pressing the map picks both and zooms
        in. The wheel, a pinch and dragging work too, with "Show the whole
        world" to go back. It says what time it is there, so a wrong pick
        shows.
    - Everything is on the USB. **Nothing asks an online service where you
      are.**
    - bunny doesn't set the Wi-Fi country today, so that comes first, in the
      terminal installer too. Some Wi-Fi chips decide it themselves and
      ignore it; the Guide should say so.
    - The map: Natural Earth (public domain), and the cities of the time zone
      database, about 400 KB together. Both on the Credits page. Decide what
      it shows where borders are disputed.
    - Done only when zooming works from the real USB, with a wheel and with a
      trackpad (check first what Slint supports).
  - [ ] **Wi-Fi:** the networks with their signal, and the password. The new
        system keeps the network, so it's online at its first start. A cable
        needs no step ("Connected by cable"). Hidden networks: "Other…".
  - [ ] **Three tabs: Installer, Terminal, Guide.** You can switch at any time,
        and the installer stays where you left it.
    - **Terminal:** up to four, to flip between, with a plus to open another.
      The welcome names `bunny install`, `bunny wifi` and the way back.
    - **Guide:** the whole Guide is on the USB (7 MB, 1.5 MB compressed) and
      works offline, for the bunny on that USB. Its commands have "Put it in
      the terminal", which types them but doesn't run them. The website's
      search needs a browser, so this needs a search of its own. Same pages
      as "The Guide, offline, on the USB" above.
    - **"Get the newest Guide" is a button.** Nothing asks bunnylinux.org
      before someone presses it, not even for a version number. The USB's
      copy stays, one press away. Its commands end up in a terminal with
      full rights, so a downloaded Guide is checked to be ours before it's
      shown.
    - This needs a small graphical session on the USB (a tiny compositor)
      instead of drawing straight to the screen. Measure what it adds.
  - [ ] **"Advanced" on the disk step** (the maintainer, December 31): a quiet
        link, so the step itself stays simple. Not in the mockups yet.
    - **Encryption** on or off (on is recommended).
    - **Swap:** compressed in memory (zram, recommended), a swap file as well,
      one big enough to hibernate, or none. The terminal installer asks both
      of these today.
    - **Filesystem:** btrfs, recommended and chosen, because bunny's undo is
      built on its snapshots. ext4 and XFS come with after-alpha item 20, last,
      with a plain "you lose undo", from the boot menu too.
    - Pressing Continue without opening it is still the recommended setup.
  - [ ] **When it goes wrong:**
    - **"The install stopped."** What happened in plain words, that the disk
      is already erased and the USB stick has to stay in, "Try again" (keeps
      the answers), "Check the Wi-Fi", and a report saved on the USB stick,
      without passwords, sent nowhere. Check first whether the USB can be
      written to while the system runs from it.
    - **"Can't see your drive?"** The steps for Intel's VMD setting, with
      "Restart into the settings" and "Look again", and a warning for a
      Windows people want to keep. It shows by itself when there's no drive.
  - [ ] **Accessible from the first screen:** a small button, and a shortcut
        that works before you can see anything, for a screen reader, bigger
        text, high contrast and less motion. The installed system keeps the
        choice. Tried by people who use these every day.
  - [ ] **On battery?** Say so before the install starts, a long one above all.
  - [ ] **Installing next to Windows** (or another system). Not possible yet,
        and the disk step says so. More important than anything decorative
        (agreed with the maintainer). A disk hotspot, so by the review gates.
  - [ ] **Start from your own config:** a file or a git repository, like
        `--config` in the terminal. Not in the mockups yet.
  - [ ] **Installer: compile everything** (the maintainer, December 12). A
        choice on the desktop step: **Ready-made** (recommended, minutes) or
        **Compiled here** (hours; tuned to this CPU), saying plainly how long
        it takes. The terminal installer gets the same as
        `--compile-all`. It writes `[build]` without `"getbinpkg"` and with
        `-march=native`, and the install compiles from the first package
        (today the base system always comes prebuilt, and a config's
        `[build]` only applies from the first switch on). A `--config` whose
        `[build] features` leaves out `"getbinpkg"` means the same thing.
  - [ ] **Installer: a separate disk password.** Using the same password for
        the disk and the user stays the default, with an option to set a
        different disk password.
  - [ ] **Installer: log in automatically after unlocking the disk**, like
        macOS. A checkbox, ticked by default for the full desktop and off for
        the minimal install: the disk password already proves who you are,
        and the lock screen still uses the user password. (Needs the desktop's
        greeter; for later, with Bunny Desktop.)
    - [ ] **Several users:** with more than one user, auto-login switches
          itself off and the login screen asks who you are.
    - [ ] **One disk password per user, like macOS** (for the future; an
          option, not the default; the maintainer wants it on their own
          systems): each user's own password unlocks the disk (one LUKS key
          slot each), and bunny logs in whoever unlocked it.
    - [ ] **Changeable after installing:** `[login] after_unlock = "auto"`
          or `"ask"` in bunny.toml. Disk passwords: `bunny disk password`,
          `add-password`, `remove-password` (never removes the last one).
    - [ ] **A pretty unlock screen** with Plymouth: a centred password field
          on black, the bunny logo (later the user's picture), "Unlocking…"
          flowing into the boot animation. Esc shows the text underneath.
  - [ ] **Save bunny.toml…** on the summary screen (an idea): keep the
        config to install an identical second computer.
  - [ ] **Later, not in the first version:** a recommended server setup
        (SSH, firewall, advisory checks, time sync), each desktop's own tools
        to tick, and SSH for help from another computer (off by default, with
        a one-time password).
- [ ] Guide: "Installing by hand" chapter (what terminal mode points to)
- [ ] **Reset:** `bunny reset` (keep files; undoable, saves the system first)
      and "Erase everything" from the USB
- [ ] **Bunny Desktop:** Hyprland + Bunny Linux's own Quickshell shell that works
      like a full desktop (settings, launcher, notifications, panels); the
      selling point. Function first: Settings that edit `bunny.toml` and
      Apply / Undo, a launcher that can get apps, notifications with Undo. Plus KDE Plasma, Xfce, bare Hyprland, bare MangoWM and
      "no desktop" as installer choices (`[desktop]` section)
  - [ ] **The maintainer's direction (November 30, 2026):** after the
        installer is done. Hyprland + Quickshell, with a **dynamic island**
        of its own: not a copy of the maintainer's, but taking inspiration
        from all its versions. Customising and finding your way around the
        system through Quickshell, the way macOS's System Settings and
        Windows' Settings do (no terminal needed).
  - [ ] **Brainstorm, not decided (November 30, 2026):** a file manager of
        Bunny's own, written in Rust, working together with the shell (a
        Finder-like browser: sidebar, icon/list views, previews, Quick
        Look-style spacebar preview), with Nemo kept for the rare heavy jobs.
        The island gets a bunny name (ideas: Binky, Burrow, Hop, Warren),
        staying a small living pill that expands as needed. One day maybe a
        Rust-based shell instead of Quickshell (the maintainer saw one on
        r/unixporn).
  - [ ] **Restarting and shutting down, the macOS way (maintainer,
        December 5, 2026).** From Binky's power menu: a small confirm with
        a 60-second countdown; then apps are asked to close one by one (an app with unsaved work
        gets to ask, and stops the restart until you answer); the bar and
        Binky leave, the screen fades to black, and the boot animation
        takes over (DESIGN.md "No text, start to finish"). Reopening
        windows after logging in isn't wanted.
- [ ] **One USB image, online only, under 1 GB** (the maintainer, December 31:
      "So we can keep the ISO light"). The install downloads what it needs, as
      today. An offline image only if people ask for one. Today's image is
      about 900 MB with only the terminal installer, so everything above has
      about 100 MB: check the size in every PR that adds to the USB
      (`tools/iso/sizes.sh` shows what takes the space).
- [ ] Hosting: GitHub Releases + Cloudflare R2
- [ ] Quickshell, MangoWM and theme ebuilds in `bunny-overlay` (the repo
      itself is set up during Upkeep), with a job that opens a PR when upstream
      releases a new version

### Phase 8: security + gaming
- [~] **Signed releases (0.2)** (`daily/signed-releases`: GitHub's keyless
      attestations, i.e. Sigstore, chosen over minisign so there's no key to
      keep or lose): sign the binaries, USB images and their
      checksums with minisign or Sigstore, so the proof that a download is
      genuine isn't only a checksum on the same page as the download. The
      Guide's install page shows how to check the signature.
- [ ] **An outside review of the parts that run as root (later)**: a person
      outside the project reviews install, switch, rollback, the boot menu
      and the files bunny writes, starting from the list in issue #321's
      "Trust" section. Findings fixed and published.
- [ ] `secure_boot = true`: sbctl keys (keeping Microsoft's), automatic signing
- [ ] `bunny doctor secureboot` / `gaming` checklists
- [ ] Gaming kernel boot entry (lockdown, IOMMU, BPF LSM)
- [ ] Dual-boot helpers (BitLocker check, clock, boot order)
- [~] **Other starts in Limine's menu** (the maintainer, December 28: "what
      if I just wanted to reboot into the boot manager and just select the
      thing for Fortnite?"): `[boot] other_starts = { Fortnite = "Gentoo EAC" }`
      (`daily/other-starts`). For Windows too. With GRUB: not possible the
      same way; look again if someone asks.
- [ ] TPM disk unlock

- [ ] **NVK, the open NVIDIA driver, as a tested choice** (the maintainer,
      December 27: "not that I would want to rely on it", but having it could
      appeal to people who test machines). NVK is Mesa's Vulkan driver for
      NVIDIA cards, on top of the kernel's own nouveau driver, with nothing
      closed on the processor's side. Not the default, not in the installer.
      - **What Gentoo has** (checked December 27, Mesa 26.3.1): it's there.
        `VIDEO_CARDS` needs both `nouveau` and `nvk`, and Mesa needs its
        `vulkan` flag. The card's own firmware comes from `linux-firmware`.
      - **First a try on the laptop**, one evening, in its own saved system:
        take `nvidia-drivers` out (it blocks nouveau), add the two values,
        restart, note the desktop, a game, battery and sleep, then go back
        with "Undo the last change". Going back is part of the test.
      - **Then a Guide page of its own**, a fork from "Set up your graphics
        card" ("NVIDIA's driver? this page. NVK? that page."), marked
        experimental, with what it can't do: slower than NVIDIA's driver in
        most games, no CUDA (Blender uses it), and no Fortnite, because that
        kernel comes with NVIDIA's own modules.
      - **Same visit, clear up the names.** "Open" means two things: NVIDIA's
        *kernel part* is open source now, and the only one Gentoo has from
        driver 595 on; the rest of NVIDIA's driver is still closed. NVK is
        open all the way. A small table on the graphics card page. Goes with
        fix 49 (`kernel-open`).

### Phase 9: the look (design work, done together, a little at a time)
- [ ] Bunny Linux logo (hired designer) and the palette from DESIGN.md "Look and feel".
      **Reminder:** hire once Bunny Linux is a working OS (installs, starts
      into a desktop, usable day to day). Tell the maintainer when that
      milestone is reached. Terms, credit and the post: `docs/ARTIST-BRIEF.md`.
- [ ] Installer and Bunny Desktop styled to match the mockups, one screen
      per PR
- [ ] Plymouth boot animation, Esc shows the kernel log; also at restart and shut-down, and after the graphical install (moved earlier: item 7 of the agreed order)
- [ ] **Later, small and optional: the running bunny** (maintainer's idea,
      December 5): a 2D bunny running along the progress line, 8 to 12
      white-on-black frames at two sizes, drawn by Claude, after the plain
      progress line works.
- [ ] GRUB theme, hidden menu, flicker-free handoff to Plymouth
- [ ] greetd + Quickshell login screen
- [ ] `[boot]` config section; `bunny boot list` / `preview`

### Towards a fork of Gentoo (slowly, see DESIGN.md "Relationship to Gentoo")
- [~] **Overrides list** (bunny-overlay#2): `OVERRIDES.md` in `bunny-overlay` with a reason for
      every ebuild that shadows a `::gentoo` one, and a CI check that fails
      when one is missing. Can be done any time; it's small.
- [ ] **The Bunny tree (`bunny-tree`):** the tested baseline publishes its
      tree snapshot as a git repo, plus an archive of ebuilds that published
      locks still use (fixes "locked version removed from the tree").
      Needs the tested baseline (phase 6).
- [ ] **Bunny profiles** inheriting Gentoo's, so defaults come from the profile.
- [ ] **Patch queue:** Bunny Linux's changes to Gentoo packages as patches a bot
      re-applies to each weekly snapshot; upstream first.
- [ ] **The Bunny tree is the only tree** (the actual fork): weekly bot merge
      from Gentoo, own binaries and advisories. Needs the maintainer's
      explicit go-ahead, and only with contributors and support to carry
      it (decided November 23, 2026). Steps 1 to 4 are the priority.

### Long-term: Portage-free systems
- [ ] Portage (Python, its tools) lives only inside the build container;
      installed systems get finished packages through a small Rust installer
      in bunny. Bash probably stays (package install scripts use it).
- [ ] Own dependency solver in Rust (e.g. `resolvo`), with Portage only
      doing the building.

### Outside our control
- Epic accepting Bunny Linux's signing key (anti-cheat games)
- A Microsoft-signed shim (Secure Boot on the install USB)

## Desktop-ready (from the G16 test, November 26)

The bar: a fresh install, then `[desktop]` + Mango (or Hyprland) + the
Quickshell island in one `bunny add`, with no hand edits, from a minimal
profile as well as a desktop one. Details: the G16 field notes.

- [x] **The resolver** (#155): when emerge needs settings changed, bunny
      works them all out in one go (USE flags, testing versions, either/or
      choices, matching flags on packages that pin them), shows them once and
      adds them to bunny.toml. `prebuilt = false` for packages that must
      compile. Passed in the VM on November 28: Thunar on a minimal system,
      6 settings in one question, 146 packages (136 prebuilt).
- [x] Explainer fixes (#157): slot conflicts one by one (#9), Portage
      crashes (#5). Keyword masks (#7) and any-of (#8): the resolver fixes them.
- [x] Small ones (#156): iwd after a Wi-Fi install (#3), restart after
      `[desktop]` (#4), kitty terminfo (#11). The ISO: the rolling Preview
      release (#159).
- [ ] doas.conf taking effect (#6): not reproduced; watch for it on the re-test.
- [x] Profiles (#158): `[system] profile = "minimal" | "desktop"`.
- [ ] The installer asks which profile (terminal installer first).
- [ ] **Re-test on the G16**: the bar above.

## A solid base, and room to leave it (after alpha)

Decided November 24, 2026. The default install stays one tested path
(dracut, GRUB, btrfs with undo, no cron by default). Anything a Gentoo user would
choose differently should be writable in `bunny.toml`, with bunny adapting
instead of assuming. btrfs stays required for undo.

- [ ] **Initramfs choice (0.3, with `[disk]`; decided December 15)**: `[boot] initramfs = "dracut" | "ugrd"`, behind one
      interface (like `InitSystem`). bunny's boot features follow it: the
      boot-menu undo step gets a ugrd version (or says plainly it's
      dracut-only), and `bunny check` warns about combinations that won't
      boot. Plymouth stays dracut-only until ugrd's support matures (the
      installer says so when ugrd is picked: no boot animation yet).
      The boot-menu undo step is a dracut module today
      (`crates/bunny/src/boot/module-setup.sh`, `bunny-rollback.sh`), so
      ugrd needs its own version of it.
      `bunny install --initramfs ugrd` and the installer's Advanced panel.
- [ ] **Bootloader choice**: GRUB (default), systemd-boot, Limine, EFI stub,
      the alternatives Gentoo documents. Each needs its own way to show the
      undo entry and earlier versions, so one at a time.
  - [~] **Limine first, in 0.2** (decided December 12; part 1 merged,
        #370: install with `--loader limine`, bunny's menu, the
        kernel-install hook; part 2 in `daily/limine-undo`: the undo and
        Earlier versions entries; then hashes with Secure Boot): `[boot] loader =
        "limine"`, with bunny writing `limine.conf` itself (the normal
        entry, "Undo the last change", "Earlier versions", kernel options),
        so there's no fragile `/etc/default/grub`. It goes into `next/0.2`
        with the boot animation; if the whole-0.2 test on the VM and the
        G16 goes well, **Limine becomes the default** for new installs, and
        GRUB stays a choice. Existing GRUB systems are never switched
        without asking.
        **Researched December 15 (the constraint that shapes it):** Limine
        reads only FAT (and ISO9660); ext2/3/4 went in version 6, and btrfs
        was never there. So everything it starts must be on the EFI
        partition: the kernel, the initramfs, and every kernel the "Earlier
        versions" entries need. That decides the design:
        - Limine's files and `limine.conf` on the EFI partition
          (`/efi/EFI/limine/`), kernels and initramfs in `/efi/bunny/<kernel
          version>/`. One copy per kernel version, shared by every
          generation that uses it (generations rarely change the kernel),
          so 2 GB (the installer's EFI size) holds about 8 kernel versions;
          the installer's `--efi-size` already exists for more.
        - The root stays btrfs: `root=UUID=… rootflags=subvol=@` on the
          kernel line, and a generation's entry points at its snapshot
          (`subvol=.snapshots/bunny-…`) with that generation's kernel.
        - bunny prunes kernels on the EFI partition no generation uses
          (with auto clean), and refuses a switch whose kernel wouldn't fit,
          before anything changes, saying how much room there is.
        - `limine.conf` gets a `hash` (BLAKE2B) for each kernel and
          initramfs; with Secure Boot that's what protects them, since only
          Limine's own EFI file is signed (phase 8 above).
        - Tested without the maintainer: the real-install VM test
          (`# needs: spare-disk`, #363) with `--loader limine`, then the
          runner boots the installed system (#364) and checks it, then a
          switch, a rollback entry, and a boot into it.
        Sources: Gentoo's Limine page (a dist-kernel + btrfs example),
        Arch's Limine page, Limine's PHILOSOPHY.md.
  - [ ] **Limine with Secure Boot (phase 8):** only Limine's own EFI file
        is signed (with bunny's keys from sbctl); the kernels and startup
        images are checked by their BLAKE2B hashes written in `limine.conf`,
        and that file's own hash is enrolled into the signed Limine file
        (`limine enroll-config`). So bunny must rewrite the hashes and
        re-enroll after every kernel update, undo or rollback, and never
        sign kernels with sbctl (that changes them and breaks the hashes).
        Both copies of Limine's EFI file (its own and the fallback
        `BOOTX64.EFI`) need the enrolled hash.
        - [~] The hashes (`daily/limine-hashes`, `boot/limine_hashes.rs`):
              with `secure_boot = true`, `bunny boot-menu`, the kernel hook
              and an undo write them. A switch still refuses the setting.
        - [~] Then `limine enroll-config` (`daily/limine-lock-menu`,
              `boot/limine_lock.rs`): `bunny boot-menu`, the kernel hook and
              an undo lock the menu into both copies and sign them. A switch
              still refuses the setting.
        - [ ] Then the switch stops refusing. Before that:
              - An undo to a version from before you had keys: `/var/lib/sbctl`
                is in the snapshot, so the keys and sbctl are gone there, and
                the menu can't be locked again, while the kernels in `/boot`
                did change. Keep the keys through an undo, or undo without
                touching what the locked menu starts.
              - An update of Limine (`apply/limine_code.rs`) has to build the
                locked copies anew, not put a signed one without a lock there.
              - `bunny switch` must not sign kernels after the hashes are made.
              - `bunny status` and `bunny secure-boot enroll` know a locked
                menu, and the Guide's page says what it protects.
              - VM test: a changed menu and a swapped kernel must not start.
        - [~] First, the by-hand way for a computer that has both Bunny's
          start and the Fortnite one (the maintainer, December 28: switching
          Secure Boot on and off each time is the annoying part): only sign
          Limine, with no hashes. `tests/vm/limine-signed-by-hand.sh` checks
          that it starts, and whether the kernel then loads an unsigned
          driver like NVIDIA's. It's for comfort, not protection: without
          the hashes, nothing checks the menu or the kernels. **Works in the
          VM and on the laptop** (December 28: NVIDIA, encrypted disk, both
          starts with Secure Boot on); the steps are in the Guide's Fortnite
          page. Found on the way:
          - [~] bunny copies Limine's EFI file only at install, so a Limine
                update never reaches the start. Copy it (and sign it again,
                if it was signed) when the package changes
                (`daily/limine-updates`, `apply/limine_code.rs`).
          - [~] `bunny status` suggests `secure_boot = true` with Limine,
                which bunny then refuses, and root's status asks to sign the
                kernels, which Limine doesn't need
                (`daily/status-limine-secure-boot`).
          - [x] `bunny secure-boot enroll` has the same problem: with Limine
                it wants `secure_boot = true` and a signed kernel first
                (#596).
          - [~] `bunny status` doesn't notice a copy of Limine that isn't
                signed with your key while Secure Boot is on: the one file
                the firmware does check (`daily/status-limine-unsigned`).
- [ ] **Cron and other "pick one" services** (cronie, dcron, fcron, bcron):
      `[services] cron = "cronie"`, including the extra step some need
      (`crontab /etc/crontab` for dcron, `emerge --config` for fcron).
- [ ] **More of Gentoo's profiles** (maintainer, December 6, 2026). Today
      `[system] profile` offers `"minimal"` and `"desktop"`. Add, one at a
      time, each tested with a fresh install and a switch in the VM:
      - **hardened** (`default/linux/amd64/23.0/hardened`): stricter
        compiler defaults; check prebuilt packages exist for it (Gentoo's
        binhost has hardened builds) and say when it means compiling more.
      - **SELinux** (`…/hardened/selinux` and `…/desktop/selinux`): needs a
        kernel with SELinux, the policy packages, relabelling the whole disk
        on first start, and OpenRC's SELinux support. bunny itself must keep
        working under enforcing mode (its files in `/var/lib/bunny`,
        snapshots, the boot-menu undo step), so start with permissive and say
        so in the plan.
      - **AppArmor** isn't a Gentoo profile: it's the kernel's `apparmor`
        security module (`lsm=` kernel option, now possible with
        `[boot] kernel_options`), `sys-apps/apparmor` and its profiles, and
        the `apparmor` USE flag. Could be `[security] apparmor = true`.
      - **musl** (`…/musl`): a different C library; few prebuilt packages and
        some programs won't build. Likely "supported by contributors".
      - **no-multilib** (already read by `bunny import`): no 32-bit, so no
        Steam; the plan should say that when Steam is in the config.
      Changing profile on an installed system rebuilds a lot (and SELinux
      relabels); the plan says so before asking. Install-time ones
      (no-multilib, musl, systemd) are refused later by `bunny check` with
      the reason; LLVM, x32 and split-usr aren't offered (decided December
      15; DESIGN.md "Install-time and switchable profiles"). Some combinations won't
      work together (SELinux with musl, a systemd profile on OpenRC):
      `bunny check` refuses them with the reason.
- [ ] **Other init systems: when and how they're tested.** Decided
      (DESIGN.md "Init systems"): OpenRC is the only one until after 0.1.
      Then systemd first, only if it's easy (Gentoo supports it
      officially; it also needs its own profiles, `…/systemd`), and the
      maintainer wants it for Fortnite only once Epic allows Linux with a
      signed kernel. dinit, runit and s6 are for contributors. Testing,
      when a second one exists: a VM per init system (`VM=systemd
      tools/bunny-vm.sh …`), the same fresh install, switch, undo from the
      boot menu and rollback tests as OpenRC, and CI running the
      `InitSystem` tests for each. The init system stays chosen at install
      time, never switched later.
- [ ] **Users in bunny.toml**: `[users.you] admin = true, shell = ..., groups
      = [...]`, created on switch; never deleted automatically (a user
      removed from the config is reported, not removed, since that loses
      their files). Passwords stay out of the config (set with `passwd`, or
      a hashed password file outside the repo, the secrets layer).
      **Default apps too** (the maintainer, December 30): which app opens a
      web page, a picture, a PDF, as lines under that user, so the choice
      follows you to a new computer. bunny writes them to the standard file
      (`~/.config/mimeapps.list`), so they work on any desktop, with or
      without Binky; Binky's Settings only edits the same lines. bunny manages
      only the lines that are in the config and keeps everything else in that
      file, which stays the user's own (never root's). Some desktops' own
      settings write to it as well: when the two disagree, `bunny status`
      says so and how to keep either one, and nothing is overwritten without
      asking. An app that isn't installed is said, not written. The Guide
      page says what it can't do: a desktop may have its own file that comes
      first, and no X11 desktop is tested yet. VM test: a choice in the
      config opens the right app, your own lines are still there after a
      switch, and a change made outside bunny is reported, not undone.
- [ ] **Mounts in bunny.toml instead of hand-editing fstab** (now part of
      `[disk]`, 0.3, decided December 15; the notes below still apply): the installer
      writes fstab today and nothing manages it after. `[mounts."/data"]
      disk = "LABEL=data"` (or UUID, with `bunny disks` listing them by name,
      size and label so nobody copies UUIDs by hand), options and btrfs
      subvolumes; bunny writes a managed block in /etc/fstab, checks it with
      `findmnt --verify` before switching, and keeps hand-written lines.
      `bunny import` reads the existing fstab into it (like genfstab, once).
- [ ] **The test machine runs the combinations**: each supported choice gets
      a nightly VM install on the Dell, tested against the default (not
      every combination with every other): ugrd, each bootloader, each cron,
      encrypted and not. A choice is "supported" once it has its test.

- [ ] **`[boot] keep_old_image = true`** (the maintainer asked for both
      choices, December 11): when bunny rebuilds a startup image, also keep
      the old one on `/boot` with its own boot menu entry ("Bunny Linux,
      startup image from before <date>"), for when the rebuilt one doesn't
      start. Off by default (costs about 25 MB per kernel on `/boot`).

- [ ] **A `[firewall]` section, one firewall at a time, ufw first** (the
      maintainer, December 30). Today you add ufw's package and its service,
      run `ufw enable` by hand, and open ports by hand; only SSH and KDE
      Connect are opened for you. None of that is in the config, so it doesn't
      follow you to another computer.

      ```toml
      [firewall]
      use = "ufw"
      allow = ["ssh", "kdeconnect", "25565/tcp"]
      ```

      The design is in `docs/DESIGN.md`, "The firewall", with the four small
      steps it's built in. The firewalls that exist already come first (the
      maintainer, December 30).

      - **What bunny does with it:** the package, the service, turning it on
        (nothing gets in unless it's listed, everything gets out), and the
        ports. `bunny plan` shows each one. A computer's own file
        (`hosts/<name>.toml`) adds ports to the shared ones.
      - **Never lock anyone out.** Rules go in before the firewall goes up, as
        today. If sshd starts here and its port isn't allowed, bunny says so
        and asks before turning it on; with `--yes` it allows SSH.
      - **Your own rules stay.** bunny marks the rules it added (ufw can keep a
        comment with a rule) and only ever takes those away.
      - **`bunny status`** says if the firewall in the config isn't really
        running, and undo puts the rules back as they were.
      - **One at a time.** If another firewall (firewalld, shorewall, the
        nftables service) already starts here, bunny stops and says which:
        two of them undo each other's rules.
      - **Next ones, each with its own tests:** nftables for people who write
        their own rules, then firewalld for different networks. Not both
        started at once.
      - **It's a risky part** (it can cut off a computer you reach over SSH),
        so it goes on `tools/root-paths.list`. VM test: a listed port answers
        from outside and another one doesn't, also after a restart; SSH is
        still there after turning it on; a rule added by hand survives; undo.
      - The ready-made setups below need this first.
- [ ] **Ready-made setups: a few lines in bunny.toml instead of an evening of
      setting up** (the maintainer, December 30: "setting up can be
      annoying"). Installing a program is one line today, but making it work
      often takes a config file, a service, a group, a USE flag and an opened
      door in the firewall. NixOS puts all of that in one place, and it's what
      people who use it like most. Samba (sharing folders on your network) is
      only the example; the idea is for programs in general.
      - **How it could look** (names not decided):

        ```toml
        [services.samba]
        shares.music = { path = "/srv/music", users = ["you"], writable = false }

        [programs.firefox]
        quiet = true
        ```

      - **What bunny does with it:** the packages, their USE flags, the config
        file, the service, the group and the firewall rule. `bunny plan` shows
        each of them as if you had written them yourself, and undo takes all of
        it back.
      - **Never a box you can't open.** A command prints what a setup turns
        into, as ordinary bunny.toml lines and files, so you can take it over
        and change anything. Settings a setup doesn't know can be added to its
        config file from bunny.toml.
      - **Your own config file is never replaced quietly.** If there is one
        already, bunny stops, shows the difference and asks.
      - **A setup is a text file, not code in bunny,** so someone who knows a
        program but not Rust can write one. It can only say which packages,
        settings, files and services belong together; it can't run commands,
        because bunny works as root. Each one comes with a VM test (the program
        really does its job, a failure case, and undo) and a Guide page.
      - **Few and tested, not many.** NixOS has thousands, written by a lot of
        people over many years. Start with three, one at a time:
        1. **Quieter Firefox:** a file and a USE flag, nothing else, and the
           Guide has it by hand already. The smallest one that proves the idea.
        2. **Syncthing** or **SSH:** adds a service and a firewall rule.
        3. **Samba:** adds users, passwords (never in bunny.toml) and folder
           permissions, so it's the hard one.

        After that: printing (CUPS), a media server, WireGuard.
      - **Needed first:** the `[firewall]` section above and "Users
        in bunny.toml". Quieter Firefox needs neither.
      - **First step: a design note in `docs/DESIGN.md`** ("Modules" is one
        sentence there today), before any code: where the setups live, how they
        get newer versions, and what happens when Gentoo changes a program's
        config file.

Moved from the fix lists on December 11 (features or hardware, not bugs that
block alpha; the maintainer's call):
- [ ] **The desktop's Qt pieces come one error at a time.** The island
      needed dev-qt/qtmultimedia (video) and dev-qt/qtwebsockets (Spotify),
      found from its log. A desktop set (`[desktop] shell = "island"` or a
      package set in the overlay) should bring them together.
- [ ] **Things to redo after a package update.** Spicetify has to be applied
      again after every Spotify update (and its folder made writable). A
      small "after updating <package>, run …" setting in bunny.toml would
      cover it, and similar cases.
- [ ] After changing BIOS settings and restarting, the Dell didn't come back
      online until it was restarted a second time (no screen was captured).
      Watch for it; if it happens again, keep the console output.

From the laptop VM test of #74 (November 24):

## The maintainer's laptop

Getting Bunny Linux onto a real, encrypted Gentoo laptop safely. Everything
is tested first in a VM with the same layout.

- [x] **A second VM shaped like the laptop** (`VM=laptop`, `LAYOUT=laptop`):
      LUKS2, the EFI partition at `/boot`, btrfs without subvolumes, `/srv`
      as a subvolume, a swapfile.
- [x] **Conversion script** to the Bunny Linux layout (`@`, `@home`,
      `@snapshots`, …, swap in its own subvolume), dry run first, tested in
      the laptop VM until it's boring.
- [x] **A kernel per generation on the EFI partition**, so undo works across
      kernel updates when `/boot` isn't part of the system (encrypted disks).
- [x] **After an undo from the boot menu, put `/boot`'s kernel back too**
      (the startup image can't reach the EFI partition; bunny could do it on
      the first boot afterwards). Until then `bunny status` warns.
- [ ] **The laptop itself**, after a backup of `/home`.

## The G16: daily use on real hardware

- [~] **"Compile everything" install stopped at the kernel** (the G16,
      December 15): `dracut[E]: Module 'btrfs' cannot be installed`. emerge
      put the kernel before btrfs-progs, so its startup image couldn't be
      built. The install script now emerges the startup image's tools
      (btrfs-progs, cryptsetup) first (`daily/boot-tools-first`).

Decided November 23, 2026. The maintainer is buying an Asus G16 (2026,
Nvidia) and will daily-drive Bunny Linux on it, bugs and all; this is the
stability gate's "about a week on the maintainer's laptop". The whole disk is
Bunny Linux (no dual boot). The maintainer daily-drove Gentoo with Nvidia
before, so Gentoo's `x11-drivers/nvidia-drivers` is expected to work; what's
new is doing it through bunny.

- [ ] **Secure Boot off first.** v1 has no Secure Boot support (see "Outside
      our control" and phase 8), and most new laptops ship with it on, so
      the install guide needs a plain step: turn it off in firmware before
      booting the USB.
- [ ] **The installer on the integrated GPU** (agreed): the live USB and the
      graphical installer use the integrated graphics; Nvidia is set up on
      the installed system.
- [x] **Graphics cards in bunny.toml, before the G16 week.** (`[hardware]`,
      written into `zz-bunny` rather than a separate `00video_cards`.) The
      maintainer's working Gentoo setup followed the Gentoo wiki
      (NVIDIA/nvidia-drivers): `*/* VIDEO_CARDS: -* nvidia` in
      `package.use/00video_cards`, plus CUDA. bunny.toml can't say that yet:
      `[pkg]` is per package, and `bunny import` skips `*/*` lines (it lists
      them as skipped). Add a small global setting, e.g.
      `[hardware] video_cards = ["intel", "nvidia"]`, that bunny writes as
      `package.use/00video_cards`, shown in the plan, backed up, undone.
      `[hardware]` belongs in the **host file** (`hosts/<name>.toml`), since
      it differs per computer (an AMD desktop and an Intel/Nvidia laptop
      share one bunny.toml).
      On a hybrid laptop list both GPUs (the integrated one keeps the screen
      and power saving working); `-* nvidia` alone suits a desktop. This is a
      slice of the `make.conf`-in-bunny.toml work, pulled forward because the
      G16 week needs it.
- [x] **CPU flags (`CPU_FLAGS_X86`) in `[hardware]`** (an explicit list for
      now, suggested by `bunny hardware`; `"auto"` later), same shape as
      `video_cards` and the same gap today (Gentoo's Handbook writes
      `cpuid2cpuflags` output to `package.use/00cpu-flags` as a `*/*` line).
      Plan: `cpu_flags = "auto"` runs `cpuid2cpuflags` and writes the file;
      off by default. Say plainly in the plan what it costs: CPU flags are
      USE flags, so packages that use them (ffmpeg, codecs, crypto
      libraries…) no longer match Gentoo's prebuilt packages and compile
      from source. `-march=native` belongs to the `make.conf` work, with the
      same warning.
- [ ] **Touchpads: nothing to do, write it down.** On Wayland the compositor
      uses libinput directly, and Gentoo's distribution kernel has the
      touchpad drivers (I2C HID, hid-multitouch) as modules, which is why
      touchpads "just work". The Gentoo wiki's Synaptics page is the old
      Xorg driver, replaced by libinput. Tap-to-click and scrolling are
      compositor settings (Hyprland/Mango config), not bunny.toml. Check
      the G16's touchpad works from the live USB, and add a short Guide note.
- [ ] **Nvidia through bunny.toml**: `x11-drivers/nvidia-drivers` with
      `kernel-open` (the wiki recommends the open module for Turing and newer,
      and newer drivers use it regardless; an RTX 50-series needs it) and
      `dist-kernel` (rebuilds the module when the kernel updates), the
      `nvidia_drm.modeset=1` kernel option, CUDA
      (`dev-util/nvidia-cuda-toolkit`) as a normal package. Do it on the G16
      and note anything bunny couldn't express. Later, a `[desktop]`-style
      convenience so it's one line. When Gentoo's guides need revisiting,
      the maintainer is fine with reading the Handbook and wiki.
- [ ] **Hyprland/Mango on Nvidia**: the GBM backend env vars and, since the
      G16 has hybrid graphics, which GPU drives what. New ground for the
      dynamic-island and desktop-setup work.
- [ ] **Check the Wi-Fi chip** once the exact model is known.
- [ ] **Dual boot, tested with Windows on an external drive** (made with
      Rufus): does the boot menu find it (os-prober), and does bunny leave
      it alone. Not in the installer yet.

## A test machine at home (self-hosted runner)

Decided November 23, 2026. A spare laptop becomes a dedicated test machine
that runs Bunny Linux and picks up test jobs on its own, so nightly tests
happen on real hardware without the maintainer. The maintainer's desktop
stays out of it (a test going wrong there is what we don't want).

The machine, for now: a Dell Latitude 7490 with an Intel Core i7-8650U (4 cores,
VT-x), 16 GB RAM, a 128 GB disk and Intel UHD 620 graphics only, so it
covers plain Intel graphics (one test VM at a time). Its worn battery
(59% of new) charges only between 50% and 80% (BIOS, November 24), and
"Wake on AC" turns it back on after a power cut. The first choice, a
Dell Precision 7520 (i7-7820HQ, 32 GB, Intel HD 630 + NVIDIA Quadro M1200,
Maxwell), stopped turning on (November 23); if it comes back, it joins for
the older-Nvidia tests below.
Ethernet for everyday jobs (through the access point's LAN ports or a small
switch); Wi-Fi checked on its own now and then.

- [x] **Install Bunny Linux on it** (whole disk, not encrypted so it can restart
      unattended), developer mode on. Done November 23 with the terminal
      installer from the USB through Ventoy, over Wi-Fi.
- [x] **Make it a GitHub Actions self-hosted runner** for bunny-linux/bunny-linux
      (online November 23 as `dell-bunny`, label `bunny-hw`; the first job,
      .github/workflows/test-box.yml, passed). Set up by hand: a `runner`
      user with no sudo, `dev-libs/icu`, the runner in
      /home/runner/actions-runner, and an OpenRC service
      (`/etc/init.d/github-runner`, supervise-daemon) in the config's services;
      fork pull requests from outside contributors need approval. Later: ship
      that service and the setup as a script in tools/ so it can be redone.
      It connects out to GitHub; no token from Claude sessions sits on it.
      The repository is public, so the runner takes **only** scheduled jobs,
      manual runs (`workflow_dispatch`) and pushes to the maintainer's own
      branches, **never** `pull_request` jobs from forks (GitHub's own
      warning for public repos). Its own label (e.g. `bunny-hw`), and jobs
      that need it say so.
- [x] **Nightly job, part 0: a read-only check** every night (9:17 UTC):
      tools/test-box/nightly-check.sh (crashed services, network, disk
      space, snapshots, battery health, temperatures), `bunny diff`, and `bunny status --check`, which
      only warns, since a week-old package list or an advisory isn't
      breakage. Changes nothing; a red run means the machine needs a look.
- [x] **Nightly job: every open PR's VM test** (the maintainer, December 14:
      "I thought the runner will just do all the VM"):
      .github/workflows/pr-tests.yml runs tools/test-prs.sh on the test
      machine every night, with bunny built on GitHub's machines, and
      comments each result on its PR. The Dell kept crashing while building
      QEMU (December 14), so for now the runner (label `bunny-vm`) is the
      maintainer's desktop, as a separate `runner` user
      (tools/test-box/setup-runner.sh, then send-vm.sh local), testing three
      PRs side by side (`JOBS=3`), until a small PC replaces the Dell. The
      Dell is removed as a runner and test-box.yml's nightly schedule is off
      until then. See docs/VM-TESTS.md.
- [ ] **Nightly job, part 1: a full install in a VM** (QEMU/KVM) from the
      newest USB image built by the ISO workflow, both installers in turn,
      checking the result (zram, `bunny status`, no compiles), and posting
      a summary the daily session reads.
- [ ] **Nightly job, part 3: the unhappy paths in a VM** (from the outside
      reviews, December 14). `cargo test` covers them against fake roots
      (crates/bunny/src/apply/tests/unhappy.rs); this runs the same cases on a
      real system, where emerge, btrfs and GRUB are real. The plan, not built
      yet:
      - A script, `tools/test-box/unhappy-vm.sh`, on the test machine, driving
        the VM with tools/bunny-vm.sh (`VM=unhappy`, so the everyday test VM
        isn't touched). Each case starts from `restore clean-install`, runs
        headless (a `-display none` option for bunny-vm.sh, the one change it
        needs), and ends with `stop`.
      - **Ctrl+C during emerge:** `bunny add app-misc/tmux --yes` over `ssh -tt`,
        send SIGINT to bunny's process group once `>>> Emerging` shows in
        /var/log/emerge.log. Check: exit code isn't 0, the output starts
        "Stopped with Ctrl+C while installing.", `bunny status` says the config
        isn't applied and has no "last switch", the snapshot is in `bunny
        rollback list`, and `bunny switch --yes` then finishes.
      - **emerge killed:** the same with `kill -9` on emerge: "emerge stopped",
        same checks.
      - **A full disk:** fill the root filesystem with `fallocate` (leaving a
        few MB), then `bunny switch` with a `[build]` change. Check: the error
        says "the disk is full", make.conf is byte-for-byte as before, no
        `.bunny-new` file in /etc/portage, exit code 1. Remove the filler.
      - **GRUB:** reinstall `sys-boot/grub` with a filled EFI partition (or a
        `grub-install` wrapper in /usr/local/sbin that fails), then check the
        old boot code is back, the note says so, and the VM still boots.
      - **Rollback with /boot separate:** on the encrypted VM layout, roll back
        across a kernel update and boot into it; then delete one kept file in
        /boot/bunny/files and check the rollback leaves /boot alone and names
        it.
      - Results as a short summary posted where the daily session reads them
        (like part 1). Nightly at most; each case is about 10 minutes.
- [ ] **Nightly job, part 2: the machine itself**: `bunny update`, `bunny
      switch`, a reboot, `bunny status`, and now and then `bunny rollback`,
      so updates are tried on real hardware first. Problems arrive as
      developer-mode reports.
- [ ] **Older Nvidia**: the Quadro M1200 is Maxwell, so it can't use
      `kernel-open` and needs Nvidia's older driver branch (pinned
      `nvidia-drivers`). With the G16's new card, both kinds of Nvidia get
      tested. Check which branch Gentoo currently keeps for Maxwell.
- [ ] **Later**: the other older laptops for more hardware (Intel graphics,
      different Wi-Fi), the same way.
- [ ] **On the G16 instead, by hand** (the Dell can't cover these): Nvidia,
      an encrypted install (the password prompt at boot can't be answered
      by a runner), Secure Boot, and the boot-screen look. Part of the
      G16 week.

## Known issues / small fixes

- [~] **A config problem doesn't say which file or line** (December 16,
  the G16): taking `iwd` out of the host file left `services = [""]`, and
  `bunny switch` said `"" in services isn't a valid service name` for
  "bunny.toml (with hosts/Bunny-Laptop.toml)", without saying which of the
  two. Name the file and line (toml gives spans), e.g.
  `hosts/Bunny-Laptop.toml, line 20`.
- [~] **The lock blocks a newer LLVM a package picks by itself** (December
  16, the G16): Firefox chose `llvm_slot_23`; clang 23 was installed but
  lld 23 wasn't, and `bunny.lock` masked it, so the resolver gave up with
  emerge's raw mask message. Fixed by hand with `use = ["pgo",
  "llvm_slot_22", "-llvm_slot_23"]` (22 had clang and lld). bunny should
  see "masked by bunny's lock" and offer the choice: use the slot that's
  installed (and say which), or let the newer one through for this switch.
  Same for any `*_slot_*` / `*_single_target_*` choice.
- [~] **dhcpcd still starts at boot after moving to NetworkManager**
  Same for any `*_slot_*` / `*_single_target_*` choice. (PR
  `daily/lock-slot-choice`: recognised before the resolver runs; asks keep
  / let in for this switch / stop. Left for later: a `--yes` way to let
  one in, and a real capture of the G16 message for the test fixture.)
- [ ] **dhcpcd still starts at boot after moving to NetworkManager**
  (December 16, the G16): the plan said "Also starting at boot, but not in
  your config (left alone): dhcpcd". Find out why it wasn't taken out (the
  package still installed? the move done in two steps?), and make the
  NetworkManager page and the plan say what to do. That page also still
  says `sudo`; Bunny's default is doas.
  Found (`daily/network-leftovers`): bunny only took a service out of the
  boot list when its package was removed, so dhcpcd stayed whenever its
  package did (needed by another package, a declined cleanup, or the move
  done in two switches). Now, while NetworkManager is in `services`, other
  network services not in `services` stop starting at boot.
- [ ] **Firefox with `pgo`: a box in the Guide** (USE flags page): about
  double the compile time, a hidden screen for the training run (Xvfb with
  `X`, tinywl without), and add it in the same switch as Firefox so it
  builds once. The LLVM slot note above goes with it.
- **The "compile" column drifts on wide screens** (the G16's fresh install,
  December 16): in the install list, long names and versions push the
  `compile` labels out of line, so they wander down the right edge. Line
  the column up from the longest name and version shown (capped at the
  terminal's width), as `bunny plan` does. Goes with the tidy install
  screen (item 16).
- [x] **GitHub skipped both scheduled VM test runs on the night of December
- [~] **The "compile" column on wide screens** (the G16's fresh install,
  December 16). Looking closer, the column was lined up (the photo's angle
  made it look like it drifted), but one long rebuild reason pushed every
  label to the far edge, and with everything compiling every row said
  `compile`. Fix: the column waits for versions up to 28 characters only,
  and an all-compile (or all ready-made) list drops the row labels.
- **GitHub skipped both scheduled VM test runs on the night of December
  15** (`pr-tests.yml`, 3:37 and 8:37 UTC): GitHub's timer doesn't
  promise to run, so a quiet night can leave PRs untested until someone
  starts a run by hand. Fix: start the run from a scheduled task outside
  GitHub as well (it calls the workflow's `workflow_dispatch`), and the
  morning review checks a run happened and starts one if not.
  Done (December 16): the night's first work session (0:13 AM) starts a
  run when none was created since about 9:30 PM, and the morning review
  (5:43 AM) when none since 3 AM; both say so in their summaries.
- **The console font still fails on a fresh G16 install** (December 16:
  `setfont: … Unable to load such font with such kernel version`, then
  `consolefont failed to start`; the kernel's own 16x32 font stays, which
  the maintainer likes). Diagnosis commands are with the maintainer
  (`setfont eurlatgr`, `setfont bunny`, `setfont -d eurlatgr`,
  `cat /proc/fb`); the fix should keep HiDPI screens at a large size.
  Found (December 17, dmesg): i915 switches the console to "colour dummy
  device" at about 9.4 s, while the consolefont service runs; setfont
  later works. Fix in progress: `rc_need="udev-settle"` in
  `/etc/conf.d/consolefont`, and `bunny-2x` (16×32, PSF2) on screens 1440
  dots tall or more.

- [~] **Error explanations against the newest Portage** (the "just a script"
  debate, December 16): `explain.rs` recognises most problems by emerge's
  wording, so a Portage release that rewords a message makes bunny go quiet
  without anyone noticing. Fixes: (1) the weekly canary (`canary.yml`, a
  fresh Gentoo with the newest tree) also stages the common failures (a
  missing USE change, a testing-only package, a licence, a slot conflict,
  a missing package) and checks bunny still explains each one, opening the
  canary issue if not; (2) wherever the Portage helper can give the same
  answer as data, it's used first and the text is only the fallback;
  (3) when nothing matches, bunny says plainly it couldn't explain it and
  shows Portage's own words and the log, never a guess. VM test: each
  staged failure on today's Portage.
  Status (December 16): (1) is built for a masked package, a licence, a
  USE change and a testing-only package (`tools/canary.sh`, "Explaining
  the common refusals"); slot conflicts and blockers can't be staged
  reliably on a bare stage3 yet. (2) already holds for USE, keyword and
  mask problems (`from_problems`, through the helper). (3) already holds:
  an unrecognised message says so and shows the end of emerge's own words.

- [~] **The restart reminder can be fooled by a leftover kernel folder**
  (outside review, December 16; `restart.rs`, `newest_kernel`). It picks the
  newest `/lib/modules/<version>` that has `modules.dep`, but `depmod` writes
  that file and no package owns it, so it can stay behind when a newer
  kernel is removed (going back to an older one): "Restart to use the new
  kernel" would then never go away. Fix: only count a version that also has
  its kernel in `/boot` (or `/lib/modules/<version>/vmlinuz`, which Gentoo's
  dist-kernels install). VM test: remove a newer kernel, check that the
  reminder stops.

From the test machine (November 28: today's PRs run on real hardware):
- [x] **`bunny import` leaves out the package repositories**: `bunny plan` on
      the Dell's own imported config offers to stop using the bunny repository.
- [x] **`bunny check` passes packages that don't exist** (`www-client/firefx`
      "looks good"). Check names against the package tree, like `bunny add`.
- [x] **`bunny search firefx` suggests nothing**, while `bunny add firefx`
      suggests firefox. Use the same "Did you mean" in search.

From the Saturday evening test session (November 28; #163–#170 and
#172–#177 passed and merged; #171 waits for the G16, the VM has no elogind):
- [x] **A USE change for a package that isn't installed shows as a change**:
      `~ sys-auth/elogind: (none) → doc` on a system without elogind, then
      "nothing to install". Say "not installed; applies when it is" instead.
      (#179)
- [x] **A circular dependency when Steam comes in the same switch as the
      desktop** (lab, whole G16 config): glib rebuilt 32-bit needs docutils →
      pillow → harfbuzz → glib. With glib already installed it's fine. Split
      it: install the prebuilt packages in the cycle first, then the rest
      (or explain it and suggest adding Steam in a second switch).
      **It also happens without Steam** (the real G16 install): on a fresh
      system the prebuilt glib is a revision behind, so emerge compiles glib
      from source, and the same docutils → pillow → harfbuzz → glib cycle
      stops the switch. Installing the prebuilt glib first by hand
      (`emerge -1 --usepkgonly dev-libs/glib`) broke the cycle, and the
      switch then went through. bunny should do this itself: when emerge
      reports a circular dependency and a package in the cycle is "ebuild
      scheduled" (about to be compiled), install the prebuilt packages of
      the cycle first, then carry on with the switch.
- [x] **The resolver stalls on a single required flag and on exactly-one-of**
      (nwg-displays' Python 3.13, swayimg's Lua): #180.
- [x] **The resolver's "stuck" text is only the end of emerge's output** (the
      list of ignored prebuilt packages), not the problem. Keep the part with
      `!!!` and what follows. (#181; the whole output is saved in
      /var/log/bunny for `bunny explain`.)
- [x] **A package with a slot (`net-misc/freerdp:3`) is reported as "left
      out"** after a switch that installed it. (#182)
- [x] **tools/bunny-vm.sh says "host key changed" for every failure**: say
      what happened instead (VM not running, sshd not started, wrong user or
      password, key changed).
- [x] **A skipped update shown as the reason a switch stopped** (the real
      G16 install). The explanation quoted emerge's "One or more
      updates/rebuilds have been skipped due to a dependency conflict" (for
      libclc) as the problem, and suggested compiling mesa_clc, which would
      pull in LLVM 23. A skipped update is only a warning: emerge carries on
      without it. Don't present it as why the switch stopped (look for the
      real error), and never suggest compiling something just to get a
      skipped update. (#189)
- [x] **Removing a package leaves its service at boot** (G16 install). After
      a switch removed dhcpcd and iwd, the plan still said "Also starting at
      boot, but not in your config (left alone): dhcpcd, iwd", although bunny
      removed the packages that provide them. When a switch removes a
      package, it should also take that package's services out of the
      runlevel, and say so in the plan ("− dhcpcd (stops starting at boot:
      its package is removed)"). (#192)
- [x] **A bunny built with `+crt-static` crashes on other computers** with
      "Illegal instruction" (G16 install). Built that way on a Gentoo machine
      with `-march=native`, the binary takes in glibc's static library, which
      was compiled for that machine's CPU, so it only runs on CPUs like it.
      The VM didn't notice because it uses the host's CPU. The Guide's
      "Testing in a VM" and helping-test pages should say: for real
      hardware, build with plain `cargo build --release` (or use the binary
      CI builds). (#187)
- [x] **Moving Wi-Fi from iwd to NetworkManager drops the connection** at the
      end of the switch (G16 install): iwd stops, and NetworkManager doesn't
      know the network yet. The plan should say so beforehand, and how to
      reconnect afterwards: `nmcli device wifi connect "<name>" --ask`. (#194)

From the G16 (December 3, 2026):
- [x] **Waiting config files (dispatch-conf) are left to the user.** (#274) After a
      switch, emerge said "config file '/etc/default/grub' needs updating"; the
      explainer only knows the plural wording ("N config files in /etc"), and
      nothing helps merge them. Plan: (1) recognise both wordings; (2) files
      bunny manages (doas.conf, package.use, its GRUB lines): keep bunny's
      version and drop the new copy, with a note; (3) files the user never
      changed: take the new version; (4) files the user changed: after the
      switch, show the difference in plain words and ask Keep mine / Use the
      new one / Show me both; never overwrite silently. Undo covers a wrong
      pick. Later: /etc files listed in bunny.toml ("Files you manage
      yourself").

From the maintainer on Monday (November 30) (the installer items moved to
"Graphical installer: next parts" on December 11):
- [x] **A plan run as yourself skips the doas/sudo check silently.** It
      can't read /etc/doas.conf, so "Admin rights" only shows under doas.
      Say "not checked; run with doas to check it", as the boot menu does.
- [x] **`bunny report` prints "Adding `bunny status` to the report…" twice**
      (before and after "Send it?").
- [x] **A DNS cache on desktop installs.** (#270: `[network] dns_cache`, opt-in; off by default since Tailscale's DNS, as on the G16, answers instead of it.) *(Proposal: docs/proposals/2026-12-four-settings.md)* Without one every lookup goes to
      the network (and to a Pi-hole, whose default limit of 1,000 lookups a
      minute a Steam download passed on the G16, cutting the laptop off). A
      small local cache would make lookups faster and gentler.
- [x] **ufw blocks KDE Connect** (ports 1714–1764). When kdeconnect is in
      the config and ufw is on, the plan should offer to open them.

From the G16 on Sunday evening (doas, Steam, Heroic, the island; November 29):
- [x] **Notes drown the real problem.** When emerge stopped over one failed
      download, twelve "emerge left out an update" notes followed, each with
      the same four-line tip, and after a successful switch it was five.
      Collapse them into one line ("emerge also left out 12 updates for now;
      nothing to do. `bunny explain <log>` lists them"); show them in full
      only with --verbose or in `bunny explain`.
- [x] **Wrapped lines lose their indent.** Long "• …, wanted by …" lines
      continue at the left edge, so they read like new items; one (libglvnd)
      wasn't wrapped at all. Wrap under the text, not the bullet.
- [x] **A DNS failure is explained as "the connection dropped or the server
      is down".** "Temporary failure in name resolution" on every address
      means this computer couldn't look the servers up. Say that, and what to
      check (another big download, the DNS server, Tailscale's MagicDNS).
- [x] **"compile" for `-bin` packages.** heroic-bin is a ready-made program
      that emerge only unpacks, but the plan says "compile" and "Compiling can
      take a while". Say "ready-made (from its own download)" for them.
- [x] **A USE line for a package being removed.** Moving from sudo to doas
      showed "~ app-admin/sudo: -sendmail → (none)" next to sudo's removal.
      Leave USE changes out for packages the plan removes.
- [x] **bunny asks for admin rights itself.** (Done earlier: `elevate` re-runs
      bunny through the admin tool. Decided December 11 to keep asking for the
      password before the plan, not after: as yourself bunny can't read /boot
      or doas.conf, so a plan shown first could leave out steps root would
      then do.) `bunny add` / `switch` without
      doas or sudo: show the plan as yourself, then run the changes through
      the tool `[security]` names (like paru on Arch), asking for the
      password only then.
- [x] **`video_cards = ["intel"]` doesn't bring video decoding.** (#268) *(Proposal: docs/proposals/2026-12-four-settings.md)* The G16
      needed media-libs/libva-intel-media-driver and `vaapi` on ffmpeg and
      dev-qt/qtmultimedia before the island's video wallpaper played (FFmpeg
      tried Vulkan decoding, which Intel's driver doesn't offer). Intel (and
      AMD: mesa's VA-API) should get these with the video card.
- [x] **Dark by default.** (#269) *(Proposal: docs/proposals/2026-12-four-settings.md)* Firefox, Signal and Flatpak apps follow the
      portal's `color-scheme`, which nothing sets on a new system; nwg-look
      only sets GTK. A `[desktop] dark = true` (gsettings color-scheme,
      gtk-theme, icon-theme; the Flatpak theme) would cover them all.
- [x] **A big download starves everything else** (Steam, then emerge's
      downloads failed DNS). Not bunny's bug; the guide should mention a
      download limit in Steam and SQM on the router.

From the G16's desktop setup and the Sunday VM session (November 29;
#171, #178–#183, #186 and #187 passed and merged):
- [x] **`bunny add` doesn't find packages in repositories you haven't
      added**: sys-auth/howdy is in kcning and hyprshot in hyproverlay, but
      bunny only says it can't find them. Look them up in Gentoo's list of
      known repositories and offer: "howdy is in the kcning repository. Add
      it? [y/N]".
- [x] **The first `bunny add gui-apps/nwg-displays` said it doesn't exist**
      although GURU was in the config; the second try found it. Probably
      GURU's copy wasn't downloaded yet. Download a new repository before
      looking packages up in it.
- [x] **USE flags a package doesn't have are accepted without a word**
      (Firefox's `lto`, which was removed from the ebuild). `bunny check`
      and the plan should say "www-client/firefox has no `lto` flag; it does
      nothing", and suggest the nearest real one. (#190)
- [x] **A failed download is explained only as the news line**: when
      linux-enable-ir-emitter's file gave 404, the explanation pointed at
      "1 news item". Recognise "Couldn't download" / fetch failures and say
      which file, from where, and that the package may be broken upstream
      (try again later, or remove it). (#191)
- [x] **A firewall without an SSH rule cuts off the machine you're working
      from**: turning on ufw over SSH needs `ufw allow ssh` first. When the
      config turns on a firewall and sshd is running, the plan should say so
      and offer to allow SSH.
- [x] **Files you manage yourself** (#267) *(Proposal: docs/proposals/2026-12-four-settings.md)* (the greetd service and island folder,
      NetworkManager's Wi-Fi power setting, Firefox's policies.json): a way
      to list files in bunny.toml so they're copied on every machine, with a
      preview of what changes (see DESIGN.md before starting; Version 1 may
      only need `[files]` with plain copies).
- [x] **No OpenRC service for greetd**: Gentoo's package only ships a
      systemd unit, so the G16 needed a hand-written /etc/init.d/greetd.
      Ship one in the overlay (GPL-2), and say so in the guide's login page.
- [x] **Wi-Fi power saving makes the laptop unreachable** (#267, with `[files]`) (NetworkManager on
      Intel Wi-Fi: no reply to ARP after a while idle). Guide note, and
      maybe a `[network] wifi_powersave = false` setting.
- [x] **`bunny diff` doesn't show a repository address change** that
      `bunny status` mentions (after the overlay moved to bunny-linux). (#193)

From the G16's import (November 28):
- [x] **`L10N`/`LINGUAS` and per-package `LUA_SINGLE_TARGET` aren't imported.**
- [x] **Version-tied lines from `--autounmask-write` clutter the import** (86
      on one desktop), and `python_targets` pins too.
- [x] **Guide: turn off Intel VMD** (Asus and other Intel laptops) before
      installing: with it on, the SSD is slow under Linux.

From the Saturday test session (November 28; #149–#151 and #155–#158 passed
and merged):
- [x] **A GRUB rebuild undoes the boot menu tidy-up**: reinstalling
      sys-boot/grub (a profile change rebuilt it) puts back Gentoo's
      `10_linux` and `31_efi_bootnext`, so the menu says "Gentoo" again (the
      laptop's "Gentoo" entry, most likely). Re-tidy in the same switch when
      grub was reinstalled, or keep Portage from installing those two files
      (INSTALL_MASK for sys-boot/grub).
- [x] **The lock summary lists every package** (140 lines after a desktop
      install): show a count and the path, and the list with `--verbose`.
- [x] **Package messages bunny already took care of** (#171): elogind says "not
      started from any runlevel" right after bunny started it. Leave out
      messages about things the switch just did.
- [x] **The news tip shows twice** ("1 announcements", then "2
      announcements") in one switch, and "1 announcements" should be singular.
- [x] **`bunny import -o /etc/bunny/bunny.toml` fails when /etc/bunny doesn't
      exist**, though `bunny status` suggests exactly that. Create the folder.
- [x] **"2 changes not applied yet: + tree, tidier boot menu, console font"**:
      the count doesn't match the list.
- [x] **Undoing the very first switch leaves bunny.toml as edited** (status
      says "not applied"): there's no saved config from before the first
      switch. Keep a copy of the config as it was before the first switch.
- [x] **tools/bunny-vm.sh**: `stop` logs in as `you` on every VM (the monday
      VM's user is `test`): remember each VM's user. `put` copies only its
      first file; take several.
- [x] **The Kernel line after an undo is wider than 80 columns.**

From the Friday test session (November 28; #141–#148 passed and merged):
- [x] **"Did you mean" misses the same name in another category**: `bunny add
      app-misc/tree` suggested tre and two emacs packages, not app-text/tree.
      An exact name match in any category should come first.
- [x] **Developer mode's "couldn't send a report" line wraps mid-word**
      (`dev-util/` | `github-cli`): use the word-break wrapping from #141.
- [x] **A plain `bunny plan` tries to send a report** in developer mode
      ("Couldn't send a report… gh isn't installed"). Check that "auto" only
      sends for commands that fail or show ⚠/✗, and that a read-only plan
      with only `+` lines isn't one.
- [x] **The live USB shows `hwclock: select() to /dev/rtc to wait for clock
      tick timed out`** before the welcome (seen in QEMU). Quiet it on the
      normal entries, like the insmod line.

From the test machine (November 24):
- [x] Logging in on the console prints "Starting user.bunny … failed to start
      user.bunny / ERROR: user.bunny failed to start" (OpenRC's per-user
      services, started at login through PAM). Find why it fails on a fresh
      install (missing XDG_RUNTIME_DIR, elogind, or the user runlevel), and
      either make it start or don't start it, with no error shown.
- [x] The boot menu's main entry still said **"Gentoo"** after a switch that
      said it renamed it to "Bunny Linux" (theme off and BootNext gone did
      work). Find why the rename didn't reach `grub.cfg`.
- [x] `bunny status` run as you on an encrypted install (#150) (where `/boot` is
      root-only) silently skips the kernel check, so a kernel without drivers
      went unmentioned. Say "run with doas to check the kernel too", the way
      `bunny plan` does for the boot menu.
- [x] After the kernel is put back (#151), status says "(it had 6.18.63…, 9.9.9-test
      from …)", listing the kernel that stayed too. Name only the kernels
      that were removed.

From the Saturday evening test session:
- [x] **bunny can't accept licences** (#183): `bunny switch` with media-sound/spotify
      stopped at emerge's "The following license changes are necessary to
      proceed: >=media-sound/spotify-1.3.4 Spotify" (worked around by hand
      in /etc/portage/package.license). Now `[pkg] license = ["Spotify"]`
      and `[system] licenses`, written to bunny's package.license file; the
      resolver lists the licence and asks; `bunny import` reads them.

- [x] Ctrl+C at doas's password question stopped bunny with no words of its
      own (sudo got "nothing was changed"). Now doas gets it too.
- [x] Undo restores `bunny.toml` and `bunny.lock` but not `hosts/<name>.toml`.
- [x] When sudo didn't give bunny admin rights (no password typed), bunny
      stopped with only sudo's "a password is required" and no word of its
      own. Now it says nothing was changed and to run it again.


- The boot menu's main entry says "Gentoo GNU/Linux", not Bunny Linux (set
  `GRUB_DISTRIBUTOR`; part of the boot menu work).
- [x] The install progress line (`[2/2] Compiling …`) wasn't cleared before
      "✓ Installed 2 packages", and stood still during long builds. Now a
      spinner, times and a percentage; the list fits narrow terminals.
- [x] Pressing Ctrl+C during an install ended bunny with no explanation, and
      at a question it could leave the package in `bunny.toml`. Now Ctrl+C
      at a question means no, and during an install bunny explains.

From the G16 on December 5 (**serious: the laptop didn't start**):
- [x] **A switch rebuilt the boot menu without the disk-unlock setting.** (#235) A
      GRUB update had replaced `/etc/default/grub` with Gentoo's own copy
      (probably through dispatch-conf), dropping the lines `bunny install`
      added (`GRUB_CMDLINE_LINUX` with `rd.luks.uuid=…`, and
      `GRUB_DISTRIBUTOR`). Nothing noticed until a switch ran
      `grub-mkconfig`; the main entry then never asked for the password.
      Fix: (1) keep bunny's boot settings in its own file
      (`/etc/default/grub.d/bunny.cfg`) that package updates don't replace,
      and move them there on existing systems; (2) before putting a new
      `grub.cfg` in place, check that the main entry still has
      `rd.luks.uuid=` when the root is encrypted, and stop with a plain
      explanation if not. Test both with a fake root.
- [x] **Finishing an undo left the boot menu as the undone change wrote it** (#237)
      when the kernel files already matched, and didn't really try again
      when rebuilding the menu failed. (First written here as "leaves a
      rebuilt startup image in place, because it only compares versions".
      That was wrong: `bunny finish-undo` compares the files, and a test now
      covers it.) Now the menu is always rebuilt, and tried again at the next
      start if that fails.
- [x] **An undo can't bring back the startup image from before a rebuild.**
      Decided December 11: keep the old image in the backup folder only
      (earlier saved versions still have their own images on `/boot`, and
      "Earlier versions" boots them), like now. NixOS keeps every
      generation's image on `/boot`, which is why "/boot is full" is common
      there. The other choice becomes an option after alpha (below).
- [x] **The newer kernel isn't kept when undoing from the boot menu** (#250) with
      `/boot` on its own partition (found reading the code, not tried on a
      real system):
      `bunny rollback` saves `/boot`'s kernel files for the "before rollback"
      version first, but `bunny finish-undo` doesn't, so going forward again
      has no kernel files to put back. Save them before putting the old ones in place.
- [x] **A saved version's start-up settings contained a literal `...`.**
      Not bunny: the `...` was in the laptop's own start-up line, from adding
      kernel options to `/etc/default/grub` by hand; bunny copies
      `/proc/cmdline` exactly. It shows what's missing, though (next item).
- [x] **Kernel options in `bunny.toml`.** (#240; the laptop's backlight options now live in its host file) Today they can only be set by
      hand in `/etc/default/grub` (the laptop's `i915.enable_dpcd_backlight=1`
      and `nvidia.NVreg_EnableBacklightHandler=0`), where a GRUB update can
      drop them and nothing records them for another computer. Add
      `[boot] kernel_options = ["…"]` (per host too), written into bunny's own
      block of `/etc/default/grub`, shown in `bunny plan`, checked like the
      disk-unlock setting, and read by `bunny import`.

- [x] **"The boot menu's undo entry wasn't updated: the saved generation's
      startup image doesn't have the undo step yet"** after every switch on
      the laptop since the December 5 recovery, while `bunny plan` doesn't
      offer to add the undo step. The plan looks at `/boot`'s startup image
      (which has it); the switch looks at the copy saved for the generation
      (the backup image put back by hand, which doesn't). Make them agree:
      the plan should offer the undo step when the saved copy lacks it, or
      the switch should save a copy that has it. Until then that change has
      no "Undo the last change" entry (Earlier versions still works).
      The plan now checks `/boot`'s startup images the same way and offers
      to rebuild one that's older than the undo step. (#251)

From the VM test of #250 (December 9):
- [x] **A `bunny rollback` that changed the kernel restarted into the old
      system.** (#250) The rebuilt boot menu named the subvolume `/` was
      running from, which the rollback had just moved aside
      (`@replaced-…`), so the rollback never finished. The menu now always
      points at `@`.
- [x] **The kernel line in `bunny rollback` is hard to read** (#257) when only one
      kernel is added or removed: "6.18.65-gentoo-dist-bin →
      6.18.65-gentoo-dist-bin, 9.9.9-test". Say what changes instead
      ("adds kernel 9.9.9-test", "removes kernel 9.9.9-test").
- [x] **The undo-step check trusts file dates, which can be wrong.** (#259) On
      the laptop (December 9) the image on `/boot` had the undo step
      (`lsinitrd` showed it), but bunny's saved copy of it, matched by
      contents, kept an older date than the dracut module, so every switch
      said "The boot menu's undo entry wasn't updated" and `bunny plan`
      (#251, which compares `/boot`'s date) offered nothing. Look inside the
      image instead (`lsinitrd <image> | grep bunny-rollback`), keeping the
      date check only as a fallback when `lsinitrd` isn't there. Fixed on the
      laptop for now by rebuilding the image.
- [x] **dracut can't build a startup image when bunny's console font is (#260)
      set** (laptop, December 9). dracut's `i18n` step needs `i18n_vars` on
      Gentoo, and once that's set it looks for the font under
      `/usr/share/consolefonts/`, but bunny's font is a full path in
      `/usr/local/share/consolefonts/` ("installing
      '/usr/share/consolefonts//usr/local/share/consolefonts/bunny.*'").
      Have bunny write its own dracut settings so this works (put the font
      where dracut looks, or leave `i18n` out of the image on purpose, and
      say so). The laptop has `omit_dracutmodules+=" i18n "` in
      `/etc/dracut.conf.d/i18n.conf` for now; bunny should take that over.
- [x] **`tools/bunny-vm.sh ssh` logs in as `you`** (#257) while the installed test
      VMs use `test`, and the error reads "or you isn't this VM's user".
      Remember each VM's user (or try `test` too), and word the error
      without the user name as the subject.

From the graphical install test of #230 (December 6):
- [x] **With "Show the details" open, the Restart button is pushed off the
      bottom of the done screen.** (#273) Keep Restart visible (shorten the step
      list or the panel when the details are open, or put Restart above
      the panel).

From the VM test of the December 3 PRs (December 5):
- [x] **The settings finder stops after one round.** (#236) `bunny add
      www-client/firefox-bin` in the clean VM: the first round found
      alsa-plugins `pulseaudio`; after "Trying again…", Portage wanted four
      more (freetype `harfbuzz`, libglvnd `X`, libpulse `X`, cairo `X`) and
      bunny stopped with an error instead of offering them. Keep going until
      Portage is satisfied (with a limit), then ask once with the whole list.
- [x] **Kernel options are missing from the short lists** (#258) (found December 7
      while adding `[build]`). With only `[boot] kernel_options` changed,
      `bunny status` says "1 change not applied yet: " with nothing after it,
      the saved version's description is empty, and `bunny diff` doesn't list
      them. The Guide's hardware page also still says bunny.toml can't set
      kernel options.
- [x] **"Then run `bunny switch` again"** (#265) in explanations, when the command
      was `bunny add` (or `remove`, `update`). Name the command that ran.
- [x] **"bunny.toml wasn't changed either"** (#257) right after "Added them to
      bunny.toml. Trying again…". If the added settings were taken back out,
      say so in those words.
- [x] **The first switch after `bunny import` rebuilds packages** (found December 11: the
      stage3 is built with a few releng USE flags off; `bunny install` already
      runs `emerge --newuse @world` for new installs, and the clean-install
      VM snapshot is older than that. On an existing Gentoo system the
      rebuilds are real and emerge asks first; #255 made the plan say so.) (iputils
      `filecaps`, gettext/libb2/portage-utils `openmp`, curl `http2 http3
      quic`), although import says the plan should show nothing to change.
      Find which setting import misses (profile or make.conf USE vs.
      bunny's generated package.use).
- [x] **Plurals:** (#257) "USE flags for 1 packages", "1 line(s) were tied to a
      version". Say "1 package", "1 line was".
- [x] **The admin-rights note wraps badly** (#258) in `bunny plan` as yourself
      ("To check it" / "  too, run with doas"). Wrap it like other notes.
- [x] **The L10N note in `bunny import`** (#258) says "(languages, Python or Lua
      versions)" for L10N alone. Name only what was found.
- [x] **"Repositories in your config still to be downloaded…"** (#258) stands alone
      in the plan, repeating the note above it with no package under it.
      Keep one of the two.
- [x] **"Search for it with: bunny search gui-apps/nwg-displays"** (#257): suggest
      the short name (`bunny search nwg-displays`), which finds more.
- [x] **The Wi-Fi tip after a NetworkManager switch** (#257) still gives the long
      `nmcli device wifi connect …` command. Say `bunny wifi`.
- [x] **`bunny report` says "every recorded command has been sent"** (#257) when
      nothing was ever recorded (developer mode is read from
      `/etc/bunny/bunny.toml`, so `[dev]` in another file doesn't turn it on).
      Say that nothing has been recorded, and why.
- [x] **An installed system shows "hwclock: select() to /dev/rtc … timed
      out" and "Failed to set the system clock [!!]"** at every start in the
      VM. The live USB's fix (#216) isn't in installed systems yet.
- [x] **"The binfmt-misc module needs to be loaded by the modules service or
      built in"** at every start of an installed system. Load it or turn
      the binfmt service off when nothing uses it.
- [x] **The live USB doesn't keep `/etc/os-release` as Bunny Linux**: it's
      the stage3's, so fastfetch and `cat /etc/os-release` say Gentoo.
      Write Bunny Linux's os-release in the USB build (same text as
      `bunny-release`).

From the unhappy-path tests (December 14, `daily/unhappy-paths`):
- [~] **Tests for switch and rollback when things go wrong** (from the
      outside reviews): Ctrl+C or a killed emerge, a write that fails (full
      or read-only disk), GRUB's tools failing after a GRUB update, rollback
      with /boot separate. Found and fixed in the same PR: files bunny
      manages are written whole (never half a file), and a rollback with a
      missing kept kernel file no longer leaves a new kernel with an old
      startup image.
- [x] **A write that fails while a switch writes the package files isn't
      put back.** (PR open, December 14: all the copies are taken first,
      then a failure puts everything back like a cancelled switch.) If the disk fills up while bunny writes package.use,
      package.accept_keywords, package.license or the world file, the switch
      stops with what it had already done still done: your package.use
      files moved to the backup folder, make.conf and the profile changed,
      the snapshot kept, and the error not marked "nothing changed" (so
      `bunny add` keeps its edit to the config). Each file is whole and
      backed up, so nothing is lost, but it should be put back like a
      cancelled switch. Not a one-line fix: `restore_files` reads a missing
      "before" copy as "there was none" (and removes the folder), so all the
      backups have to be taken before anything is written, then the same
      put-back as a cancel can run. Test:
      `a_full_disk_while_writing_the_package_files_puts_everything_back`
      (ignored until then).
