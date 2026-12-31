# Working on Bunny Linux

Read `docs/DESIGN.md` first. It is the source of truth; update it when a
decision changes. `docs/ROADMAP.md` is the to-do list.

## Rules

- **Version 1 scope only** unless the maintainer asks otherwise (see
  "Version 1 scope" in the design doc).
- **OpenRC only.** Keep init-system code behind the `InitSystem` trait.
- **Safety:** bunny runs as root. Anything that writes to a system must accept
  `--root` so it can be tested against a fake root, and must show a preview
  before destructive changes. Never touch disks outside of install.
  One planned exception (the maintainer, December 23): setting up a second
  drive, for backups or with the drive tool, by the rules in the roadmap's
  "Your files, back in time" and "A simple drive tool". Never the drive the
  system runs from.
- **Review gates for the risky parts:** a PR that changes a hotspot
  (`tools/root-paths.list`: disk selection and confirmation, `[files]` path
  checks, boot code and boot menus, rollback, the release workflows) needs,
  in the same PR: a VM test of the failure case (a `# failure case:` line
  in `tests/vm/<branch>.sh`, not only the happy path), the reviewer
  checklist from `docs/ROOT-PATHS.md` ticked and answered in the description
  (`tools/root-path-check.sh --checklist` prints it), and the label
  `root-path`. The "Root paths" check says what's missing. Never weaken the
  list or the check on a daily branch without saying so plainly in the PR.
- **Never work around an anti-cheat** (the maintainer, December 27).
  Bunny Linux makes the supported way work on OpenRC: it may adapt how a
  company's own, unchanged program is started, nothing more. Never hide,
  change or fake anything the anti-cheat checks (the kernel, its
  signatures, Secure Boot, the TPM, the IOMMU, loaded drivers), never patch
  the game or its anti-cheat, and never word code, messages or pages as if
  we did. If a check fails, say so and stop. When it isn't clear which side
  of the line something is on, ask the maintainer first.
- **Plain English:** user-facing messages explain what happened and what to do.
  Never print raw tool output as the only explanation.
- **Commands for the maintainer use `doas`, not `sudo`.**
- **No personal information** in the repo: no real usernames, hostnames, emails
  or paths from the maintainer's machines, even as examples. Use `you`,
  `desktop`, `laptop`.
- **The privacy page is a promise** (`docs/guide/src/privacy.md`). A PR that
  makes bunny, an ISO or the website contact a new server, send something
  new, or load something from elsewhere updates that page in the same PR.
  Nothing about a person or their computer is ever sent unless they turned
  it on.
- **Licence:** GPL-3.0 for this repo. Ebuilds in the overlay are GPL-2.
- **Credit where it's due:** when Bunny Linux starts using something new (a
  program it sets up, a library, a font, a file or an idea taken from
  somewhere), the same PR adds a line to the Guide's Credits page
  (`docs/guide/src/credits.md`).

## The Guide

- `docs/guide/` is the user guide (mdBook). **Any change to what a command
  does or prints updates the matching guide page in the same PR.**
- "Start here" and "Everyday tasks" pages: plain words, one task per page,
  copy-paste commands, written for an experienced Linux user new to Gentoo's
  and NixOS's ideas. "Going further": exact behaviour and every option.
- Describe what bunny does today; mark planned things as planned.
- Teach, never assume: every step is copy-paste with what it does and what
  you should see; explain new words where they first appear; when there's
  a choice (which desktop), give each option its own full recipe.
- Every recipe checks what a minimal Bunny system doesn't have: global USE
  flags its profile leaves off (`wayland`, `X`, `pipewire`, `dbus`,
  `vulkan`…), firmware, services, groups, a second repository, testing
  keywords, rebuilds after kernel updates (`dist-kernel`). Test it on a
  fresh install, not on a system that already has them, and put each one
  in the recipe (or make bunny do it) before it bites someone. Real errors
  that come from a missing one go in an "If you see this" box, with the
  exact message and the fix.
