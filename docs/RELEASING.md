# Releasing bunny

A release is a version tag (`v0.1.0`) on `main`. Pushing the tag makes GitHub
build bunny and publish a release with the binary attached. Nothing else is
manual.

## When

When a few features have piled up **and** have run on a real machine for a
while, not on every merge. Versions follow semantic versioning: while bunny is
0.x, bump the minor version (`0.1.0` → `0.2.0`) for new features or changed
behaviour, and the patch version (`0.2.0` → `0.2.1`) for fixes only.

## Two version numbers

Bunny Linux (the distro, the live USB image) and bunny (the tool) each have
their own number, and they count separately: Bunny Linux 0.1 alpha shipped
with bunny 0.2.0. Both follow the same rule (decided December 13, 2026):

- **Fixes only** bump the last number. Every new USB image with fixes gets
  a new Bunny Linux number (`0.1` → `0.1.1` → `0.1.2`), so anyone can tell
  which image they have, and a bug report says exactly what's running. A
  fix-only bunny release goes `0.2.0` → `0.2.1`.
- **New features** bump the middle number: Bunny Linux `0.2`, bunny `0.3.0`.
- A serious bug (the system doesn't start, data loss) gets its fix-only
  release right away, even in the middle of the two-week cycle (see the
  roadmap).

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
     the image with `tools/build-iso.sh` and boots it in QEMU first; if it
     doesn't start, nothing is attached.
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

## An outside review at each milestone

The maintainer's rule (December 16, 2026): at every milestone (a release,
and any big piece that's finished, such as Secure Boot working or Binky on
Bunny), other AIs review it before or right after it ships. It happens in a
live session, in the maintainer's browser, on [Duck.ai](https://duck.ai)
with Web Search turned on (it can open public pages):

1. **The docs:** give the links to the Guide pages that changed (the
   published ones, `https://bunny-linux.github.io/bunny-linux/guide/…`).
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
