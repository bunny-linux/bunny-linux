# See your drives and how full they are

*For anyone who wants to know which drives are in the computer, what's on
them and how much room is left. Before this: [Check that everything is in
order](status.md). After this: [Open a drive that already has files on
it](open-a-drive.md), or [Free up space](free-space.md), if one is full.*

> **New after bunny 0.3.0:** this comes in the next release. With bunny
> 0.3.0, `bunny disk` isn't there yet.

At the end of this page you'll know what each drive is for, without having
to know names like `/dev/nvme0n1p2`.

## See them

On your computer, as your user:

```sh
bunny disk
```

On its own it only looks: it never changes anything, and it doesn't ask for your
password. You should see each drive, the one your system runs from first:

```text
3 drives in this computer:

This computer  (SSD, 1.0 TB, Samsung SSD 990 PRO 1TB)
  Bunny Linux runs from it.

  █░▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░
  █ Start-up files                         300 MB used
  ▓ Bunny Linux and your files, encrypted  380 GB used
  ░ Free                                   615 GB

Games  (hard drive, 4.0 TB, WDC WD40EZRZ)
  In use: its files are at /mnt/games.

  ██████████████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░
  █ Games  1.2 TB used
  ░ Free   2.8 TB

CT2000MX500SSD1  (SSD, 2.0 TB)
  Nothing on it that Linux recognises. It may be new.

This only looks: nothing was changed.
To let bunny look closer at what it can't tell: doas bunny disk
To see device names too: bunny disk --devices
```

**How to read it:**

- **The name** is "This computer" for the drive your system runs from. Any
  other drive has the name someone gave it (its **label**), or the maker's
  name for it if it has none.
- **The bar** is the whole drive. Each kind of block is one part of it, and
  the list under the bar says which. `░` is free.
- **Bunny Linux and your files** share one part on purpose, so neither runs
  out while the other has room ([The disk layout](../reference/disk-layout.md)).
  "Encrypted" means it's locked when the computer is off.
- **Start-up files** are the kernel and the boot menu.
- **Not set up yet** (`·`) is room that belongs to no part of the drive, so
  nothing can use it now.

Sizes are counted the way the box says it (1 TB is 1000 GB). Some tools
count in 1024s and show a smaller number for the same drive.

## What it says about a drive

| It says | What it means |
|---|---|
| "In use: its files are at …" | It's **mounted**: its files show up in that folder. |
| "Not mounted (opened) now, so bunny can't see how full it is." | There's something on it, but it isn't opened. A desktop's file manager usually opens it when you click it. So does `bunny disk --use`: [Open a drive that already has files on it](open-a-drive.md). When there's such a drive, the last lines say so. |
| "Nothing on it that Linux recognises. It may be new." | Linux found no files or partitions. That's what a new drive looks like, but it isn't proof that it's empty. |
| "Locked: it opens with its password." | It's encrypted (LUKS, Linux's own way). |
| "bunny can't tell what's on it. It isn't empty: …" | It may be one of a set of drives that work together (RAID, LVM, ZFS), or in a format Linux doesn't know. Don't format it because it looks odd. |
| "In use, together with another drive." | One btrfs spans both drives. |
| "Kept free by Windows" (in the list) | A small part Windows sets aside for itself. No files are in it. |
| "In use as swap" | Linux uses it as room for what doesn't fit in memory. |

## When bunny can't tell what's on a drive

As your user, bunny only knows what Linux noted about each drive when it
was plugged in or formatted. When that says nothing (a new drive, say), the
last lines tell you how to let bunny read the drive itself:

```text
To let bunny look closer at what it can't tell: doas bunny disk
```

```sh
doas bunny disk
```

It asks for your password, because only the administrator may read a whole
drive. It still changes nothing. (With `sudo`, bunny says `sudo` there.)

## The device names

Other tools and guides ask for names like `/dev/sda1`. To see them, with
each part's format and folder:

```sh
bunny disk --devices
```

```text
Games  (hard drive, 4.0 TB, WDC WD40EZRZ, /dev/sda)
  In use: its files are at /mnt/games.

  ██████████████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░
  █ Games  1.2 TB used
      /dev/sda1, ext4, at /mnt/games
  ░ Free   2.8 TB
```

> **Warning:** these names can change when you add or remove a drive, or
> even from one start to the next. Look again right before you use one in a
> command that erases something.

> **If you see this:**
>
> ```text
> ✗ Couldn't see this computer's drives. Nothing was changed.
>   bunny asks the program lsblk for them. To see what's wrong with it, run: lsblk
> ```
>
> `lsblk` belongs to `sys-apps/util-linux`, which every Gentoo and Bunny
> system has. Run `lsblk` on its own: its message says what's wrong.

## Check it worked

`bunny disk` starts with how many drives it found. If one you plugged in is
missing, compare with what Linux itself sees:

```sh
lsblk -d -o NAME,SIZE,MODEL
```

A drive that isn't in that list either isn't seen by the computer: check
its cable, or try another USB port.

## What it can't do

- **It doesn't erase or format anything yet.** Erasing a drive, setting one up
  for backups and splitting its space are planned, as jobs in this same
  command. Opening one is there: [Open a drive that already has files on
  it](open-a-drive.md).
- **How full a drive is, if it isn't mounted:** Linux only knows that once
  it's opened.
- **How much of the space is your files and how much is the system:** they
  share one part. To see what takes the room, use
  [Free up space](free-space.md).
- **Drives on other computers** (a NAS, a network folder) aren't listed,
  nor are CDs and DVDs.
- **On the plain console** (no desktop) the bar uses `#` and `=` instead of
  `▓` and `▒`, because its fonts don't have those.

*Last checked with bunny 0.3.0 (and this branch, before its release).*
