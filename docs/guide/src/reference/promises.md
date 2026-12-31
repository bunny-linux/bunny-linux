# What bunny promises (and what it doesn't)

People who know NixOS, or who just want to trust their computer, ask fair
questions: *what exactly is the same on two computers? What does undo really
undo? What happens if the power goes out halfway?* This page answers them
plainly, describing what bunny does **today**. Things that are only planned
say so.

The short version:

- **bunny.toml + bunny.lock describe the same *recipe*** on every computer:
  the same packages at the same versions, with the same settings. Not
  byte-for-byte identical programs.
- **Every change is undoable as a whole**, because bunny saves the system
  (a btrfs snapshot) before it touches anything. Your files in `/home` are
  never part of that.
- **bunny changes the running system in place**, the normal Gentoo way. It
  isn't NixOS's all-at-once switch, so a change can stop halfway. The snapshot
  is how you get back, and this page shows how.

## 1. What the two files pin down

Your system is described by two files (see
[The big idea](../start/the-big-idea.md)):

**`bunny.lock`** (written by bunny) records three things:

| What | Details |
|---|---|
| Every installed package's **exact version** | All of them, not just the ones you listed. A package installed in several [slots](../glossary.md#slot) (like two Python versions) is listed once per slot. bunny turns these into pins: nothing newer than the locked version can be installed until you run `bunny update`. |
| Each **package repository's snapshot** | The git commit (for repositories downloaded with git, like GURU) or the sync time (for Gentoo's main tree). This is a *record*: `bunny status` and `bunny diff` tell you when a tree has moved since the lock, but bunny doesn't move a repository back to the locked commit. |
| The **USE flags each package was built with** | The ones that are on, wherever they came from. Also a *record*: `bunny diff` says "same versions, built with other USE flags", but your config, the host file and Gentoo's profile decide the flags ([more](lock-and-pins.md#same-versions-other-flags)). |

