# Open a drive that already has files on it

*For anyone with a second drive or a USB drive full of files: games, photos,
or a drive that came out of a Windows computer. Before this: [See your drives
and how full they are](drives.md). After this: [Back up your files to another
drive, with one command](backup-to-a-drive.md).*

> **New after bunny 0.3.0:** this comes in the next release. With bunny
> 0.3.0, `bunny disk --use` isn't there yet.

At the end of this page you'll have:

- the drive's files in a folder of their own, like `/mnt/my-games`;
- if you want it, the drive there again after every restart.

Nothing on the drive is erased or formatted.

**If you use a full desktop** (KDE Plasma, GNOME and others), its file manager
opens a drive when you click it, and for a USB drive you use now and then
that's enough. This page is for a desktop that doesn't, for a computer without
one, and for a drive that should be there at every start.

## 1. Open it

On your computer, as your user. Plug the drive in, then:

```sh
bunny disk --use
```

It asks for your password, because only the administrator may open drives.
With more than one drive to choose from, it lists them:

```text
Drives you can open:

  1. My Games  (4.0 TB, hard drive, WDC WD40EZRZ, /dev/sda1)
  2. Photos  (64 GB, USB drive, /dev/sdb1)

Which one? (1–2):
```

Type its number and press Enter. bunny shows what it will do:

```text
Open this drive as it is:
  My Games  (4.0 TB, hard drive, WDC WD40EZRZ, /dev/sda1)
  Its files will be in /mnt/my-games
  Nothing on it is erased.
Open it? [Y/n]
```

Press Enter. **It worked** when it says:

```text
✓ My Games is open. Its files are in:
    /mnt/my-games
```

Opening a drive in a folder is called **mounting** it. The folder is named
after the drive. If a folder with that name has files in it already, bunny
leaves it alone and uses `my-games-2`.

If you know the drive's name, you can skip the list:

```sh
bunny disk --use "<the drive's name>"
```

> **If you see this:**
>
> ```text
> Its top folder isn't yours, so you can't add files there yet.
> ```
>
> Linux drives remember who owns each file, and a freshly formatted one
> belongs to the administrator. The line under the message makes the drive's
> top folder yours. It changes nothing about the files that are on it:
>
> ```sh
> doas chown <you>: /mnt/<the drive's folder>
> ```
>
> Drives in Windows' formats don't remember owners, so bunny makes all their
> files yours while the drive is open.

## 2. Open it at every start

*Optional. Without it, the drive is closed after a restart, and you run
`bunny disk --use` again.*

Linux reads `/etc/fstab`, a list of drives, each time it starts. bunny shows
the line for yours but doesn't write it. It looks like this, with your drive's
own number:

```text
    UUID=<your drive's number>  /mnt/my-games  ext4  nosuid,nodev,nofail  0 0
```

Open the file, and paste the line bunny showed you on a new line at the end:

```sh
doas nano /etc/fstab
```

Save with Ctrl+O and Enter, and leave with Ctrl+X.

> **Warning:** don't change the lines that are there. Your system needs them
> to start.

**Check it now, not at the next start.** Close the drive, then let Linux open
everything on the list:

```sh
doas umount /mnt/<the drive's folder>
doas mount -a
ls /mnt/<the drive's folder>
```

The first two print nothing when they worked, and the last one shows your
files. If `mount -a` complains, it names the line that's wrong.

**What the words on the line mean:**

| | |
|---|---|
| `UUID=…` | The number the drive got when it was formatted. Names like `sda1` can change when you plug something in; this stays. |
| `/mnt/my-games` | The folder. |
| `ext4` | The drive's format. |
| `nosuid,nodev` | A program on the drive can't get administrator rights by itself. |
| `nofail` | The computer also starts when the drive isn't there. |
| `uid=…,gid=…` | Only for Windows' formats: the files are yours. |
| `iocharset=utf8` or `utf8` | Only for Windows' formats: letters like é stay right in file names. |
| `0 0` | Linux doesn't check the drive for errors before it starts. A damaged extra drive could otherwise stop the start. |

`/etc/fstab` belongs to your system, so [undoing a change](undo.md) also puts
back the list as it was then. If the drive doesn't open after an undo, add the
line again.

## 3. Before you unplug it

Linux keeps some of what you copied in memory for a while. Closing the drive
writes the rest:

```sh
doas umount /mnt/<the drive's folder>
```

It prints nothing when it's done. Then you can pull the drive out.

> **If you see this:** `target is busy`: a program still has a file on the
> drive open, or a terminal is in its folder. Close it, or type `cd` in that
> terminal, and try again.

## When it can't be opened

`bunny disk --use` says why. Nothing is changed.

| It says | What to do |
|---|---|
| "it's open already. Its files are at …" | Use that folder. |
| "Linux recognises nothing on it. It may be new" | A new drive has to be formatted first: [Get a USB drive ready](backup.md#2-get-a-usb-drive-ready-once). **That erases what's on it.** |
| "it's locked (encrypted)" | Click it in your file manager and type its password. bunny can't unlock drives yet. |
| "it's one of a set of drives" | RAID, LVM or ZFS: the drives only work together, and bunny can't open those. |
| "bunny can't tell it apart from another drive" | It's an exact copy of one, or one btrfs spans both. Unplug the copy. |
| "it's on the drive your system runs from" | bunny leaves that drive alone, also when Windows is on it. |
| "it holds a computer's start-up files", or "it holds Windows' repair tools" | Nothing of yours is on that part of the drive. |

> **If you see this:**
>
> ```text
> ✗ Couldn't open Photos. Nothing on it was erased.
>   The Linux kernel you're running can't read its format.
> ```
>
> Usually an update brought a new kernel and the computer hasn't restarted
> since. Restart, then try again.

> **If you see this:** `Couldn't open …` **about a Windows drive:** Windows
> leaves a drive half-open when it shuts down, so that it starts faster. Start
> Windows with the drive plugged in, choose **Restart** (not Shut down), and
> unplug the drive once Windows has closed.

## Check it worked

```sh
bunny disk
```

Your drive now says `In use: its files are at /mnt/my-games.`, and how much
room is left.

## What it can't do

- **Only these formats:** ext4, btrfs and XFS (Linux), exFAT and FAT (USB
  drives, cameras), and NTFS (Windows). Not a Mac's own format.
- **No locked drives, and nothing in a RAID or LVM,** as above.
- **Not the other parts of your system's own drive,** such as Windows next to
  Bunny.
- **You can't pick the folder.** For another one, use the `mount` command
  yourself.
- **The line isn't in `bunny.toml`.** It doesn't come along to another
  computer. That's planned.
- **It doesn't format or erase drives.** That's planned, as another job of
  the same command.

*Last checked with bunny 0.3.0 (and this branch, before its release).*
