# Generations and rollback, in detail

## What a generation is

A **read-only btrfs snapshot** of `/`, taken right before bunny changes
anything. It's stored in `/.snapshots/bunny-<date>-<time>`. Snapshots are
cheap: they share all the data that hasn't changed since.

Next to each one, bunny keeps a small note (`/.snapshots/bunny-….toml`)
saying what came right after it: a switch (with a summary like
`+ tmux, start cronie`; a switch made by `bunny update` also has
`update = true`) or a rollback (and which generation it went to).
`/.snapshots/bunny-state.toml` remembers the last thing bunny did, which is how
`rollback list` knows what you're running.

`/.snapshots` is its own subvolume, so the notes survive rollbacks.

## What rollback does

`bunny rollback N`:

1. mounts the top level of the btrfs filesystem
2. saves the current system as `bunny-<time>-before-rollback` (so the rollback
   can be undone)
3. makes a **writable copy** of generation N, under a temporary name
   (`@restoring-<time>`)
4. swaps the copy and the current root subvolume `@` in one step, so the
   disk is never without an `@` (`mv --exchange`, from coreutils 9.5), then
   gives the old system its name, `@replaced-<time>`
5. moves any **nested subvolumes** (subvolumes inside `@`, such as `/srv` on
   some systems) over to the new `@`, so their contents aren't lost

