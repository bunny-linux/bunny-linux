# bunny install, in detail

`bunny install` puts Bunny Linux on a computer: it erases a disk, makes
[the Bunny Linux disk layout](disk-layout.md) on it, and installs a
minimal system. It runs from a live USB.

> Step by step, for a first install: [Install Bunny Linux](../start/installing.md).
> This page has every option and exactly what happens. `bunny install` runs
> from the Bunny Linux live USB (it also works from Gentoo's minimal install
> USB, with the `bunny` file copied onto it).

## What you get

- The disk layout: a 2 GB EFI partition mounted at `/boot`, and the rest
  encrypted (LUKS2) with btrfs subvolumes for the system, your files, logs,
  caches, build space and generations.
- A minimal system: OpenRC, Gentoo's prebuilt kernel (`gentoo-kernel-bin`)
  and firmware, GRUB, networking (`dhcpcd` for Ethernet; `iwd` for Wi-Fi,
  started at boot on a computer that has Wi-Fi, from its host file), a
  system log, `sudo`, `git`, kitty's terminal type (so SSH from kitty
  works), and bunny itself, as a package so `bunny update` keeps it up to
  date: `app-admin/bunny-bin` (ready-made) or, with "compile everything",
  `app-admin/bunny` (compiled from the release). Until the first switch
  installs it, the installer's own copy in `/usr/local/bin/bunny` runs;
  that switch removes the copy (it would otherwise keep running instead of
  the package's, since `/usr/local/bin` comes first).
- The Wi-Fi networks you joined on the USB, copied into the new system's
  `/var/lib/iwd` (readable by root only), so it's online at its first start.
- Your account, in the `wheel` group, with admin rights through sudo. The
  `root` account has no password (use sudo).
- Your time zone and keyboard layout. The language is US English for now.
- Your config, already applied: `/etc/bunny/bunny.toml` (a starter one, or
  yours with `--config`) and `/etc/bunny/hosts/<computer name>.toml` (see
  [Your config](#your-config) below), with its `bunny.lock`. The first
  generation is the system as installed, and the boot menu has an "Undo"
  entry after every change.
- No desktop. Adding one with bunny is the first thing to do afterwards.

## Options

| Option | What it does |
|---|---|
| `--disk <disk>` | The disk to erase, like `/dev/nvme0n1` or `nvme0n1`. Without it, bunny lists the disks and asks. |
| `--no-encrypt` | Don't encrypt. Anyone with the computer can then read the disk. |
| `--efi-size <size>` | Size of the EFI partition. Default `2G`; at least `512M`. |
| `--swap <size>` | Also make a swap file on disk of this size, like `8G`, in its own subvolume (`/swap/swapfile`), used after zram. Default: none. |
| `--no-zram` | No compressed swap in memory. By default bunny sets up zram (a `zram` service in the boot runlevel): as big as memory, up to 8 GB, used before any swap file. |
| `--hibernate` | Set up hibernation: a swapfile as big as your memory (unless `--swap` says otherwise), and the kernel settings to resume from it. |
| `--home-disk <disk>` | Use a second disk, all of it, for `/home`. It's erased too, encrypted with the same password, and unlocked at boot with a key file kept on the encrypted system (so you only type the password once). |
| `--ssh` | Start the SSH server at boot. Off by default. |
| `--config <file or repo>` | Install from your own config instead of the starter one: a `bunny.toml` file, or a git repository with `bunny.toml` at its top (`github:you/my-system` is short for `https://github.com/you/my-system`). It's fetched and checked **before** anything is erased, and followed **from the very first package**: its `[system] licenses`, `[build]` (compiling everything when `features` leaves out `"getbinpkg"`, and its `cflags`) and which of Gentoo's kernels it lists (`gentoo-kernel` or `gentoo-kernel-bin`). |
| `--mounted <folder>` | Install onto partitions you made and mounted yourself, without erasing anything. See [Installing onto your own partitions](#installing-onto-your-own-partitions). |
| `--edit` | Change the starter config **before anything is installed**, right after the questions, so the install follows your edits from the very first package (`--new-config` and `--config` in one command). Opens `--editor`'s choice, else `$EDITOR`, else nano; checks the config when you close it, and asks you to edit again if something's wrong. Answering no there stops the install before anything is erased, and the temporary file keeps your edits (`/tmp/bunny-install-config/bunny.toml`; carry on with `--config` and that file). With your own `--config`, it opens after the base system is installed, before your config is applied; answering no there puts your config back as it was before the edit, keeps your edits as `/etc/bunny/bunny.toml.edited`, and the install goes on. |
| `--new-config <file>` | Write a config to change by hand, and stop: asks your user name, the computer's name and the two software questions, writes `<file>` (with `[build]` in it when compiling everything), opens it in your editor and checks it (if a mistake is left and you answer no to "Edit it again?", it stops and the file keeps your edits and the mistake). No disk is touched and it doesn't need root. Then `bunny install --dry-run --config <file>` shows what the install will do, and `bunny install --config <file>` installs from it. Never writes over an existing file. |
| `--editor nano` or `--editor vim` | The editor for `--new-config` and `--edit` (the live USB has both). Without it: `$EDITOR`, else nano. |
| `--dry-run` | Go through the questions (not the password, since nothing is encrypted and no account is made), then show each step and what it does, without erasing or changing anything. Doesn't need root. With `--verbose` (`--dry-run --verbose`), every command and file instead, each as a `(would run)` or `(would write)` line. |
| `--recommended` | Take the recommended setup (encrypted, zram swap) without asking. |
| `--licenses <which>` | Which licences to accept: `free` (free software only; `linux-firmware` is left out), `firmware` (free software and firmware: `@FREE @BINARY-REDISTRIBUTABLE`, the default) or `all` (every licence). Asked if not given. Written to `[system] licenses` in the starter `bunny.toml`. See [Licences](../tasks/licences.md). |
| `--compile-all` | Compile everything on this computer, tuned to its CPU (`-march=native`), instead of downloading Gentoo's ready-made packages, from the very first package (the kernel too: `gentoo-kernel` instead of `gentoo-kernel-bin`). Asked if not given. Written to `[build]` in the computer's host file. |
| `--loader <menu>` | The boot menu: `grub` (the default) or `limine`. Chosen once, here: bunny doesn't move an installed system from one to the other. See [Limine](#limine) below. With `--new-config`, `--loader limine` is written into the new config (`loader = "limine"` under `[boot]`). With `--config`, a config that says `loader` decides, and a different `--loader` stops the install before anything is touched; a config that doesn't say follows `--loader`. |
| `--user <name>`, `--hostname <name>`, `--timezone <zone>`, `--keymap <layout>` | The account's answers, given instead of asked. Checked the same way, first, before the disks are listed or anything is asked: a wrong one stops with the reason (like `--user "sudo": `sudo` is the name of a command, …`), so you never confirm the erase only to be refused afterwards. |
| `--password-stdin` | Read the password as one line on standard input instead of asking. Used by the graphical installer. |
| `--yes` | Ask nothing (needs `--disk`): no typing the disk's name, the recommended answer for anything not given (free software and firmware, ready-made programs), UTC and `us` unless given, and `--user`, `--hostname` and the password (`--password-stdin`, except on a dry run) must be given. A missing one stops the install right at the start ("--yes needs --user too."). |
| `--list-disks` | Print the disks as JSON (name, path, a description, what's on them, and why one can't be used) and stop. Used by the graphical installer. |

| `--verbose` | On a real install, show everything the tools print as they run (it's kept in the log either way). With `--dry-run`, see above. |

Sizes are written like `512M`, `2G` or `1.5G`.

## Step by step

1. **Checks.** It must run as root, the USB must have started in UEFI
   mode (bunny says how to fix that if not), and the computer must be
   online: it checks that Gentoo's mirror answers, and if not, says how to
   connect and stops before asking anything, so nothing is erased. With `--config`, your config
   is fetched and checked now; if it has a mistake, bunny says what and
   stops, before touching any disk.
2. **The disk.** bunny lists the disks with their size and model. A disk
   is left out, with the reason, if it's in use: anything on it mounted (the
   USB drive you started from always is), used as swap, unlocked, or
   joined by btrfs with another drive that's mounted (`it's in use (one btrfs
   is on it and on sda1)`: unmount that one first). Disks under 20 GB and
   read-only ones are left out too.
3. **The recommended setup, or your own.** "Use the recommended setup?
   [Y/n]": Enter takes it: the disk encrypted, and swap compressed in
   memory (zram, as big as the computer's memory up to 8 GB, like Fedora),
   with no swap file on disk. `n` asks, each with the recommended answer on
   Enter: encrypt ([Y/n]), then swap: Enter for zram; a size (zram plus a
   swap file on disk, used after zram); `hibernate` (zram plus a swap file
   as big as memory, and resuming from it); or `none`. An option answers
   its question, which isn't asked: `--no-encrypt`; `--swap`,
   `--hibernate` or `--no-zram`. Given both, nothing is asked. `/home` on
   a second disk isn't asked: use `--home-disk`.
4. **The preview.** Everything on the disk that will be erased (each
   partition, its size, what it holds, like "NTFS (Windows)"), then exactly
   what you'll get, and which other disks aren't touched. If any answer
   differs from the recommended setup, the options that repeat it follow
   (like `bunny install --no-encrypt --swap 8G`). The disk isn't in them,
   since it's named differently on each computer.
5. **Confirming.** You type the disk's name (like `nvme0n1`). Anything else
   cancels, and nothing is changed.
6. **Your account.** A user name (lowercase letters, digits, `-` and `_`,
   up to 32, starting with a letter or `_`; not a command that acts on
   accounts or the whole system, like `sudo`, `doas`, `su`, `passwd` or
   `reboot`, and not one of the system's own accounts or groups, like
   `root`, `wheel`, `audio`, `video` or `users`: each is refused with the
   reason), a name for the computer, the time zone
   (like `America/Toronto`; Enter for UTC), the keyboard layout (like `us`,
   `uk` or `de`; Enter for `us`), and a password (typed twice, not shown;
   it can't be empty). Under 8 characters gets a warning that it's easy to
   guess, then the second question as usual: type it again to keep it, or
   press Enter to choose another. With encryption, the same password unlocks the
   disk.
7. **The disk.** The old partition table is cleared, and a new one written:
   the EFI partition and one for Bunny Linux. The second is encrypted
   (LUKS2) and opened as `bunny-root`, formatted as btrfs, and the
   subvolumes are created and mounted at `/mnt/bunny`.
8. **The base system.** Gentoo's newest OpenRC base system (stage3) is
   downloaded with its signature (`.asc`) and checksums (`.DIGESTS`).
   Gentoo's signature is checked first, then the SHA512 checksum, and only
   then is it unpacked. See [Gentoo's signature](#gentoos-signature) below.
9. **Settings.** bunny writes `/etc/fstab`, Portage settings (prebuilt
   packages with signatures checked), the startup image's settings (btrfs,
   encryption, hibernation), the sudo file, and copies itself in.
10. **Inside the new system** (chroot): the package list (Gentoo's
   announcements so far are marked read, since they're older than the
   system), language and time zone, the packages (plus a few of the base
   system's own, swapped for prebuilt ones with Gentoo's usual settings:
   the base system is built with some features off, see below), services (`dhcpcd`, `sysklogd`, and `sshd` with
   `--ssh`), the boot menu (GRUB, named "Bunny Linux", also at the EFI
   fallback path), the startup image, and your account.
11. **Your config.** The starter `bunny.toml` (or yours) goes in
    `/etc/bunny/`, with this computer's host file. With `--edit`, you edit
    it now.
12. **The first switch.** `bunny switch` and `bunny lock` run inside the new
    system, so it starts already matching its config: `bunny status` shows ✓.
    If the switch fails, the install still finishes (the system starts
    either way) and bunny tells you to run `sudo bunny switch` after
    restarting.
13. **Your config's history.** `/etc/bunny` becomes a git repository
    (`git init -b main`) with its own name and email for commits: your user
    name and `<user>@<computer name>.local` (a placeholder, only written on
    commits). A `.gitignore` keeps out the `/home` disk's key (`keys/`) and
    leftover copies, then everything else is committed as "As installed".
    A config from a git repository (`--config github:…`) keeps that
    repository's history instead. If this fails, the install still
    finishes; `bunny publish` starts it later.
14. **Done.** Everything is unmounted and the disk locked again. Restart,
    take out the USB drive, type your password to unlock the disk, and log in.

**What you see.** Each step prints its `==> ` heading, then `✓ Done` (with
the time, when it took 2 seconds or more). What the tools themselves print
(wipefs, mkfs, btrfs, cryptsetup, tar, grub-mkconfig, git) isn't shown: it
goes to `/var/log/bunny/<time>-install.log` on the USB, which is copied to
the same place in the new system at the end. Three things keep the screen,
because their output is the progress: the base system's download bar, the
part inside the new system (its own `==> ` headings and emerge's short
lines), and the first `bunny switch`. If a tool fails, bunny shows `✗`, the
last 12 lines it printed, and where the rest is, then says what it means.
`--verbose` shows everything as it runs, and still keeps the log.

**Why a few base packages are replaced.** Gentoo builds its base system
(stage3) with some USE flags turned off that its normal settings turn on:
curl without HTTP/2 and HTTP/3, and libb2, gettext and portage-utils without
OpenMP (the compiler it starts from can't do that yet). Left alone, the
first `bunny switch` would show them as "(rebuild)". The install updates
them from Gentoo's prebuilt packages instead, so the first switch has
nothing to rebuild.

**When something compiles anyway.** Everything the install itself puts in
comes prebuilt from Gentoo's binary host; only Bunny Linux's own packages
(`bunny-release`) are built on your computer, during the first switch. The
exception is a package Gentoo marked stable in the last few hours: Gentoo
builds the prebuilt copy after the package list already has the new
version, so an install in that window compiles that one package (zlib 1.4's
prebuilt copies appeared on November 23, 2026, the same day an install
compiled it). Nothing is wrong when this happens, it only takes longer; an
install a day later gets the prebuilt one.

If a step fails, bunny says which one and why, unmounts everything and locks
the disk again. The disk is only partly set up at that point; run
`bunny install` again and it starts over from the beginning.

On a **preview USB** (built for testing), the install is recorded (from the
terminal or the graphical installer alike), and just
before unmounting it copies the recording into your home folder in the new
system ("Keeping the recording of this install"), so `bunny report` can send
it after you restart. See
[Developer mode](developer-mode.md#recording-an-install-preview-usbs).

A preview USB also installs **bunny compiled from its newest code** (the
same code as the USB), not the last release, even when you chose ready-made
programs: a release can be older than the USB and unable to read what the
install wrote, and then every bunny command fails with "unknown field".
The computer's `hosts/<computer>.toml` ends with:

```toml
[pkg."app-admin/bunny"]
keywords = ["**"]
```

which accepts that newest version. `bunny update` keeps it up to date: it
asks the repository for the newest commit and rebuilds bunny when yours is
older (see [Update bunny itself](../start/getting-bunny.md#update-bunny-itself)).
Once a release newer than your USB is
out, remove those two lines and run `bunny update` to go back to releases.
If your own config installs the ready-made release (`app-admin/bunny-bin`),
the install stops before the first switch and says what to change: put
`app-admin/bunny` in its place, restart, and run `sudo bunny switch`.

> **If you see this:** `unknown field `loader`, expected `undo_entry` or
> `kernel_options`` (or another "unknown field") on a computer installed
> from a preview USB before December 17, 2026, its bunny is older than the
> USB. Install bunny's newest code, then make it stick:
>
> ```sh
> echo "=app-admin/bunny-9999 **" | doas tee /etc/portage/package.accept_keywords/bunny-preview
> doas mkdir -p /etc/portage/package.unmask
> echo "=app-admin/bunny-9999" | doas tee /etc/portage/package.unmask/bunny-preview
> doas emerge --ask --oneshot =app-admin/bunny-9999
> ```
>
> The first line accepts bunny's newest code (it has no version number, so
> Portage needs `**`). The unmask line lets it past bunny's own version lock
> (`/etc/portage/package.mask/zz-bunny-lock`, which holds every package at
> the version in `bunny.lock`); without it, emerge says "masked by:
> package.mask". Then add the two lines above to `/etc/bunny/bunny.toml`
> (or your `hosts/<computer>.toml`), and keep both small files until your
> next `bunny update` has recorded the new bunny in `bunny.lock`. Don't
> delete the `loader` line instead: the older bunny would then treat the
> computer as a GRUB one.

## The graphical installer

> **Not on the USB for now** (decided December 12, 2026). It couldn't join
> Wi-Fi, and an install started without a network got stuck, so the USB
> starts at the terminal until the finished installer (with Wi-Fi, in a
> later version) is ready. The program is still in the repository, and what
> follows describes it for when it comes back; `tools/build-iso.sh` adds it
> with `INSTALLER=…`.

On the live USB, the graphical installer is a window over `bunny install`:
it asks the questions, and `bunny install` checks the answers, shows the
preview and does the work. It draws straight to the screen, so while it's
open the text console underneath is in graphics mode and its keyboard is
off (otherwise every key would also land in the shell behind it).

It opens at the right size for the screen. Before the window appears, it
reads the screen's width in centimetres (from its EDID) and in pixels, and
draws everything bigger on dense screens: twice as big on a 16" 2560×1600
laptop, 1.5 times on a 15.6" 1920×1080 one, as it is on a normal monitor.
Screens that don't report their size (most VMs, some TVs) get the normal
size. To try another size, start it with `SLINT_SCALE_FACTOR=1.5`, say.

**Use the terminal instead** closes it and gives both back, so you're at
the live USB's terminal and can type straight away. After the installer
closes, for whatever reason, the live USB also runs
`bunny-installer --reset-console`, `kbd_mode -u` and `setfont` to make sure
the terminal shows text and takes typing. If the keyboard still doesn't
answer, press Ctrl+Alt+F2 for a fresh login.

## The files it writes

| File | What it is |
|---|---|
| `/etc/fstab` | Where each subvolume, the EFI partition and the swapfile are mounted. |
| `/etc/portage/make.conf` | Adds `FEATURES="getbinpkg binpkg-request-signature"` (or, with "compile everything", `FEATURES="-getbinpkg"` and `CFLAGS="-march=native -O2 -pipe"`), `ACCEPT_LICENSE` from the licence answer, and `GRUB_PLATFORMS="efi-64"`. |
| `/etc/portage/package.use/bunny-install` | The kernel installer uses dracut and GRUB; sudo is built without a mail server. |
| `/etc/dracut.conf.d/bunny.conf` | The startup image can mount btrfs, unlock the disk and resume from hibernation. |
| `/etc/sudoers.d/bunny` | Admin rights for the `wheel` group, the same file [`[security]`](config.md#security) manages. |
| `/etc/default/grub` | Adds `GRUB_DISTRIBUTOR="Bunny Linux"` and the kernel settings (`rd.luks.uuid=…`, `rootflags=subvol=@`, and `resume=…` with `--hibernate`). Comments out Gentoo's `GRUB_THEME`. |
| `/etc/grub.d/10_bunny` | Names the main boot menu entry "Bunny Linux" (not "Bunny Linux GNU/Linux"), with "Advanced options" under it. `10_linux` and `31_efi_bootnext` ("(EFI BootNext)" entries) are made non-executable; the originals are in `/var/lib/bunny/backups/as-installed/`. `/etc/portage/package.env/bunny-grub`, `/etc/portage/env/bunny-grub.conf` and `/etc/portage/env/sys-boot/grub:2` keep it that way when GRUB is reinstalled. See [the boot menu](generations.md#undo-from-the-boot-menu). |
| `/etc/init.d/zram` | Unless `--no-zram`: compressed swap in memory, started at boot. |
| `/etc/init.d/swapfiles` | Only with a swapfile: turns it on once `/swap` is mounted (OpenRC's own swap service starts too early for a swapfile on its own subvolume). |
| `/etc/conf.d/dmcrypt`, `/etc/bunny/keys/home.key` | Only with `--home-disk` and encryption: unlocks the `/home` disk at boot. The key is readable only by root. |

| `/etc/bunny/bunny.toml` | Your config. |
| `/etc/bunny/.git`, `/etc/bunny/.gitignore` | The config's git history (first commit "As installed"), and what's kept out of it. |
| `/etc/gitconfig` | Adds `/etc/bunny` to git's `safe.directory`, so you can read its history (`git log`) as yourself, although the folder belongs to root. |
| `/etc/bunny/hosts/<computer name>.toml` | What belongs to this computer only. |
| `/etc/localtime`, `/etc/timezone`, `/etc/conf.d/keymaps` | Your time zone (the link in `/etc/localtime` is what's used) and keyboard layout. |
| `/etc/rc.conf` | `rc_autostart_user="NO"`: OpenRC doesn't start per-user services ("user.you") at login. They need `XDG_RUNTIME_DIR`, which only elogind sets, so on the minimal system every console login said "user.you failed to start". Set it back to `YES` to use them (with `[desktop]`'s elogind). |
| `/usr/share/consolefonts/bunny.psfu`, `/etc/conf.d/consolefont`, `/etc/dracut.conf.d/bunny-console.conf` | A console font that can draw bunny's marks (✓ ✗ ⚠), set by OpenRC's `consolefont` service at boot. It's kbd's `eurlatgr`, with a ⚠ drawn in place of its smiley ☺ (Linux console fonts hold 512 characters, and eurlatgr uses them all). Only the text console uses it; desktops have their own fonts. `bunny-console.conf` tells dracut where Gentoo keeps the keyboard layout and font, so the startup image (and the disk password prompt) uses them too. |
| `/etc/conf.d/udev` | A few lines (`start_post`) that make each start wait until udev, the program that loads drivers, answers. Gentoo starts udev in the background and asks it straight away to load every device's driver; on a busy start that came too early, and the computer started without its network card. |
| `/etc/conf.d/hwclock`, `/etc/conf.d/modules` | A start without warnings. `clock_hctosys="NO"`: Gentoo's kernel already sets the clock from the computer's at start, and reading it again timed out on some computers and in VMs ("Failed to set the system clock"); the time is still saved at shut-down. `binfmt_misc` is loaded with the other modules, for the binfmt service (Wine, programs for other CPUs). |

Passwords are never written to a file: they're passed straight to
`cryptsetup` and `chpasswd`.

## Your config

The new system's config is split in two, so the main file works on any
computer:

- **`/etc/bunny/bunny.toml`** is everything you choose: your programs,
  services, who can use sudo, and the boot menu's Undo entry. The starter
  one lists the minimal system's networking, log, sudo and git, plus
  `sys-apps/bunny-release` from Bunny Linux's own repository
  (`repositories = ["bunny"]`), which makes the system say Bunny Linux
  instead of Gentoo. It has comments pointing to this Guide, and a few
  commented-out examples (`app-misc/tmux` and `net-misc/chrony` in
  `packages`, `chronyd` in `services`, and a `[pkg."app-misc/tmux"]` entry
  with `use` and `keywords`): remove the `#` to use one. Put it in git and
  use it on every computer.
- **`/etc/bunny/hosts/<computer name>.toml`** is what this computer needs to
  start (the kernel, firmware, GRUB, the filesystem tools, and `cryptsetup`
  when the disk is encrypted), plus a `[machine]` record of how its disk was
  set up. See [host files](config.md#host-files).

With `--config` and a repository that already has
`hosts/<computer name>.toml`, yours is kept, and the new record is written
next to it as `hosts/<computer name>.toml.from-install`.

The first switch only runs if the config (with the host file) lists
everything the computer needs to start. If yours doesn't, bunny says which
packages are missing and skips the switch, so nothing is removed: add them
to the host file, then run `sudo bunny switch` after restarting.

## Installing onto your own partitions

If you'd rather partition and format the disk yourself (or keep another
system on it), mount everything first, then point bunny at it:

```sh
mount /dev/nvme0n1p5 /mnt/gentoo
mount --mkdir /dev/nvme0n1p1 /mnt/gentoo/boot
bunny install --mounted /mnt/gentoo
```

bunny doesn't partition, format or erase anything. It reads what's mounted,
shows it, explains anything that limits it, and asks before installing. Then
it installs the same minimal system, and writes `/etc/fstab` and the kernel
settings from what's mounted. At the end, your partitions stay mounted.

What it needs:

- **Something mounted at the folder, and empty** (the folders other
  partitions are mounted on, and `lost+found`, are fine).
- **The EFI partition mounted at `<folder>/boot`.** Bunny Linux keeps the boot
  menu and kernels there.
- **A Linux filesystem for the system:** btrfs, ext4, xfs or f2fs.

What it explains:

| What's mounted | What you get |
|---|---|
| btrfs, the system in a subvolume named `@`, and an `@snapshots` subvolume at `/.snapshots` | Everything, including undo. This is [the Bunny Linux layout](disk-layout.md). |
| btrfs with `@`, but no `/.snapshots` | No undo until you add one. |
| btrfs mounted without subvolumes, still empty | bunny offers to make the standard subvolumes first (`@`, `@home`, `@log`, `@cache`, `@build`, `@snapshots`) and mounts everything again the Bunny Linux way, so you get undo. |
| btrfs with the system in a subvolume with another name | No undo (it needs `@`). |
| ext4, xfs or f2fs | No undo (it needs btrfs). Everything else works, and bunny keeps backups of the files it changes. |
| `/home` not its own subvolume or partition | Undo would also put your own files back. bunny suggests an `@home` subvolume. |
| Encrypted partitions (LUKS) | Each is unlocked when the computer starts, asking for its password. |

These layouts are allowed and checked, but only the standard one is tested
in every release. `--mounted` can't be combined with the options that
describe a disk (`--disk`, `--no-encrypt`, `--efi-size`, `--swap`,
`--hibernate`, `--home-disk`); a swapfile is yours to set up.

## Gentoo's signature

Everything the install downloads is checked against Gentoo's own keys, not
only against a checksum from the same mirror.

**The base system (stage3).** Gentoo signs every stage3 with its release
key (the "Automated Weekly Release Key") and puts the signature beside it,
as `<stage3>.tar.xz.asc`. bunny downloads it with the stage3 and checks it
with `gpgv`, GnuPG's verify-only tool, using the keys already on the USB:
`/usr/share/openpgp-keys/gentoo-release.asc`, from Gentoo's
`sec-keys/openpgp-keys-gentoo-release` package. The key never comes from
the mirror. A checksum alone can't prove where a file came from: whoever
can change the file on a mirror can change the checksum file beside it
too. A signature can only be made with Gentoo's private key.

When it passes, the step says which key signed it:

```text
==> Checking the download
  Signed by Gentoo's release key 13EB BDBE DE7A 1277 5DFD  B1BA BB57 2E0E 2D18 2910.
  ✓ Done
```

You can compare that fingerprint with the one on
[Gentoo's release signatures page](https://www.gentoo.org/downloads/signatures/).
The SHA512 checksum is still checked after the signature, as a second check
that the file isn't damaged.

When it doesn't pass, nothing from the download is unpacked, the download
is deleted, and the install stops with the reason:

```text
✗ bunny install stopped: the base system it downloaded (stage3-amd64-openrc-….tar.xz) didn't pass
  Gentoo's signature check, so it wasn't used.
  The download doesn't match Gentoo's signature: it was changed or damaged
  after Gentoo signed it.
  Run bunny install again: it downloads a fresh copy. If this keeps happening,
  the mirror may be serving a bad file; nothing from it was unpacked.
```

The other reasons it gives: signed, but not with any of Gentoo's release
keys; signed with a key your copy says has expired (your copy of Gentoo's
keys is old: use a newer USB image) or one that was revoked; or no
signature at all. There's no option to skip the check.

**Before anything is erased**, bunny checks that the check can run: that
`gpgv` and Gentoo's key file are there. The Bunny Linux USB has both, and
so does Gentoo's own minimal install USB. From another live system,
`bunny install` stops before asking anything:

```text
✗ bunny install checks Gentoo's signature on the base system it downloads,
  but this computer doesn't have gpgv (GnuPG's signature checker, from app-crypt/gnupg).
  Nothing was changed.
```

followed by the command that installs it. If your live system keeps
Gentoo's keys somewhere else, point bunny at the file with
`BUNNY_GENTOO_KEY=/path/to/gentoo-release.asc bunny install` (check its
fingerprint against Gentoo's page first: bunny trusts every key in it).

**The package list.** Inside the new system, `emerge-webrsync` downloads
Gentoo's package list as a snapshot, and Portage checks the snapshot's
signature with the same Gentoo key itself, before using it. That's
Portage's `sync-webrsync-verify-signature` setting, which Gentoo's own
`repos.conf` turns on.

**Prebuilt packages.** Each one is checked against Gentoo's binary
package key (`binpkg-request-signature` in `make.conf`, with the keys set
up by `getuto`); see the step list above.

**What isn't checked yet:** the small file that names the newest stage3
(`latest-stage3-amd64-openrc.txt`). A mirror could point to an older,
genuinely signed stage3; the install then updates it to today's packages
anyway, from the signed package list.

## Limine

`--loader limine` starts the system with [Limine](https://limine-bootloader.org)
instead of GRUB: a small, fast boot menu.

```sh
doas bunny install --loader limine
```

What changes:

- **Where things are.** Limine only reads FAT, the format of the EFI
  partition, so everything it starts lives there: its program in
  `/boot/EFI/limine/BOOTX64.EFI` (and at the fallback path
  `/boot/EFI/BOOT/BOOTX64.EFI`, for computers that forget their boot
  entries; an update of Limine [replaces both](../tasks/update.md#when-limine-itself-has-an-update)),
  its menu in `/boot/limine/limine.conf`, and the kernels, which
  Gentoo already puts in `/boot`. Your system stays on btrfs as usual.
- **Who writes the menu.** bunny does, after every switch, and after every
  kernel install through a small hook, `/etc/kernel/postinst.d/91-bunny-limine.install`
  (Gentoo's kernel installer runs the scripts there). The newest kernel is
  "Bunny Linux"; older ones are under "Other kernels". If you ever need to
  rewrite it by hand: `doas bunny boot-menu`. It prints `✓ Limine's boot menu
  lists the kernels in /boot.` (A second line, `✓ The menu is locked into
  Limine, signed with your Secure Boot key.`, comes only with `secure_boot =
  true` and your own keys. `bunny switch` [refuses that with Limine for
  now](../tasks/secure-boot.md), so you won't normally see it.)
- **Kernel options** (`[boot] kernel_options`) go in Limine's menu instead of
  `/etc/default/grub`.
- **Limine is in Gentoo's testing branch** (`~amd64`), so the computer's host
  file accepts it: `[pkg."sys-boot/limine"] keywords = ["~amd64"]`, with USE
  flags that build only its x86-64 UEFI program. The host file also says
  `[boot] loader = "limine"`.
- **It takes a little longer to install.** Gentoo has no ready-made Limine,
  so it's compiled, and that needs LLVM, clang and lld. Those come
  ready-made, but they're a large download (planned: a ready-made Limine in
  Bunny Linux's own repository, so they're not needed).

- **Going back from the menu works the same as with GRUB.** With
  `[boot] undo_entry = true` (the installer turns it on), Limine's menu also
  has "Undo the last change" and "Earlier versions". Limine can't read the
  snapshots on btrfs, so they start the copy of each version's kernel that
  bunny already keeps on `/boot` (`/boot/bunny/files`, one copy per
  different file, removed by `bunny clean` when no version needs it). A
  kernel install rewrites the menu but keeps these entries; a switch, an
  undo and `bunny clean` update them. Right after an undo there's no "Undo
  the last change" until the next switch.

**Not yet, with Limine:** Secure Boot (planned, see the
[roadmap](https://github.com/bunny-linux/bunny-linux/blob/main/docs/ROADMAP.md)).

## Planned

- Choosing the language.
- Installing alongside another system on the same disk (today, use
  `--mounted`).
