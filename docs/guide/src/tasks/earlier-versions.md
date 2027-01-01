# Get back an earlier version of a file

*For anyone with Bunny Linux who deleted a file, or saved over it, and
wants it back. Before this: [Undo a change](undo.md), which is for the
system, not your files. After this: [Back up your files and your
config](backup.md), for a copy a dead drive can't take.*

> **New after bunny 0.3.0:** this comes in the next release. With bunny
> 0.3.0, `bunny rewind` isn't there yet.

At the end of this page you'll have:

- a snapshot of everything in `/home` **every hour**, kept on the same
  drive: one an hour for the last day, one a day for a month, then one a
  week;
- one command that lists the earlier versions of any file or folder, and
  brings one back **as a copy next to it**, never over the file you have.

Bunny calls these **earlier versions**, not backups: they bring back a
file you deleted or saved over, but they're on the same drive, so a dead
drive takes them too. For that, also make a copy on another drive
([Back up your files and your config](backup.md)).

## 1. Turn them on (once)

On your computer, as your user. Open your config:

```sh
doas nano /etc/bunny/bunny.toml
```

Add these two lines at the end (or the second line under an existing
`[backup]`):

```toml
[backup]
earlier_versions = true
```

Save with Ctrl+O and Enter, close with Ctrl+X. Then make the system match:

```sh
doas bunny switch
```

The preview shows what it will set up:

```text
Earlier versions of your files ([backup] earlier_versions):
  + the bunny-earlier-versions service: every hour, a snapshot of /home in
    /home/.earlier-versions. Kept: one an hour for a day, one a day for a month,
    then one a week. They're on the same drive, so a dead drive takes them too.
    To get a file back: bunny rewind <file>
```

Answer `y` and Enter. At the end it says:

```text
  ✓ Earlier versions of your files: the first one is taken now, then one every hour.
```

**What it set up:** a service, `bunny-earlier-versions`, that runs all the
time and takes a snapshot of `/home` once an hour. A **snapshot** is a
copy that btrfs (the file system Bunny Linux uses) makes at once and that
takes no room at first: it only grows as your files change afterwards,
because it keeps the old parts. The snapshots are read-only, so nothing
can change them by mistake.

<!-- OpenRC only: another init system replaces this block. -->
> **OpenRC:** the service is an OpenRC service in the `default` runlevel,
> watched by `supervise-daemon`, which starts it again if it stops. It
> looks at the clock every minute rather than sleeping for an hour, so a
> laptop that slept still gets its next snapshot on time.

**Check it worked:**

```sh
bunny status
```

has a line like

```text
✓ File versions newest just now, 1 kept
```

> **If you see this** after `doas bunny switch`:
>
> ```text
> ✗ Earlier versions of your files ([backup] earlier_versions): can't be kept here:
>   /home isn't its own btrfs subvolume (a Bunny install makes it one, @home), so a snapshot of it would hold the whole system.
> ```
>
> Your `/home` isn't laid out the way Bunny's installer makes it (on a
> Gentoo system that got bunny later, or an install onto partitions you
> made yourself). Nothing was changed. Take `earlier_versions` out of
> `[backup]` to go on without them. [The disk layout](../reference/disk-layout.md)
> says what Bunny's layout looks like; moving `/home` to its own subvolume
> by hand isn't covered by this Guide yet.

## 2. Get a file back