**`bunny.toml`** (written by you) holds everything else that's pinned:
your package list, services, [USE flags](../tasks/use-flags.md) per package
and globally (`[build] use`), which repositories you use, the Gentoo profile
(`[system] profile`, if you set it), compiler options, graphics cards and
CPU features (`[hardware]`), testing versions and licences you allow,
admin rights, and the system files you keep in `[files]`. Settings that
belong to one computer go in its [host file](config.md#host-files).

What **neither** file pins:

- **Bit-for-bit identical programs.** Two computers get the same versions
  built with the same flags, but the files can differ: a package compiled
  on one computer and downloaded prebuilt on the other, build times,
  `-march=native` meaning a different processor on each. NixOS goes this far;
  bunny aims for "same recipe". (See
  [Same recipe, not bit-for-bit](lock-and-pins.md#same-recipe-not-bit-for-bit).)
- **How each package was made.** The lock doesn't say yet whether a package
  was compiled on that computer or downloaded ready-made, or which compiler
  options it was built with.
- **USE flags that come from Gentoo's profile.** The lock notes them, so
  `bunny diff` shows when they differ, but nothing holds them: if Gentoo
  changes a default, the next rebuild follows it.
- **Your hardware.** The firmware *package* (`linux-firmware`) is pinned like
  any other, but your computer's own BIOS/UEFI, its devices and which drivers
  they need are not. That's what host files are for.
- **Your files in `/home`**: documents, dotfiles, browser profiles. Keep them
  in their own backup or git repository ([Back up your files and your
  config](../tasks/backup.md)).
- **Passwords and keys**: user passwords, SSH keys, Wi-Fi passwords, the disk
  encryption password. Never put them in `bunny.toml`; it's meant to be
  shared and kept in git.
- **Anything done outside bunny**: a file you edited in `/etc` that isn't in
  `[files]`, settings in `make.conf` outside bunny's block, Flatpak apps
  that aren't in [`[flatpak]`](config.md#flatpak), and their versions
  (Flathub keeps only recent builds, so another computer gets the newest).

## 2. "The same system on another computer" means…

When you copy `bunny.toml`, `bunny.lock` (and `hosts/`) to another computer
and run `bunny switch` (see
[Set up the same system on another computer](../tasks/another-computer.md)),
you get:

- the same packages, services, USE flags, build settings and `[files]`;
- each package at the locked version **or older, never newer**. (A package
  the first computer never had, say a driver from this computer's host file,
  isn't in the lock yet: it comes at the newest version, and the switch adds
  it to the lock.)

What can still differ:

- **A locked version Gentoo has since removed.** The pins only forbid newer
  versions, so emerge takes the newest one still in that computer's tree, or
  can't install the package at all. bunny then writes what was really
  installed into that computer's lock, and the "Updated bunny.lock" line at the
  end of the switch shows the change. `bunny update` moves both computers to
  current versions.
- **The package tree itself.** The new computer has whatever tree it last
  synced; the lock's repository snapshot is only compared, not restored.
- **What each host file adds** (drivers, firmware, compiler options).
- **Everything in the "neither file pins" list above.**

To check two computers match, run `bunny diff` on each: "✓ No differences:
this system matches /etc/bunny/bunny.toml and bunny.lock" on both means the
same packages, versions, USE flags and settings. *Planned:* a published test that does
this on two VMs every night.

## 3. What a generation holds

A **generation** is a read-only btrfs snapshot of `/` (the `@` subvolume),
taken right before each `switch`, `add`, `remove` and `update`. Going back to
one (`bunny rollback`, or the boot menu) brings back everything in it:

- every program and library, and `/etc`, including bunny's own config and
  lock (when they live in `/etc/bunny`);
- `/var/lib`: the package database, system-wide Flatpak apps, and the data
  services keep there;
- user accounts and their passwords (`/etc/shadow`). **If you changed a
  password after that generation, the old one comes back.**
- the kernel: inside `@` when `/boot` is part of it, or put back by bunny
  when `/boot` is its own partition (the usual encrypted install, see
  [Generations](generations.md#when-boot-is-its-own-partition)).

**Never rolled back:** anything on its own subvolume: `/home`, `/var/log`,
`/var/cache` (downloads and prebuilt packages), `/var/tmp/portage` and
`/.snapshots`. Also outside every snapshot: the disk's encryption password,
the computer's firmware settings, and GRUB's or Limine's own boot code on the EFI
partition (the boot *menu* is rebuilt to match the restored system).

Details: [Generations and rollback](generations.md),
[The disk layout](disk-layout.md).

## 4. How bunny changes your system

bunny doesn't build a new system on the side. A switch works on the running
system, one step after another:

1. a snapshot of `/` (the safety net)
2. new repositories, `make.conf`'s block, the profile
3. Portage's files (`package.use`, the world file)
4. emerge installs and updates packages, one at a time, in place
5. unused packages are removed (bunny always asks)
6. services, your `[files]`, the console font
7. the boot menu's undo entries, and the new `bunny.lock`

([What bunny changes on your system](what-bunny-changes.md) lists every file.)

**This is different from NixOS.** NixOS builds the whole new system next to
the old one, then switches over in one step, so the old system is never
half-replaced. bunny uses Gentoo's tools on the live system, so if it stops
partway (Ctrl+C, an error, a power cut), you can have some packages new and
some old, with services and the boot menu not yet updated. That's what the
snapshot from step 1 is for: going back to it undoes the whole attempt at once.

One thing to know: the boot menu's undo entries are only updated at the
**end** of a switch (step 7). After a switch that stopped, "Undo the last
change" in the boot menu still points at the change *before* it. From a
running system, `bunny rollback` is the right tool; see below.

## 5. When things go wrong

### A switch stopped with an error

bunny says why and what to do ("emerge stopped, so the changes weren't
installed", then **Fix:**). Fix it and run the same command again. To give up
instead, undo the attempt:

```sh
bunny rollback
```

With no number, it goes to the newest generation: the system just before the
switch that stopped. It asks first. Then restart:

```sh
sudo reboot
```

More on reading emerge's messages: [When something goes wrong](../tasks/when-things-go-wrong.md).

### You pressed Ctrl+C

- **At a question** ("Apply these changes?"): it counts as **no**. Nothing
  was installed, and `bunny.toml` is put back.
- **While packages install**: emerge stops, and bunny says how far it got
  and offers two ways on:

  ```
  ✗ Stopped with Ctrl+C while installing.
    101 of 102 packages finished installing.
    …
  Two ways on from here:
    • Undo the whole attempt: `bunny rollback`, then restart. …
    • Finish it later: `bunny switch` picks up where this stopped.
  ```

  To finish, run the same command again (`bunny switch`, or `bunny update`).
  To undo, run `bunny rollback` and restart, as above.

An `update` that stops partway keeps the packages that finished and writes
them into `bunny.lock`, so the next switch doesn't take them back to the
older versions. Run `bunny update` again to finish it.

### The power went out (or the computer froze) during a switch

bunny doesn't notice a cut-off switch by itself yet. After the restart, ask
it what's not done:

```sh
bunny status
```

A **Config** line like "3 changes not applied yet" means the switch didn't
finish. Then either finish it:

```sh
bunny switch
```

or go back to before it, which is the safer choice if a package was being
copied in when the power went:

```sh
bunny rollback list
bunny rollback
sudo reboot
```

### The system won't start

If you have the boot menu's undo entries (`[boot] undo_entry = true`; new
installs have them), restart, hold **Shift** (or press **Esc**) to show the
menu, and pick **Undo the last change**. The broken system is saved too, so
you can go back to it later. Step by step:
[Undo a change](../tasks/undo.md#if-the-system-doesnt-start-at-all).

**If it was a switch that stopped halfway**, remember that "Undo the last
change" goes back one change further (section 4). That still starts a
working system. Once it's up, `bunny rollback list` shows the generation
from just before the stopped switch, and you can go forward to it with
`bunny rollback <number>` if you want that change back.

If the menu doesn't help, see the last resort below.

### Last resort: put a generation back from the live USB

> **Not yet tested in the VM.** These are the same steps `bunny rollback`
> does, by hand. They never delete anything, but if you can, ask on
> [GitHub](https://github.com/bunny-linux/bunny-linux/issues) or the
> [Fluxer server](https://fluxer.gg/lsOH4EAo) first.

Start the computer from the Bunny Linux USB (its terminal is already
logged in as root, so no `sudo` is needed). Find the partition that holds
the system (`FSTYPE` `crypto_LUKS` on an encrypted install, `btrfs`
otherwise):

```sh
lsblk -f
```

On an encrypted install, unlock it (use your partition's name in place of
`/dev/nvme0n1p2`; it asks for the disk password):

```sh
cryptsetup open /dev/nvme0n1p2 bunny
```

Mount the top of the btrfs filesystem, where all the subvolumes are (use
`/dev/mapper/bunny` on an encrypted install, or the btrfs partition
otherwise):

```sh
mount -o subvolid=5 /dev/mapper/bunny /mnt
ls /mnt/@snapshots
```

You see the generations, named by their time in UTC, like
`bunny-20261117-091500`. Move the broken system aside, with a name
`bunny clean` will tidy up later, and make a writable copy of the generation
you want (use its real name):

```sh
mv -T /mnt/@ /mnt/@replaced-by-hand
btrfs subvolume snapshot /mnt/@snapshots/bunny-20261117-091500 /mnt/@
umount /mnt
reboot
```

The computer starts from that generation. On an install where `/boot` is its
own partition, `/boot` still has the newer kernel; if something's missing
after starting (no network, no graphics), pick the older kernel under
**Advanced options** in the boot menu, and run `sudo bunny status`, which
says if the kernel doesn't match.

## 6. Spotting drift: changes made outside bunny

"Drift" is the system moving away from what `bunny.toml` and `bunny.lock`
say, usually because someone ran `emerge` or `rc-update` by hand. Two
commands show it, and neither changes anything:

```sh
bunny status
```

One line each for the config and the versions: ✓ when they match, otherwise
a count of what differs. (See [Check that everything is in order](../tasks/status.md).)

```sh
bunny diff
```

Every difference, grouped: packages, USE flags, `[hardware]`, `[build]`,
kernel options, `[files]`, testing versions, licences, repositories,
services, admin rights, the boot menu, and versions against `bunny.lock`
(including a package tree that moved). Each one says which side it's on
("config only" or "system only"), with both ways to fix it: `bunny switch`
to make the system match the config, or the edits that make the config match
the system, then `bunny lock`.

What drift checks **can't** see: files bunny doesn't manage (an `/etc` file
not in `[files]`, `make.conf` outside bunny's block), your home folder, and
Flatpak apps. A generation still captures those system files, so undo brings
them back, but `bunny diff` won't tell you they changed.