- Page rules (the maintainer, December 15; from the Gentoo Handbook's
  problems):
  - **One path per page.** A choice is a fork: "Using GRUB? → this page.
    Limine? → that page." Never two instructions that don't go together on
    one page (dracut and ugrd, GRUB and Limine, OpenRC and systemd).
  - **Optional steps say what skipping them costs**, and link to where to go
    next. Never call a required step optional.
  - **Warnings go in a box** (`> **Warning:**` or "If you see this"), never
    in the middle of a paragraph.
  - **Every page starts with where you are**: one line saying who the page is
    for, what comes before it and what comes after: `*For <who>. Before
    this: <page>. After this: <page>.*` right under the title, in Start
    here, Your desktop, Everyday tasks and Computer Hardware (`tools/guide-where-you-are.sh`
    checks it, and so does the Guide's check on every PR).
  - **Say where each command runs**: "On the live USB", "On your new system",
    "As your user". Never leave the reader guessing which machine.
  - **OpenRC-only steps go in their own marked block**, so adding another
    init system later is a cut, not a rewrite.
  - **Show the result first**: a long page opens with what you'll have at
    the end.
- Never assume (the maintainer, December 15; from years of the Arch wiki:
  thorough, but it assumes you already understand):
  - **Never cut an explanation to save space.** Someone who knows it skips
    it; someone who doesn't is stuck without it.
  - **Layer every page:** one line saying what this is, then the block to
    paste, then the why underneath. Short on top, complete underneath, so
    experts grab the blocks and newcomers read on.
  - **Pages are for jobs, not tools.** "Share your screen", not
    "xdg-desktop-portal". Everything the job needs is on that page, even
    the pieces that belong to other tools (a portal, a chooser, an
    environment variable, a service). When no tool's docs own a job, the
    Guide does.
  - **Before a fork, one short overview page** saying where that piece sits
    in the system and how it ties in ("the startup image unlocks your disk
    before anything else runs"), then one page per route (dracut, ugrd).
  - **Say what it can't do.** Every page says what doesn't work, what needs
    extra setup, and what isn't possible yet, with a command to check your
    own system. "Not possible yet" is an answer; guessing for a week isn't.
  - **When upstream docs are out of date, say what's true now**, with the
    version it changed in, and link the upstream page anyway.
- Three more rules (the maintainer, December 20; from a review of the Guide
  by two other AIs):
  - **Every change ends with a check that it worked**: the command, and what
    a good result looks like (usually `bunny status` all ✓, or the program
    starting).
  - **Every page says which bunny it was last checked with**, in its last
    line: "Last checked with bunny 0.3.0." A page that changes what a
    command does or prints updates it.
  - **Placeholders are always marked** as `<your disk>`, `<package>`, never a
    real-looking value someone could paste as it is, and the text says what
    to put there.
- Check it builds: `mdbook build docs/guide`.

## Code

- Rust workspace; the CLI lives in `crates/bunny`.
- `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` must pass.
- Prefer small modules with unit tests over large untested ones.
- Changes people would notice get a line under `## [Unreleased]` in
  `CHANGELOG.md`, in plain words. Releases: `docs/RELEASING.md`.

## Daily work sessions

- Work on the first unchecked, unblocked item in `docs/ROADMAP.md`.
- One branch and one pull request per item (`daily/<short-name>`). Never push
  to `main` and never merge; the maintainer tests in the VM and merges.
- **The limit on open daily PRs: ten in a building week (week 1 of the cycle
  below), five in a fixes week (week 2)** (the maintainer, December 29). At
  the limit, don't start a new item: help an open PR along instead. The weeks
  run Monday to Sunday: December 28 to January 3 is a building week,
  January 4 to 10 a fixes week, and so on in turns, unless `docs/ROADMAP.md`
  gives other dates.
- **After 0.2: quality before speed** (the maintainer, December 22: "if that
  means we have to slow down on features, that's fine, so long as it all
  comes out stable"). In practice:
  - A new feature or a new choice counts as done only with its own VM test
    (the failure case too, not only the happy path) and its Guide page.
    Without both, it stays open.
  - Fixes, a FAIL on `main` and anything the maintainer couldn't follow come
    before new items.
  - Week 1 of a cycle may go to cleanup instead: the same behaviour with less
    code, proven by the full nightly run of `main` before and after. Rollback,
    the boot code and the installer's disk steps are trimmed last, one small
    PR at a time.
  - Gentoo's flexibility keeps growing, slowly: one tested choice at a time
    (after-alpha items 16 and 17 and the Choices page's "Not yet" lines).
  - **Less code for the same result, readable by a person without an AI**
    (the maintainer, December 22). Readable first, then as little code as
    it takes: prefer the shorter way when it does the same thing, the tests
    still pass and it's no harder to follow. The test: someone who knows
    Rust could follow it without an AI explaining it. Write for someone reading the code
    on GitHub with no help: plain names, small functions that do one thing,
    one module per job, and a comment saying *why* wherever the code alone
    can't. No clever tricks where a plain loop reads better.
- **The two-week cycle** (since 0.1 alpha; see "After alpha: a two-week
  cycle" in `docs/ROADMAP.md`):
  - **Week 1, the merge window:** the PRs waiting since the last cycle are
    tested in the VM and merged. New items can be started as usual.
  - **Week 2, fixes only:** `main` runs on the laptop and in the VMs; only
    fixes are merged. The daily task picks only fixes, from the roadmap and
    the reports.
  - **End of week 2: a small release with only fixes** (`docs/RELEASING.md`,
    "A small release after every fixes week"). New features wait for the big
    releases.
  - A serious bug (security, data loss, a system that doesn't start or
    install) is fixed and merged right away, with a hotfix release
    (`docs/RELEASING.md`, "A hotfix").
  - Keep PRs independent so they merge in any order; rebase them on `main`
    before the merge session.
- Mark the item `[~]` in the PR's copy of the roadmap.
- Every PR carries an automated VM test, `tests/vm/<branch name>.sh`
  (see `docs/VM-TESTS.md`); `tools/test-prs.sh` runs them all for the
  maintainer in one sitting. A runner labelled `bunny-vm` also runs them every
  night (and when started by hand), and leaves the result on the PR as a
  comment starting "Automated VM test". A FAIL there gets fixed before new
  work. Every night it also runs all the tests against `main` and adds the
  result to the issue "Automated VM tests of main" (label `main-test`); a
  FAIL there also gets fixed first, as a fix of its own. In the day, the
  daytime tests add their results to the issue "Daytime tests" (label
  `daytime-test`): a FAIL there that repeats or is confirmed becomes an
  item on the roadmap's fixes list; the daytime runs don't open PRs.
- Every PR description **starts with "In plain words (read this first)"**
  (the maintainer, December 22: "all of them confuse me"). Four short parts,
  no jargon, written for someone who uses Linux but doesn't know this code:
  **the problem** (a small story of what went wrong for a person), **what
  this changes**, **what you'd notice or see** (quote any new message
  exactly), and **what to check**: one or two yes/no questions the
  maintainer can answer by reading, plus whether it's safe to merge. Any
  new word gets explained the first time. The technical description follows
  below a line.
- Every PR description ends with **"How to test in the VM"**: exact commands,
  one per line, using `tools/bunny-vm.sh restore clean-install`, `put`, `ssh`,
  and saying what the output should look like. Commands that ask questions go
  on their own line.
- Keep PRs small enough to test in about 15 minutes.
- When working live with the maintainer: once they've confirmed a PR's VM
  test passed, merge it for them (squash) and update the roadmap.
