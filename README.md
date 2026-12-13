# Bunny Linux

A Gentoo-based operating system with NixOS-style reproducibility and a
polished, quiet experience from power button to desktop.

- **Gentoo underneath:** OpenRC, USE flags, compile what you want.
- **One file describes your machine:** `bunny.toml` + a lockfile. Copy them to
  another computer and get the same system.
- **Rollback:** every change is a generation you can boot back into.
- **Errors in plain English:** with suggested fixes instead of raw emerge output.

**[Why I'm making Bunny Linux](STATEMENT.md)**, a note from the maintainer,
including how AI was used to build it.

**Community:** come say hi on the
**[Bunny Linux server on Fluxer](https://fluxer.gg/lsOH4EAo)**. Help,
questions, sharing setups, and working on Bunny together.

> **Status: 0.1 alpha** (December 13, 2026), with bunny 0.2.0. It installs
> from its own USB (in the terminal; a graphical installer comes back
> later) and runs day to day on the maintainer's laptop. It's young: try it
> in a VM or on a spare computer first. Download it from the
> [Releases page](https://github.com/bunny-linux/bunny-linux/releases/latest),
> and see the [Guide](https://bunny-linux.github.io/bunny-linux/start/installing.html)
> to install it.

## Progress

| Phase | Status |
|---|---|
| 1. Read a system (`import`, `check`, `plan`) | ✅ Done |
| 2. Change a system (`switch`) | ✅ Done |
| 3. Undo (`generations`, `rollback`, `clean`, boot menu) | ✅ Done |
| 4. Same system everywhere (lockfile) | ✅ Done |
| 5. Understandable errors | ✅ Done |
| 6. Fast installs (package cache) | ⬜ |
| 7. Installing Bunny Linux (installer, ISO) | 🟨 Works in the VM and on real hardware: live USB with the terminal installer (the graphical one comes back later) |
| 8. Security | ⬜ |
| 9. The look (boot animation, GRUB, login) | ⬜ |

Version 1 (phases 1–5) is done and tested in the VM, and the live USB with
its installers works in the VM and on real hardware. Next: making everything stable on real
hardware (the "Stability first" checklist), then 0.1 alpha. Details and the
full to-do list are in the [roadmap](docs/ROADMAP.md).

## Documentation

- **[Changelog](CHANGELOG.md)** and **[how releases work](docs/RELEASING.md)**.
- **[The Bunny Linux Guide](https://bunny-linux.github.io/bunny-linux/)**: how to use
  bunny, from first steps to every setting. Source in `docs/guide/`.

- [Design](docs/DESIGN.md): what Bunny Linux is, every decision so far, and the
  version 1 scope.
- [Roadmap](docs/ROADMAP.md): what's done and what's next.
- [Helping with Bunny Linux](CONTRIBUTING.md): ways to help (most of them
  aren't code) and where to start.
- [How it's put together](docs/ARCHITECTURE.md): a map of the code, how to
  run the tests and the VM, and the rules.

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
The Guide's [Testing in a virtual machine](https://bunny-linux.github.io/bunny-linux/reference/testing-in-a-vm.html)
page has the whole setup: installing Gentoo in it, snapshots, trying the
live USB, and testing a build of bunny.

## How it's made

Bunny Linux is designed by its maintainer and largely written with AI
assistance; [the maintainer's note](STATEMENT.md) says why, and how they'd
like that to change. Everything is tested in a VM before it's considered
working.

## Licence

GPL-3.0. See [LICENSE](LICENSE).
