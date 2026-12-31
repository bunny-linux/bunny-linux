# Releasing bunny

A release is a version tag (`v0.1.0`) on `main`. Pushing the tag makes GitHub
build bunny and publish a release with the binary attached. Nothing else is
manual.

## When

When a few features have piled up **and** have run on a real machine for a
while, not on every merge. Versions follow semantic versioning: while bunny is
0.x, bump the minor version (`0.1.0` → `0.2.0`) for new features or changed
behaviour, and the patch version (`0.2.0` → `0.2.1`) for fixes only.

## A small release after every fixes week

Decided December 30, 2026, so people testing Bunny Linux get a fix within
days instead of waiting for the next big release. At the end of every fixes
week there's a small release with that week's fixes and a fresh USB image:
Bunny Linux 0.2 → 0.2.1 → 0.2.2, bunny 0.3.0 → 0.3.1 → 0.3.2.

- **Only fixes.** `main` also holds new features that landed since the last
  big release, so a small release isn't made from `main`. It's made from a
  branch that starts at the last release's tag (`fixes/0.3` from `v0.3.0`)
  and gets the fixes copied onto it (`git cherry-pick -x <commit>`), oldest
  first. The branch stays for the next small release.
- **What counts as a fix:** something that was broken in the released
  version, or wrong in the Guide. A fix for a feature that isn't released
  yet stays on `main`. A fix that needs a new feature to work waits too: say
  so in the release PR.
- **A fix lands on `main` first**, with its test, and is copied from there.
  Never the other way round, or the next big release loses it.
- **Tested like any release:** every VM test that belongs to the released
  version, on the branch's own build (not `main`'s result), plus the walk on
  real hardware below, at least steps 1 to 3.
- **Nothing to fix? No release.** Skip it and say so, no empty versions.
- **The changelog:** the fixes move from `## [Unreleased]` into the small
  version's own section, on `main` as well.
- **News:** a short entry, what's fixed and who should update. Known
  problems that remain are named.
- Tagging and publishing stay with the maintainer, as for every release.

New features come in the big releases (Bunny Linux 0.3, bunny 0.4.0), when
they're ready, not on a fixed date.

### A hotfix: right away, whatever week it is

Decided December 30, 2026. Three kinds of problems don't wait for the end of
a fixes week:

1. **Security:** someone could get into a computer, or get more rights on it,
   because of something Bunny does.
2. **Data loss:** files, or the way back to an earlier version, get lost.
3. **It doesn't start or install:** a computer doesn't start any more, or a
   new install doesn't finish.

Everything else waits for the small release, however annoying. A hotfix is
made the same way, from the same branch, with **only that one fix** in it,
and takes the next small number. What it doesn't skip: a test that fails
without the fix and passes with it, and the tests for installing, undoing and
restarting. What it does skip: waiting for other fixes. A new USB image comes
with it when the problem is in installing or starting. If there's a way
around the problem, it goes on the News page and in the release's known
problems right away, before the fix is ready.

## Two version numbers

Bunny Linux (the distro, the live USB image) and bunny (the tool) each have
their own number, and they count separately: Bunny Linux 0.1 alpha shipped
with bunny 0.2.0. Both follow the same rule (decided December 13, 2026):

- **Fixes only** bump the last number. Every new USB image with fixes gets
  a new Bunny Linux number (`0.1` → `0.1.1` → `0.1.2`), so anyone can tell
  which image they have, and a bug report says exactly what's running. A
  fix-only bunny release goes `0.2.0` → `0.2.1`.
- **New features** bump the middle number: Bunny Linux `0.2`, bunny `0.3.0`.
- A serious bug (security, data loss, a system that doesn't start or
  install) gets its fix-only release right away, even in the middle of the
  two-week cycle (see "A hotfix" above).

A new Bunny Linux number means changing `tools/iso/distro-version`
(`0.1 alpha` → `0.1.1 alpha`) in the release PR. A bunny-only fix (no new
image needed) leaves it alone. Release notes name both: "Bunny Linux 0.1.1
alpha (bunny 0.2.1)".

## Steps