On the next boot, the system starts from the new `@`. `/boot` is inside `@`,
so the kernel goes back too. (If `/boot` is its own partition, bunny puts the
kernel back itself; see [below](#when-boot-is-its-own-partition).)

Before step 2, bunny looks for nested subvolumes. If that look fails
(`btrfs subvolume list` gives an error), the rollback stops there and
nothing changes: going ahead would leave empty folders where those
subvolumes were (like `/var/lib/docker` or `/srv`), and their data would
look gone. See [If you see this](#if-you-see-this) below.

If the copy can't be made, nothing changes. Before bunny says "restart", it
makes sure the swap is written to the disk (`btrfs filesystem sync`), so a
power cut right after can't lose it. Ctrl+C is held off during the swap.
The boot-menu undo works the same way.

With an older `mv` (coreutils before 9.5) the swap takes two renames: `@`
aside to `@replaced-<time>`, then the copy to `@`. If the second one fails,
the old `@` is moved back (and bunny checks that worked; if it didn't, it
says exactly how to put it back before restarting). If the power goes
between the two, the disk has no `@` for a moment; the boot-menu undo's step
in the startup image (on with `[boot] undo_entry`, as on every Bunny
install) sees that at the next start and moves that rollback's
`@replaced-<time>` back to `@` (the one with an `@restoring-` of the same
time beside it; with none, the newest), so the system starts as it was
before the rollback, and says so in the start-up messages. bunny only takes
the two-rename way when `mv` says it can't exchange; any other failure of
the exchange stops the rollback with nothing changed. To see which way your
system swaps:

```sh
mv --help | grep -c -- --exchange
```

`1` means one step; `0` means two renames.

A copy left behind by a rollback that was cut off (`@restoring-<time>`) is
removed by `bunny clean`, like `@replaced-<time>`.

> **If the power goes later in a rollback:** after the swap, bunny carries
> nested subvolumes (like `/var/lib/docker`) over to the restored system. If
> the power goes during that, the restored system starts with those folders
> empty. Nothing is lost: they're still inside `@replaced-<time>`. Check
> with `doas btrfs subvolume list / | grep replaced`, and move them back by
> hand with `mv` from the top of the disk (`mount -o subvolid=5`).

While a rollback is waiting for a restart, `switch`, `add`, `remove`,
`update` and another `rollback` refuse to run: their changes would go into
the system that's about to be replaced. `bunny clean` still works.

If the config is a link (say `/etc/bunny/bunny.toml` pointing into
`/home`), it's treated like a config in `/home`: it lives outside the
system, so undo leaves it alone rather than writing through the link.

## The config goes back too

A generation is saved right before a change, but by then `bunny.toml` has
usually changed already (`bunny add` edits it first; so do you). So after each
successful switch, bunny keeps a copy of the config, the lock and this
computer's host file (`hosts/<computer name>.toml`, if there is one) it just
applied in `/var/lib/bunny/applied/`. That folder is part of the system, so every later
generation carries the config that matches it.

The very first switch has no copy from before it. So `bunny add` and `bunny
remove` keep the config as it was before their edit
(`/var/lib/bunny/applied/before-first.toml`), and undoing that first switch
puts that back. A first switch after editing `bunny.toml` by hand has
nothing to go back to: the system is restored, and the config stays as you
edited it (`bunny status` then says it isn't applied).

When you roll back (with `bunny rollback` or from the boot menu), that copy is
put back where your config lives, as long as that's under `/etc`. A config in
`/home` is on its own subvolume and is left alone. `bunny rollback` says what
it put back:

```
  /etc/bunny/bunny.toml and /etc/bunny/hosts/laptop.toml are put back as they were then,
  so they match the restored system.
```

Only the host file for this computer is kept; files for your other computers
in `hosts/` aren't changed. Generations saved before this version of bunny
have no copy of the host file, so undoing to one of those leaves the host
file as it is.

### If you see this

> **If you see this:**
>
> ```
> Bunny stopped, and didn't go back. Nothing was changed.
>
>   What happened:
>     Before going back to an older version, Bunny checks for programs
>     that keep their data in a separate area of the disk, like Docker.
>     This time that check didn't work.
>
>   Why it stopped:
>     Going back without that data would make those programs' folders
>     look empty. The data would still be safe, but it would look lost,
>     so Bunny stopped instead.
>
>   What to do:
>     1. See if the disk is full:  df -h /   (look at "Use%")
>     2. See if the disk reports errors:  doas btrfs device stats /
>        (all zeros is good)
>     3. Then try going back again, the same way as before.
>
>   The technical details, if you need them:
>     btrfs couldn't list the subvolumes inside @.
>     To see btrfs's own words:  doas btrfs subvolume list -o /
> ```
>
> **What it means:** nothing happened. Your system and your files are
> exactly as they were.
>
> **What to do:** the three steps it lists. A disk at or near 100% in
> `df -h /` needs space freed first (`doas bunny clean` removes old
> versions; deleting large files you don't need works too). Any number
> other than 0 in `btrfs device stats` means the disk itself reported
> errors: back up what matters before anything else. If both look fine,
> the last line it printed shows what btrfs itself says.
>
> **A word you'll see:** a *subvolume* is btrfs's name for a separate area
> of the disk. Bunny keeps each version of your system in one, and some
> programs (Docker, databases) make their own.
>
> `bunny clean` stops the same way ("Bunny stopped, and didn't remove
> anything."), with the same steps. There the last command is
> `doas btrfs subvolume list /`.

> **If you see this:**
>
> ```
>   Note: bunny couldn't close a temporary folder it used (/run/bunny/top).
> ```
>
> Harmless: the rollback (or clean) itself went through. That temporary
> mount goes away when you restart, or now with:
>
> ```sh
> doas umount /run/bunny/top
> ```

## What's never rolled back

Anything on its own subvolume (see [The disk layout](disk-layout.md)):
`/home`, `/var/log`, `/var/cache`, `/var/tmp/portage` and `/.snapshots`
itself.

## Leftovers and cleaning

`@replaced-<time>` is the system you rolled back *from*. It stays until you run
[`bunny clean`](../tasks/free-space.md), which deletes nested subvolumes first
(btrfs can't delete a subvolume that still contains another one). It never
deletes the subvolume you're currently running from, even if you haven't
rebooted yet.

## Undo from the boot menu

With `[boot] undo_entry = true`:

- bunny adds a small step to the startup image (a dracut module in
  `/usr/lib/dracut/modules.d/90bunny-rollback/`) and rebuilds the image once.
  The new image is built as a separate file and only swapped in when it's
  complete; the old one is saved in the backup folder. This happens before
  that switch's snapshot, so that very generation can be undone from the menu.
  If a startup image is older than the step (made before it, or put back
  from a backup), `bunny plan` says "put the "Undo the last change" step
  back in the startup image" and the switch rebuilds just that image; the
  step itself is left as it is.
- After each switch, bunny writes its entries to `/boot/grub/bunny.cfg`:
  "Undo the last change", and "Earlier versions" (the newest 10
  generations that can be started this way, each a submenu with "Go back
  to this version" and what came after it). `/etc/grub.d/11_bunny` makes
  GRUB read that file right after the system's own entries; bunny installs
  it and runs `grub-mkconfig` once. GRUB reads `bunny.cfg` each time the
  menu is shown, so later changes need no `grub-mkconfig`. (Older versions
  of bunny wrote the undo entry to `custom.cfg`, at the bottom of the menu;
  the next switch moves it.) The undo entry boots
  **the kernel and startup image saved in that generation**, with
  `bunny.rollback=<generation>` added. Using the generation's own kernel means
  everything matches after the swap, even if the change updated the kernel.
- The same switch tidies the menu (shown in `bunny plan` under "Boot menu,
  tidied", once; again only if something brings them back):
  - **Gentoo's theme:** a `GRUB_THEME=` line in `/etc/default/grub` is
    commented out, with a note above it saying so.
  - **"Bunny Linux GNU/Linux":** GRUB's `/etc/grub.d/10_linux` always adds
    " GNU/Linux" to `GRUB_DISTRIBUTOR`. bunny adds `/etc/grub.d/10_bunny`,
    which runs `10_linux` and changes only the titles: "Bunny Linux", its
    submenu "Advanced options", and "Bunny Linux, with Linux 6.12.58" inside
    it. Everything else (kernels, startup images, microcode, settings) is
    still `10_linux`'s own work. `10_linux` is made non-executable, so
    `grub-mkconfig` doesn't list everything twice. If something makes it
    executable again, `10_bunny` prints nothing (the menu says "GNU/Linux"
    again, but nothing is listed twice) and the next switch tidies it.
  - **"Gentoo" on a Bunny Linux system:** when `/etc/os-release` says
    Bunny Linux (`ID=bunny`, from `sys-apps/bunny-release`) but the menu's
    name (`GRUB_DISTRIBUTOR` in `/etc/default/grub`) is still Gentoo's, as on
    a Gentoo install moved to Bunny Linux, bunny adds
    `GRUB_DISTRIBUTOR="Bunny Linux"` at the end of that file. On plain
    Gentoo with bunny, the menu keeps saying Gentoo.
  - **"(EFI BootNext)" entries:** `/etc/grub.d/31_efi_bootnext` is made
    non-executable. "UEFI Firmware Settings" (`30_uefi-firmware`) and other
    systems (`30_os-prober`) stay.
  - **Kept when GRUB is reinstalled:** reinstalling `sys-boot/grub` (an
    update, or a rebuild after a profile change) would put Gentoo's files
    back. Three files, read by Portage for `sys-boot/grub` only, keep the
    tidy-up:
    - `/etc/portage/package.env/bunny-grub` (`sys-boot/grub
      bunny-grub.conf`; if `package.env` is one file, the line is added at
      its end) and `/etc/portage/env/bunny-grub.conf`, which sets
      `INSTALL_MASK="/etc/grub.d/31_efi_bootnext"`: GRUB is installed
      without that file.
    - `/etc/portage/env/sys-boot/grub:2`, a package bashrc that makes
      `10_linux` non-executable just before GRUB's files go in place. It
      can't be left out like `31_efi_bootnext`: `10_bunny` runs it. If you
      already have a file there, bunny leaves it alone.

    A switch also checks the menu again at the end, so if its own emerge
    reinstalled GRUB and put the files back anyway, it tidies them again
    and rebuilds `grub.cfg` ("GRUB was reinstalled in this switch…").

    The same switch also refreshes GRUB's boot code on the EFI partition
    with `grub-install` (both copies `bunny install` made) before the menu
    is rebuilt, so the code that starts the computer matches the new GRUB.
    See [Update your system](../tasks/update.md#when-grub-itself-has-an-update).

  Each file is copied to the switch's backup folder
  (`/var/lib/bunny/backups/<time>/etc/…`) first, then `grub-mkconfig` runs
  once. The files are in `/etc`, so undoing the switch puts them back. With
  `/boot` on its own partition, the menu itself keeps the new titles until
  the next `grub-mkconfig` (a kernel update or switch). Turning `undo_entry`
  off leaves the tidied menu as it is.
- On a normal boot the step does nothing. When the entry is picked, it does
  the same as `bunny rollback` before the system is mounted: saves the current
  system as `bunny-<time>-before-rollback`, swaps a copy of the generation
  in as the new `@` (one step, as above), and names the old one
  `@replaced-<time>`. If any step fails, the current system is left (or put
  back) as it was, and it starts normally.
- On every start, before anything else, the step also checks the disk still
  has an `@`. It only looks (the disk is opened read-only), unless `@` is
  missing: then it puts the newest `@replaced-<time>` back, as described
  above. It only looks when the kernel line says to start `@`
  (`rootflags=subvol=@`, which every Bunny install has). A system that starts
  from another subvolume (an imported layout, or an older `@replaced-<time>`
  picked by hand in the boot menu) is left alone, with no warning. To see
  what your kernel line says:

  ```sh
  grep -o 'rootflags=[^ ]*' /proc/cmdline
  ```

  On a Bunny install you should see `rootflags=subvol=@`.
- `/boot/grub` is part of the system, so the restored system brings back its
  own, older `bunny.cfg`, whose entry would undo one change further back.
  Both `bunny rollback` and the boot-menu undo remove the undo entry (Earlier
  versions stays, since it has its own markers) from the
  restored system (other entries in the file stay). The next switch adds a
  fresh one.
- If `/.snapshots/bunny-state.toml` says the last thing was a rollback to the
  same generation the entry points at, the step does nothing and the system
  starts normally. That covers picking the entry twice, or GRUB remembering
  the last choice.

Limits:

- Nested subvolumes (see above) aren't carried over by the boot-menu undo.
  `bunny rollback` from a running system does carry them.
- The entry needs GRUB, dracut, and the system started with `root=UUID=…`.
  `bunny plan` says if something's missing; everything else still works.
  (Run as yourself on a system whose `/boot` only root can read, `bunny plan`
  can't look, so it says "Boot menu: not checked" and to run it with sudo
  instead of guessing.)

## When `/boot` is its own partition

On an encrypted system, `/boot` is usually the EFI partition, outside `@`
(the boot menu can't read the encrypted disk). Snapshots don't include it, so
on their own they'd keep the newest kernel, whose drivers the restored system
might not have. bunny makes up for that:

- **Each generation keeps its kernel on `/boot`.** Right after a
  generation's snapshot, bunny copies `/boot`'s kernel files (`vmlinuz-*`,
  `initramfs-*.img`, `System.map-*`, `config-*` and microcode images) into
  `/boot/bunny/files/`, and lists which ones that generation had in
  `/boot/bunny/generations/<generation>`. A file that's already there with
  the same contents isn't copied again, so generations that share a kernel
  cost nothing extra. A rebuilt startup image with the same name is kept as
  `<name>~2`, `~3` and so on.
- **There must be room.** bunny leaves 64 MB free on `/boot` for the next
  kernel update. If a copy wouldn't fit, the switch goes ahead and says that
  undoing it can't put the kernel back. `bunny clean` frees space.
- **`bunny rollback` puts the kernel back.** Before changing anything, it
  keeps the current kernel files (for the `before-rollback` generation, so
  the rollback can be undone completely). Then, after the swap, it makes
  `/boot`'s kernel files exactly what that generation had, copying everything
  in before removing anything, and rebuilds the boot menu with
  `grub-mkconfig`. Its question says which kernel you'll get, e.g.
  `The kernel goes back too: 6.12.60 → 6.12.58`, or, when only one kernel
  comes or goes, `The kernels go back too: this removes kernel 6.12.60`. If
  the kernel copy can't be
  made, nothing is changed. If one of the generation's kept files is missing
  from `/boot/bunny/files/` (deleted by hand, say), `/boot` is left exactly as
  it is, never the old kernel with the new startup image, and bunny names
  the missing file: "Couldn't put the kernel back as it was (the copy bunny
  kept of vmlinuz-6.12.58 for bunny-… is missing from /boot/bunny/files, so
  /boot was left as it is)". The boot-menu undo records the same for `bunny
  status`.
- **Older generations** (saved before bunny kept kernels) can still be rolled
  back to; `/boot` just keeps its current kernel, and bunny says so.
- **The boot-menu undo** boots the generation's kernel straight from
  `/boot/bunny/files/`, finding the partition by its UUID. The undo itself
  runs in the startup image, which can't reach `/boot`, so it leaves a note
  in the restored system (`/var/lib/bunny/boot-undo`, the generation's name).
  Early in that first start, the `bunny-finish-undo` service (in OpenRC's
  `boot` runlevel; bunny adds it together with the undo step) runs `bunny
  finish-undo`, which first keeps the newer kernel files for the
  `before-rollback` generation (so you can go forward again with `bunny
  rollback`), then makes `/boot`'s kernel files exactly what that
  generation had, the same way `bunny rollback` does, rebuilds the boot menu
  with `grub-mkconfig`, removes the undo entry (its file is on `/boot` too)
  and clears the note. `bunny status` then says what it did:

  ```
  ✓ Kernel        /boot has kernel 6.12.58-gentoo-dist again, put back after the
                  undo from the boot menu
                  (it had 6.12.60-gentoo-dist from the version you went back from)
  ```

  Lines are wrapped to fit an 80-column console. The "(it had …)" line
  names only the kernels that were taken out of `/boot`; a kernel both
  versions had isn't listed, and when nothing was taken out there's no
  "(it had …)" line. That line shows until your next change.

  If there's no room on `/boot` to keep the newer kernel files, the older ones
  are put back anyway, since the system you're now running needs them.
  `bunny status` then adds, under the Kernel line, that the files "weren't
  kept", and why. You can still go forward to that version, but bunny has no
  kernel files to put back for it.

  If the older kernel couldn't be put back, the note
  stays, bunny tries again at the next start, and `bunny status` shows a
  **Kernel** warning with the reason; `sudo bunny finish-undo` tries again
  straight away. The boot menu is rebuilt every time, even when the kernel files
  already match, because the undone change may have changed the menu too
  (`bunny status` then has no Kernel line about it). If the new menu couldn't
  unlock the disk, the old one is kept. A note is only acted on while that undo is still the last
  thing that happened (an older note that came back with a snapshot is
  dropped). Generations saved before bunny kept kernels, or before it had
  this service, leave `/boot` as it is; then `bunny status` warns if `/boot`'s
  kernel has no drivers in the restored system, and you can pick the older
  kernel under "Advanced options" in the boot menu. That check reads
  `/boot`, which on an encrypted install only root can read: run as
  yourself, `bunny status` says so instead of skipping it quietly:

  ```
  · Kernel        not checked, because /boot can only be read as root
                  To check it too, run with sudo: sudo bunny status
  ```

  (under a Kernel line that's already there, it's the two indented lines
  "Its drivers weren't checked…" instead).
- **`bunny clean`** removes the lists of generations it deletes, and any
  copies no remaining generation uses.

## Requirements

- `/` on btrfs, mounted from a subvolume called `@`
- `/.snapshots` as its own subvolume

The [VM installer](testing-in-a-vm.md) sets this up. Without `/.snapshots`,
bunny still works but says each time that the change can't be rolled back.

*Last checked with bunny 0.2.0.*