On your computer, as your user (no `doas` needed: you can read your own
files in the earlier versions, and nobody else's). Put the file's path
where it says `<your file>`, for example `~/Documents/notes.txt`. A file
you deleted works too:

```sh
bunny rewind <your file>
```

You should see each version it found, newest first:

```text
Earlier versions of /home/you/Documents/notes.txt (3):

   1  Dec 29, 9:14 AM      2.1 KB  the same as now
   2  Dec 28, 5:02 PM      1.9 KB
   3  Dec 20, 11:40 AM     1.2 KB

The times are when each version was saved.
To get one back as a copy next to it (yours stays as it is):
  bunny rewind /home/you/Documents/notes.txt --restore 2
```

The times are when you saved each version, not when the snapshot was
taken. A file that didn't change for hours is listed once.

**Which `notes.txt`?** You can have many files with the same name, so the
folder is part of what you type:

- `bunny rewind ~/Documents/notes.txt` is the one in `Documents`. (`~` is
  short for your home folder, `/home/you`.)
- `bunny rewind notes.txt`, only a name, is the one in **the folder your
  terminal is in**. `pwd` prints which folder that is.
- The first line of the answer always gives the full path, so check there
  that it's the file you mean.
- **A file you moved** keeps its older versions under its **old** path. If
  you moved `notes.txt` from `Documents` to `Work`, ask for both.

> **If you see this:**
>
> ```text
> No earlier versions of /home/you/notes.txt were kept.
>   They're taken every hour, so a file made and deleted between two of them isn't in any.
>
> The same name is elsewhere in your home folder. To see its earlier versions:
>   bunny rewind /home/you/Documents/notes.txt
>   bunny rewind '/home/you/My files/notes.txt'
> ```
>
> There was no `notes.txt` in the folder you named, but bunny found that
> name in other folders of yours. Copy the line for the one you mean and
> run it. bunny lists up to five, and never picks one for you.
>
> It looks for about a second, only in your own home folder, and only in
> the newest earlier version. So a file you deleted or moved before that
> one was taken isn't in this list: name its folder yourself. If there was
> too much to look through, bunny says so.

Pick the one you want and put its number where it says `<number>`:

```sh
bunny rewind <your file> --restore <number>
```

It says where the copy went:

```text
✓ Brought back the version from Dec 28, 5:02 PM as:
  /home/you/Documents/notes (from 2026-12-28 17.02).txt
  Your notes.txt is as it was.
```

Open the copy and check it's the one you wanted. If it is and you want it
in place of yours, rename it yourself. **A file that isn't there any more**
comes back under its own name, where it was.

**A folder** works the same way (`bunny rewind ~/Photos`): the list shows
when each earlier version was taken, and `--restore` copies the whole
folder back next to yours.

**Check it worked:** the copy is there, with the date in its name:

```sh
ls -l <your file's folder>
```

## See how many there are

```sh
bunny rewind
```

```text
31 earlier versions of the files in /home: the newest from Dec 29, 9:00 AM, the oldest from Dec 1, 11:00 PM.
  To see a file's: bunny rewind <file>
```

To take one right now (before a big change to your files, say):

```sh
doas bunny rewind --now
```

## Where they are

In `/home/.earlier-versions`, one folder per snapshot, named after the
time it was taken in UTC (`20261229-140000` is December 29, 14:00 UTC).
Each holds `/home` as it was then, so you can also look through them with
a file manager or `ls`:

```sh
ls /home/.earlier-versions
```

## Turn them off

Set `earlier_versions = false` under `[backup]` in
`/etc/bunny/bunny.toml` (or take the line out), then:

```sh
doas bunny switch
```

The service stops. The earlier versions already kept **stay**, and
`bunny rewind <your file>` still finds them. To delete them all and get
their room back (this can't be undone):

```sh
doas btrfs subvolume delete /home/.earlier-versions/*
```

## What it can't do

- **A dead drive takes them too.** They're on the same drive as your files.
  Copies on another drive are planned; until then, see
  [Back up your files and your config](backup.md).
- **Only files in `/home`.** The system has its own undo
  ([Undo a change](undo.md)), and undoing a change to the system never
  touches your files, nor the other way round.
- **Not a file made and deleted within the hour:** a snapshot only has
  what was there when it was taken.
- **They take room as your files change.** A big file you change often (a
  virtual machine's disk, say) is kept once per earlier version. When the
  drive is nearly full (less than 2 GB or 5% free), no new one is taken
  and the oldest goes each hour instead, so they never fill the drive;
  `bunny status` warns when the newest gets old.
- **Making a file private later doesn't change its earlier versions.** They
  keep the permissions the file had at that hour. If other people use this
  computer and could read the file then, they can still read those
  versions. The weekly ones stay until the drive is nearly full, so that
  can be years. To be rid of them now, delete the earlier versions (all of
  them, for every file) with the last command in
  [Turn them off](#turn-them-off). It works with the service on too: a new
  one is taken within the hour.
- **Only on Bunny's own disk layout,** where `/home` is its own btrfs
  subvolume. Check yours:

  ```sh
  stat -f -c %T /home; stat -c %i /home
  ```

  prints `btrfs` and `256` when it is.
- **No right-click "Earlier versions"** in a file manager yet: it's the
  command for now.

*Last checked with bunny 0.3.0 (and this branch, before its release).*