1. On a branch `release/v0.2.0`:
   - Set `version = "0.2.0"` in the top-level `Cargo.toml` (under
     `[workspace.package]`), then run `cargo build` so `Cargo.lock` updates.
   - If this release brings a new USB image, set the new Bunny Linux
     number in `tools/iso/distro-version` (see "Two version numbers").
   - In `CHANGELOG.md`, rename `## [Unreleased]` to `## [0.2.0] - <date>`
     (dates as `2026-11-30`) and add a new empty `## [Unreleased]` above it.
   - **The Guide matches the release** (decided December 15, 2026): every
     new feature in the changelog has its Guide page or section; planned
     things are still marked planned; this cycle's Guide section review
     (week 2) is done. For a bigger version (0.2, 0.3…), also the
     maintainer's newcomer read-through and a review by a separate agent
     that hasn't seen the code.
   - **The News page has its entry** (`site/news.html`, newest first): the
     maintainer's words, up to five new things, and the known problems. It
     goes live after the release is out, not before.
     Something new always gets its own story there; an older story is only
     changed to correct it.
   - **The VM tests of main pass** on the build being released: the
     latest comment on the issue "Automated VM tests of main" is for that
     commit and has no FAIL. If main moved since, run it by hand (Actions →
     "VM tests of main" → Run workflow) and wait for its comment.
   - **The real-hardware walk is done** (see "On real hardware before a
     release" below), on the build being released.
2. Open a PR titled "Release v0.2.0" and merge it once the checks pass.
3. Tag `main` and push the tag. The commands are for the maintainer's machine:

   ```sh
   git checkout main && git pull
   git tag -a v0.2.0 -m "bunny 0.2.0"
   git push origin v0.2.0
   ```

4. Watch **Actions → Release**. When it's done, the release is on the
   repository's **Releases** page, with:
   - `bunny-x86_64-linux`: one file that runs on any x86-64 Linux
     (statically linked, so it doesn't depend on the system's libraries)
   - `bunny-x86_64-linux.sha256`: its checksum
   - the release notes, taken from that version's section of
     `CHANGELOG.md`
   - a few minutes later, from **Actions → ISO**: the live USB image
     `bunny-linux-<distro version>-x86_64.iso` and its `.sha256`. The
     image is named after Bunny Linux's own version, from
     `tools/iso/distro-version` (`0.1 alpha` →
     `bunny-linux-0.1-alpha-x86_64.iso`), not the bunny tool's tag; change
     that file before tagging a new Bunny Linux version. The same text goes
     in the image's `/etc/os-release`. That workflow builds
     the image with `tools/build-iso.sh` and boots it in QEMU first (the
     first menu entry, then the run-from-memory one); if it doesn't start,
     nothing is attached. Before building, `tools/iso/menu-check.sh` checks
     the boot menu: titles short enough for an 80-column screen (60
     characters at most), every entry pointing at the USB, the first entry
     starting Linux, a run-from-memory entry (`rd.live.ram=1`). Run it
     yourself after changing `tools/iso/grub.cfg`; `--self-test` shows it
     refusing broken menus.
   - `bunny-<version>-source.tar.xz`: bunny's source with the Rust crates
     it uses (only bunny's, not the graphical installer's), checked to build
     with nothing downloaded. `app-admin/bunny` in the overlay compiles a
     release from it. For a release made before this file existed, run
     **Actions → Release → Run workflow** with the tag (e.g. `v0.2.0`): it
     adds the file to that release.
   - **Signatures.** Both workflows sign what they publish (the binary, and
     the image for releases and the Preview) with GitHub's keyless
     **attestations** (`actions/attest-build-provenance`, Sigstore). There's
     no key to keep or lose: GitHub records in a public log that this file
     came from this repository's workflow at this commit. They're listed
     under the repository's **Attestations** (Actions tab). Check one with
     `gh attestation verify <file> --repo bunny-linux/bunny-linux`.

If the tag doesn't match the version in `Cargo.toml`, or `CHANGELOG.md` has no
section for it, the release stops before publishing anything and says which.

## On real hardware before a release

Decided December 17, 2026, after the outside review of the testing plan
(GPT-6 and Mistral on Duck.ai): the VM tests and the check bunny runs at
every start can't see what happens when real hardware changes state. On
December 16 a laptop crashed about ten seconds after its charger was pulled,
long after a clean start.

Once per release, on a real computer running the build that's about to be
released (for the maintainer: the laptop), about ten minutes. After each
step, run the collector and note anything that isn't `✓`:

```sh
doas bunny status
```

As root it also reads the kernel's log: a crash kept from an earlier start,
a hardware error, firmware that didn't load.

1. **A cold start:** turn the computer off completely, then on. Collector.
2. **A restart:** `doas reboot`. Collector.
3. **Sleep and wake:** close the lid (or `loginctl suspend`), wait a
   minute, wake it. Check the screen, Wi-Fi and sound came back. Collector.
4. **The charger, on a laptop:** with a program open, pull the charger,
   wait a minute, plug it back in, wait a minute. Collector.
5. **A second screen,** if there is one to hand: plug it in, unplug it.
   Collector.

Steps 3 to 5 are done by hand on purpose: nothing switches a daily
computer's power by itself. A finding becomes a fix before the release, or
a line under "Known issues" in the release notes saying what it is and how
to live with it. Note in the release PR which computer the walk was done on.

What this doesn't prove: other hardware. It's one computer; the Guide's
"Tested hardware" page says which.

## An outside review at each milestone

The maintainer's rule (December 16, 2026): at every milestone (a release,
and any big piece that's finished, such as Secure Boot working or Binky on
Bunny), other AIs review it before or right after it ships. It happens in a
live session, in the maintainer's browser, on [Duck.ai](https://duck.ai)
with Web Search turned on (it can open public pages):

