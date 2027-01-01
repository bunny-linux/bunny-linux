# Credits

For anyone curious what Bunny Linux is made of. This is the last page of the
Guide. Before it: the [glossary](glossary.md).

Bunny Linux is a thin layer: one config file and a tool (`bunny`) that turns
it into a working system. Almost everything you actually run was made by
other people, most of them volunteers. This page names them. If something
here is missing or wrong, please
[open an issue](https://github.com/bunny-linux/bunny-linux/issues): giving
credit is part of the project, not a courtesy.

## The system itself: Gentoo

Bunny Linux is Gentoo underneath. From
[Gentoo](https://www.gentoo.org) and its developers and contributors come:

- **Portage**, the package manager that builds and installs every program
  (`bunny` asks it what to do; it never replaces it);
- the **ebuild repository**: the recipes for every package you install;
- the **stage3**, the starting system the installer unpacks;
- the **binary packages** that make prebuilt installs fast, and the
  **distribution kernels**;
- the [Handbook](https://wiki.gentoo.org/wiki/Handbook:AMD64) and the
  [wiki](https://wiki.gentoo.org), which the Guide links to instead of
  copying (see [Reading Gentoo's docs the Bunny way](tasks/reading-gentoo-docs.md)).

Repositories you can add with `bunny` are made by their own people:
[GURU](https://wiki.gentoo.org/wiki/Project:GURU) (Gentoo's user
repository) and the others named on
[Add a repository](tasks/repositories.md).

## The idea: NixOS

The idea of describing a whole computer in one file, applying it as one
change, and going back to an earlier **generation** comes from
[NixOS](https://nixos.org) and the Nix community. Bunny Linux borrows the
idea, not the code: it does it with Portage and btrfs snapshots instead of
the Nix store ([what that means](start/the-big-idea.md)).

## Starting, booting and the disk

- [The Linux kernel](https://kernel.org) and everyone who works on it.
- [OpenRC](https://github.com/OpenRC/openrc), which starts your services.
- [GRUB](https://www.gnu.org/software/grub/) and
  [Limine](https://limine-bootloader.org), the two boot menus you can choose.
- [dracut](https://github.com/dracut-ng/dracut-ng), which builds the
  startup image that unlocks your disk.
- [btrfs](https://btrfs.readthedocs.io), whose snapshots make undo work, and
  [cryptsetup](https://gitlab.com/cryptsetup/cryptsetup) (LUKS) for
  encryption.
- Earlier versions of your files keep one an hour for a day, one a day for
  a month and one a week after that, as Apple's Time Machine does; keeping
  them in a subvolume of their own inside `/home` is how
  [snapper](https://github.com/openSUSE/snapper) does it.
- [sbctl](https://github.com/Foxboron/sbctl), for your own Secure Boot keys
  (being worked on).
- Intel's [processor microcode](https://github.com/intel/Intel-Linux-Processor-Microcode-Data-Files),
  which bunny installs on Intel computers (Gentoo's
  `sys-firmware/intel-microcode`).
- The console font: bunny's `bunny.psfu` is a copy of `eurlatgr` from
  [kbd](https://github.com/legionus/kbd) with a ⚠ drawn in, and
  `bunny-2x.psfu` is the same at double size for big screens.

## Desktops

The [desktop pages](desktops/plasma.md) set up other people's work:
[KDE Plasma](https://kde.org/plasma-desktop/),
[Hyprland](https://hypr.land),
[Mango](https://mangowm.github.io),
[Sway](https://swaywm.org) and
[Quickshell](https://quickshell.org).

[Back up your files and your config](tasks/backup.md) and `bunny backup`
copy them with
[rsync](https://rsync.samba.org), by Andrew Tridgell, Paul Mackerras and
Wayne Davison.

## The `bunny` tool

`bunny` is written in [Rust](https://www.rust-lang.org) and uses these
libraries (crates): anyhow, clap, clap_complete (the scripts that make Tab
finish bunny's commands), libc, png, roxmltree, serde, serde_json,
toml, toml_edit, and [Slint](https://slint.dev) for the graphical
installer. Their licences are checked on every change (cargo-deny).
Every day, [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) and
LLVM's [libFuzzer](https://llvm.org/docs/LibFuzzer.html) (through the
libfuzzer-sys crate) throw random configs at bunny to make sure none makes
it crash.

## The Guide and the website

- The Guide is built with [mdBook](https://github.com/rust-lang/mdBook).
- The website and the Guide use the [Geist](https://vercel.com/font) fonts
  (SIL Open Font Licence).
- [lychee](https://github.com/lycheeverse/lychee) checks every link, every
  Monday and on every change to the Guide.
- The Guide's page rules grew out of years of reading the Gentoo Handbook,
  the [Arch wiki](https://wiki.archlinux.org) and the
  [NixOS manual](https://nixos.org/manual/nixos/stable/): what worked, and
  what left the maintainer stuck.

## Games

- [Gentoo-EAC-v2-Fortnite](https://github.com/firesand/Gentoo-EAC-v2-Fortnite)
  by firesand (MIT licence): the scripts behind
  [Play Fortnite](tasks/fortnite.md), and the helper that runs Epic's
  anti-cheat service on OpenRC.
- [CachyOS](https://cachyos.org): the signed kernel, NVIDIA modules and boot
  manager that page uses.
- [rizitis](https://github.com/nater1983/Gentoo-EAC-v2-Fortnite/pull/3), who
  brought firesand's work to Slackware with nater1983: the memory limit that
  stops Fortnite from closing when you leave a match.
- The projects firesand's work builds on:
  [EACv2-Void-Linux](https://github.com/kawaiiepic/EACv2-Void-Linux),
  [cachy-arch](https://github.com/vylness/cachy-arch) and
  [chaotic-cx/nyx](https://github.com/chaotic-cx/nyx).
- [asus-linux](https://gitlab.com/asus-linux/asusctl) (asusctl) and the Linux
  kernel's ASUS keyboard driver: they worked out how these keyboards are
  spoken to, which the
  [Zephyrus G16's keyboard light fix](hardware/asus-rog-zephyrus-g16-gu605cm.md)
  relies on.

## How it was made

Bunny Linux is designed by its maintainer. Most of the code, tests and
pages were written with [Claude](https://www.anthropic.com/claude), Anthropic's AI, and
every change is tested in a virtual machine before it counts as working
(the [README](https://github.com/bunny-linux/bunny-linux#about-ai) says
why it was made this way, and how the maintainer would like that to
change).

Outside reviews of the design came from other AIs: ChatGPT and Gemini, and
debates on [Duck.ai](https://duck.ai).

## The logo

The bunny logo, a Netherland Dwarf rabbit mid-hop, was hand-drawn by
**Nataliia Fedorova** in December 2026. The files are in the repository's
`branding/logo` folder.

## You

Everyone who tries Bunny Linux, reports what confused them, or
[helps test](start/helping-test.md). Testers who'd like to be named will be
listed here.

## Adding to this page

When Bunny Linux starts using something new (a program it sets up, a
library, a font, an idea taken from somewhere), it gets a line here in the
same change.
