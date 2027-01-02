# Update your system

*For anyone with Bunny Linux running who wants the latest versions. Before
this: [Check that everything is in order](status.md). After this: [Check
that everything is in order](status.md) again, or [Undo a change](undo.md)
if something broke.*

Updating is one command, and you can run it whenever you like. Once a week
is a good habit. Everything is saved first, so if an update breaks
something, you can go back.

```sh
bunny update
```

This is the **only** command that moves your packages to newer versions.
Everything else (`switch`, `add`, `remove`) keeps installed packages at the
versions in `bunny.lock`.

`bunny update`:

1. syncs the Gentoo package tree (downloads the latest list of packages),
   unless it was synced less than a day ago (see below)
2. saves a snapshot of your system
3. updates Portage on its own first, when a new version of it is available
   (see below)
4. updates everything else
5. writes the new versions to `bunny.lock`, and shows what changed:

```
✓ Updated.
  The system before this update is saved in /.snapshots/bunny-20261117-091500.
  Updated /etc/bunny/bunny.lock:
    ~ www-client/firefox: 133.0 → 134.0
    ~ gentoo package tree: Mon, 16 Nov 2026 00:45:00 +0000 → Tue, 17 Nov 2026 06:45:00 +0000
```

## When one package fails

On plain Gentoo, one package that fails to compile stops the whole update,
and nothing after it is installed. `bunny update` keeps going instead
(emerge's `--keep-going`): everything else is updated, and only the package
that failed, and any package that needs it, stays at the version you had.
bunny says which ones and why:

```text
⚠ Updated, except 2 packages (below).
  The system before this update is saved in /.snapshots/bunny-20261215-091500.
  Updated /etc/bunny/bunny.lock:
    ~ app-misc/tmux: 3.5a → 3.6a

⚠ 2 packages were held back; everything else is updated:
    media-libs/foo 1.2: not installed, because compiling it went wrong.
      Why, in the last lines of its log: tail -n 40 /var/tmp/portage/media-libs/foo-1.2/temp/build.log
    app-misc/bar 2.0: not installed, because it needs >=media-libs/foo-1.2, which couldn't be installed.
  They stay at the versions you had, and bunny.lock records those.
  Often a newer version fixes it: run `bunny update` again in a few days.
```

What to do:

1. Nothing urgent. Your system works with the older versions, and
   `bunny.lock` records what's really installed.
2. To see why, copy the `tail -n 40 …` line: the last lines of the log
   usually name the problem.
3. Run `bunny update` again in a few days. Gentoo often fixes a broken
   package quickly, and the update tries the held-back ones again.

If no package could be installed at all, the update stops as before and
explains what went wrong. `bunny switch`, `bunny add` and `bunny remove`
don't keep going: they install only what you asked for, so they stop at
the first failure and explain it.

## Once a day: when bunny skips the sync

Gentoo's mirrors (the servers the package list comes from) ask each computer
to sync at most once a day, and a mirror can block a computer for a while if
it asks much more often. So if the package tree was synced less than 24
hours ago (by `bunny update`, by the installer, or by an `emerge --sync` you
ran yourself), `bunny update` doesn't sync again. It uses the list it has,
and says so before asking:

```text
This will update everything to the newest versions in the package tree,
and record them in /etc/bunny/bunny.lock.
The package tree was synced at 2:52 PM, so bunny uses that.
  Gentoo's mirrors ask for at most one sync a day. To sync anyway: bunny update --sync
```

When the sync was on another day, it names the day: "synced on Dec 12,
2:52 PM". Times are in your computer's time zone. The rest of the update
goes on as usual.

Downloads slow, or the sync keeps timing out? You can choose servers
nearer to you: [Pick faster download servers](mirrors.md).

To sync anyway (say Gentoo just announced a security fix), add `--sync`:

```sh
bunny update --sync
```

You'll see the usual first line instead, "This will sync the Gentoo package
tree, update everything…", and the sync runs first. Once in a while is fine;
just don't make it a habit.

The skip covers the whole sync step, so your other repositories (like GURU,
or the bunny overlay that bunny itself comes from) also wait until the next
day, or until `--sync`.

## When Portage itself has an update

Portage is the tool that installs Gentoo's packages. When a new version of
it comes out, Gentoo asks you to update it on its own before anything else,
because the new version can fix problems that would break the rest of the
update. On plain Gentoo you'd see "An update to Portage is available" and
run `emerge --oneshot sys-apps/portage` yourself.

`bunny update` does that step for you. After the sync, it checks, and if
there's a new Portage it says so and updates it first:

```
Portage itself has an update (3.0.70 → 3.0.72). Gentoo recommends updating it
on its own first, so bunny does that now, then works out the rest of
the update with the new version.
  ✓ Portage is now 3.0.72.
```

Then the rest of the update is planned by the new Portage and goes on as
usual. If updating Portage fails, bunny stops there, before anything else is
updated, and explains what went wrong. `switch`, `add` and `remove` don't do
this step; they don't sync the package tree, so Portage doesn't change
under them.

## When GRUB itself has an update

GRUB is the boot loader: the first thing that runs when the computer
starts, and what shows the boot menu. Installing a new GRUB package only
puts its files in `/usr`. The part the computer actually starts, its
**boot code**, lives on the **EFI partition** (the small FAT32 partition
your computer's firmware reads, at `/boot` on a system made by
`bunny install`) and is only written by `grub-install`. On plain Gentoo you'd
see "Re-run grub-install to update installed boot code!" and have to run it
yourself, with the right options, because old boot code next to a new GRUB
can stop the computer from starting.

When an update (or a switch) installs a new `sys-boot/grub`, bunny does that
for you, with the same options `bunny install` used: once for GRUB's own
copy (`EFI/Bunny Linux/grubx64.efi`) and once for the fallback copy that
computers use when they forget their boot entries (`EFI/BOOT/BOOTX64.EFI`).
Then it rebuilds the boot menu with the new GRUB. Before the update starts,
the list says so:

```text
  GRUB itself is updated, so bunny then refreshes its boot code on the EFI
  partition with grub-install (the old boot code goes to the backup folder).
```

and after it, under `✓ Updated.`:

```text
  Note: GRUB itself was updated, so bunny refreshed its boot code on the EFI
        partition (/boot): EFI/Bunny Linux/grubx64.efi and the fallback copy
        EFI/BOOT/BOOTX64.EFI. The old boot code is in
        /var/lib/bunny/backups/20261213-160000/grub-boot-code.
```

Good to know:

- **Only the copies that are there are refreshed**, so a system set up
  another way (only the fallback copy, say) stays the way it was. A
  computer that starts with another boot loader (systemd-boot, rEFInd) is
  left alone.
- **If grub-install fails** (a full EFI partition is the usual reason),
  bunny puts the old boot code back, says so, and shows what grub-install
  said and the commands to run once it's fixed. The computer starts with the
  GRUB it had before.
- **If the EFI partition isn't mounted**, bunny says so and doesn't guess
  where it is; the note shows how to mount it and the commands to run.
- **Secure Boot:** bunny doesn't sign boot files yet (planned). If the
  computer has `sbctl`, bunny adds a note with the `doas sbctl sign -s …`
  commands for the new files: with Secure Boot on, run them before
  restarting.

## When Limine itself has an update

*Only if you chose Limine as the boot menu when you installed.*

The same as with GRUB: the package puts the new Limine in `/usr`, but the
computer starts a copy of it on the EFI partition. When an update (or a
switch) installs a new `sys-boot/limine`, bunny puts it in both places
`bunny install` made: `/boot/EFI/limine/BOOTX64.EFI`, and the fallback
`/boot/EFI/BOOT/BOOTX64.EFI`. Before the update starts, the list says so:

```text
  Limine itself is updated, so bunny then puts the new one on the EFI
  partition (the old one goes to the backup folder).
```

and after it, a note says where it went. If you signed Limine with your own
Secure Boot keys ([how](fortnite.md#9-leave-secure-boot-on-limine-only)),
bunny signs the new one before it goes in place, and the note says that too.
If the menu is locked into Limine (`bunny boot-menu` does that with
`secure_boot = true`, which `bunny switch`
[doesn't take with Limine yet](secure-boot.md)), the new one is locked to the
same menu. You don't have to do anything.

Good to know:

- **If something goes wrong** (the EFI partition is full, or locking or
  signing fails), the old Limine stays where it is and the computer starts with it.
  The note says why, with the commands to run once it's fixed.
- **Only those two files.** Other programs on the EFI partition, like
  Windows' or the Fortnite start's, are never changed or signed.
- **If Limine there is signed by someone else**, or your keys are gone,
  bunny leaves it alone: an unsigned one might not start with Secure Boot on.
- **Undoing the update doesn't put the old Limine back.** The EFI partition
  isn't part of the snapshot. The new one starts the older system too; the
  old one is in the backup folder the note names.
- bunny 0.3.0 and older don't do this yet: with those, the Limine that
  starts your computer is the one from the day you installed.

To check: `doas ls -l /boot/EFI/limine/` shows the date the file was put
there. If you signed it, `doas sbctl verify` shows a ✓ next to both.

## How long it takes

Most packages come prebuilt from Gentoo, so an update is usually a few
minutes. Packages you've given custom USE flags have to be compiled, and big
ones (browsers, compilers) can take a while.

## When a package has a new version of a config file

Sometimes an update brings a new version of a file in `/etc`. bunny sorts
them out at the end, so you don't need Gentoo's `dispatch-conf`:

- **Files bunny writes into** (like `/etc/default/grub` or `doas.conf`):
  bunny keeps its own, since its lines are in it, and says so.
- **Files you never changed:** bunny takes the new version and says so.
- **Files you changed:** bunny asks about each one:

  ```text
  1 config file you changed has a new version from its package:

    /etc/ssh/sshd_config
    [k] keep yours (the new one is dropped), [u] use the new one (yours goes to the backup folder), [s] show both:
  ```

  `s` shows the two side by side (yours marked `-`, the new one `+`) and
  asks again.

A replaced file goes to the backup folder first, and undoing the update puts
everything back. With `--yes` (or not in a terminal), bunny only lists the
files; run `doas bunny switch` later to go through them.

## Didn't like the update?

It's one command to go back to the system from before it: see
[Undo a change](undo.md).

## How often?

Once a week is a good rhythm. Security fixes arrive through updates, so
don't leave it for months.
