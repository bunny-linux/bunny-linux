<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="branding/logo/web/bunny-full-white-640.png">
    <img src="branding/logo/web/bunny-full-black-640.png" alt="The Bunny Linux logo: a hand-drawn rabbit mid-hop, eyes closed and smiling" width="260">
  </picture>
</p>

# Bunny Linux

A Gentoo-based operating system with NixOS-style reproducibility and a
polished, quiet experience from power button to desktop.

- **Gentoo underneath:** OpenRC, USE flags, compile what you want.
- **One file describes your machine:** `bunny.toml` + a lockfile. Copy them to
  another computer and get the same system.
- **Rollback:** every change is a generation you can boot back into.
- **Errors in plain English:** with suggested fixes instead of raw emerge output.

**Community:** come say hi on the
**[Bunny Linux server on Fluxer](https://fluxer.gg/lsOH4EAo)**. Help,
questions, sharing setups, and working on Bunny together. News and progress
are on [Mastodon](https://mastodon.social/@bunnylinux),
[Bluesky](https://bsky.app/profile/bunnylinux.org) and
[X](https://x.com/bunnylinuxorg).

> **Status: 0.2 alpha** (December 28, 2026), with bunny 0.3.0. It installs
> from its own USB (in the terminal; a graphical installer comes back
> later) and runs day to day on the maintainer's laptop. It's young: try it
> in a VM or on a spare computer first. Download it from the
> [Releases page](https://github.com/bunny-linux/bunny-linux/releases/latest),
> and see the [Guide](https://bunnylinux.org/guide/start/installing.html)
> to install it.

## Why I'm making Bunny Linux

I've used Linux since I was 18, about eight years now. In that time I've
taken inspiration from almost every distro I've tried, because each one
solves a problem the others don't. I've never had all of them in one place.

The closest I've come is Gentoo. It's stable and rolling at the same time,
which I prefer to Arch's bleeding edge. Its deep customization is fun, and
it has real benefits too, even when a tweak only gives you a few percent.
What it doesn't have is what NixOS has: describing your system once and
getting it back on another machine. Even when the hardware is different, the
little details I've tailored are the ones I want everywhere. They're my own
little ecosystem, and I want to take it with me.

So Bunny Linux is Gentoo, described in one file the way NixOS does it. It
runs on OpenRC because I don't want systemd forced on me, though I'd love
the freedom to choose it for the programs that need it.

### About AI

I'll be honest about this, because you'd see it in the history anyway: I
don't code, and coding isn't really what interests me. Bunny's tool was
built with AI. I had an idea, and I wanted to make my own attempt at it and
test it myself. I know it isn't the only one of its kind.

That doesn't sit easily with me. I'm an artist, and I'd love to make a
living from art. I don't like how AI is taking that chance away from so
many people, me included. So I understand why programmers care about code
written by people, and I respect anyone who skips this project because of
how it was made.

Here's how I think about it. Bunny is a skeleton that holds together work
made by people, starting with Gentoo, which doesn't accept AI-written
contributions. The skeleton is the part AI built. Bunny's art isn't:
the logo was hand-drawn by an artist, Nataliia Fedorova, not generated, and
the rest of Bunny's art will be made by people too.

I don't want vibe coding to stay Bunny's identity. You're welcome to use AI
in what you contribute; I'm not against it. But I'd love experienced people
to join, review, rewrite and make it their own, so that over time it stops
being a project an AI wrote and becomes one a community made.

### Looking for people

More than anything, I'd love a community of people who just want to see
something grow. You don't need to code: trying it, telling me what confused
you, improving the Guide or making art all help. I'd love to get to know you
and learn from you too.

If that sounds like you, come say hi.

— sudonikki

## Progress

| Phase | Status |
|---|---|
| 1. Read a system (`import`, `check`, `plan`) | ✅ Done |
| 2. Change a system (`switch`) | ✅ Done |
| 3. Undo (`generations`, `rollback`, `clean`, boot menu) | ✅ Done |
| 4. Same system everywhere (lockfile) | ✅ Done |
| 5. Understandable errors | ✅ Done |
| 6. Fast installs (package cache) | 🟨 Gentoo's ready-made packages are used by default (minutes, not hours); Bunny's own cache and `bunny serve` (share one machine's builds with another) are next |
| 7. Installing Bunny Linux (installer, ISO) | 🟨 Works in the VM and on real hardware: live USB with the terminal installer (the graphical one comes back later) |
| 8. Security | 🟨 Private security reports, a dependency check on every change, signed downloads, and Secure Boot with your own keys (GRUB only, tested in a VM so far) |
| 9. The look (boot animation, GRUB, login) | ⬜ |

Version 1 (phases 1–5) is done. 0.2 alpha came out on December 28, 2026:
write your config first and install from it, Limine next to GRUB, and a check
at every start ([what's new](https://bunnylinux.org/news.html)). Next are
fixes, then copies of your own files, and the graphical installer in 0.3. The plan is in
[issue #321](https://github.com/bunny-linux/bunny-linux/issues/321) and the
full to-do list in the [roadmap](docs/ROADMAP.md).

## Someday

Bunny Linux is built on Gentoo, and Gentoo does the heavy lifting. Little by
little, I'd like it to stand on its own feet:

1. Keep a clear list of every Gentoo package Bunny changes, and why.
2. Publish Bunny's own tested copy of Gentoo's packages.
3. Have Bunny's own default settings.
4. Keep Bunny's own small fixes on top, and send Gentoo the ones that help
   everyone.
5. Become its own distribution, but only if enough people want to help carry
   it.
6. One day, install finished packages without needing Portage on your
   computer.

This is a dream, not a promise. There are no dates. The details are in the
[design](docs/DESIGN.md#relationship-to-gentoo-towards-a-fork-one-step-at-a-time).

## Documentation

- **[Changelog](CHANGELOG.md)** and **[how releases work](docs/RELEASING.md)**.
- **[Security](SECURITY.md)**: how to report a security problem privately,
  and which versions get fixes.
- **[The Bunny Linux Guide](https://bunnylinux.org/guide/)**: how to use
  bunny, from first steps to every setting. Source in `docs/guide/`.

- [Design](docs/DESIGN.md): what Bunny Linux is, every decision so far, and the
  version 1 scope.
- [Roadmap](docs/ROADMAP.md): what's done and what's next.
- [Helping with Bunny Linux](CONTRIBUTING.md): ways to help (most of them
  aren't code) and where to start.
- [How it's put together](docs/ARCHITECTURE.md): a map of the code, how to
  run the tests and the VM, and the rules.
- [Where bunny changes the system as root](docs/ROOT-PATHS.md): the map for
  reviewers, with each part's safety net.
- [Tested on](docs/guide/src/reference/tested-hardware.md): every computer
  Bunny Linux has been installed on, and what works there.
- [How the project is run](GOVERNANCE.md): who decides, and how to become a
  reviewer or maintainer.

## Building `bunny`

```sh
cargo build --release
./target/release/bunny --help
```

Try it against the example config (read-only, changes nothing):

```sh
./target/release/bunny check examples/bunny.toml
./target/release/bunny plan examples/bunny.toml
```

## Testing in a VM

```sh
tools/bunny-vm.sh run path/to/gentoo-install.iso
```

The VM has UEFI, Secure Boot (in Setup Mode), a TPM 2.0 chip and 3D graphics.
The Guide's [Testing in a virtual machine](https://bunnylinux.org/guide/reference/testing-in-a-vm.html)
page has the whole setup: installing Gentoo in it, snapshots, trying the
live USB, and testing a build of bunny.

## How it's made

Bunny Linux is designed by its maintainer and largely written with AI
assistance; [the maintainer's note](#why-im-making-bunny-linux) says why, and how they'd
like that to change. Everything is tested in a VM before it's considered
working.

## Credits

Bunny Linux is a thin layer over other people's work: Gentoo (Portage, its
packages, the Handbook and wiki), the idea of NixOS, OpenRC, the boot tools,
the desktops it sets up, and the libraries `bunny` is built from. The
Guide's [Credits](https://bunnylinux.org/guide/credits.html)
page names them all.

## Licence

GPL-3.0. See [LICENSE](LICENSE).