1. **The docs:** give the links to the Guide pages that changed (the
   published ones, `https://bunnylinux.org/guide/…`).
2. **The code:** give GitHub links to the changed files
   (`https://github.com/bunny-linux/bunny-linux/blob/main/…`; it can't open
   `raw.githubusercontent.com` links) and ask for real bugs and wrong
   assumptions first, no style notes. Small files and the risky parts
   (`tools/root-paths.list`) first: the free limits are per day.
3. **A debate:** argue back with facts, then agree a conclusion; use its
   "2nd Opinion" for a second model.
4. Findings that hold up go on the roadmap (one PR), and the maintainer gets
   the conclusion and the feedback in plain words.

## Installing a release

```sh
curl -LO https://github.com/bunny-linux/bunny-linux/releases/latest/download/bunny-x86_64-linux
curl -LO https://github.com/bunny-linux/bunny-linux/releases/latest/download/bunny-x86_64-linux.sha256
sha256sum -c bunny-x86_64-linux.sha256
gh attestation verify bunny-x86_64-linux --repo bunny-linux/bunny-linux
doas install -m 755 bunny-x86_64-linux /usr/local/bin/bunny
```

With the Bunny Linux overlay, `app-admin/bunny-bin` (ready-made) and
`app-admin/bunny` (compiled from the source tarball) install a release with
`emerge` instead (the Guide's "Getting bunny" page). Their ebuilds name the
version (`bunny-bin-0.2.0.ebuild`, `bunny-0.2.0.ebuild`), so a new release
needs both copied to the new version in `bunny-overlay`, with their
`Manifest` lines (`DIST <file> <size> BLAKE2B <hash> SHA512 <hash>`).

**Tab completion, from the first release with `bunny completions`:** both
ebuilds also install the shells' completion files, so Tab works with no
line in `~/.bashrc` (bash needs `app-shells/bash-completion` to load it;
zsh and fish load theirs by themselves). Add `inherit shell-completion`
(next to `cargo` in `app-admin/bunny`) and, at the end of `src_install`:

```sh
	local bunny="${ED}/usr/bin/bunny"
	"${bunny}" completions bash > bunny.bash || die
	"${bunny}" completions zsh > _bunny || die
	"${bunny}" completions fish > bunny.fish || die
	newbashcomp bunny.bash bunny
	dozshcomp _bunny
	dofishcomp bunny.fish
```

Then the Guide's three "Finish bunny's commands with Tab" pages change
their "It isn't set up for you yet" line to say which version does it.

## Trying the live USB image without releasing

The ISO workflow also runs on pull requests that change the image
(`tools/build-iso.sh`, `tools/iso/`), and from **Actions → ISO → Run
workflow**. The ISO is kept for 7 days as a download on the run's page
(`bunny-linux-preview`). Preview images are named after the day they're
built (`bunny-linux-preview-2026-12-12-x86_64.iso`, and
`VERSION="preview 2026-12-12"` in `/etc/os-release`); the Preview release's
page (`releases/tag/preview`) is the fixed link to the newest one. To build
it yourself:

```sh
doas env PREVIEW=1 tools/build-iso.sh target/x86_64-unknown-linux-musl/release/bunny
tools/bunny-vm.sh run bunny-linux-preview-*-x86_64.iso
```

Without `PREVIEW=1` it's a release image (`bunny-linux-0.1-alpha-x86_64.iso`);
`DISTRO_VERSION="…"` sets the version by hand.

## Trying the release build without releasing

The release workflow also runs on pull requests that change it, and from
**Actions → Release → Run workflow**: it builds the binary and the notes and
keeps them as a workflow artifact, without publishing anything.

## The rolling preview

Between releases, testers get the **Preview** pre-release (tag `preview`):
the ISO workflow rebuilds the live USB image whenever a push to `main`
changes something in it (the image's scripts, bunny or the installer), checks
that it starts, and replaces the Preview with it (deleted and made again, so
its tag moves to that commit). Preview images record installs (developer
mode), which its release notes say. Tagged releases (`v0.1.0`, …) are
separate and never touched by this.
