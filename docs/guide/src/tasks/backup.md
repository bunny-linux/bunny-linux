# Back up your files and your config

*For anyone with Bunny Linux who wants a copy of their files and their
config somewhere a dead disk or a lost laptop can't take. Before this:
[Get back an earlier version of a file](earlier-versions.md). After this: [Set up the same system on another
computer](another-computer.md), which is also how you'd put the system back.*

At the end of this page you'll have:

- **your config** (`/etc/bunny`: `bunny.toml`, `bunny.lock`, your host
  file) in a private GitHub repository, and a copy on a USB drive;
- **your files** (everything in `/home`) copied to a USB drive, with one
  command to run again whenever you like;
- and the commands that put both back.

> **Warning:** generations are **not** backups. They let you undo a change
> to the system, but they live on the same disk as everything else, so a
> dead disk, a stolen laptop or a mistake with a disk tool takes them too.
> And a rollback never touches `/home`, so it can't bring back a file you
> deleted. [Undo a change](undo.md) says exactly what a rollback covers.

## What to back up, and what not

| What | Where it is | Why |
|---|---|---|
| Your files | `/home` | Documents, photos, dotfiles, browser profiles. Nothing else has a copy. |
| Your config | `/etc/bunny` | With it, a fresh install becomes your system again (same programs, settings and versions). |
| The system itself | everything else | **Not needed:** your config rebuilds it. That's the point of Bunny Linux. |

Not covered by this page: changes you made by hand outside bunny (a file
edited in `/etc` that isn't in your config; [Keep your own system files in
the config](files.md) is how to bring those under bunny), and your Secure
Boot keys (after a reinstall you make new ones: see
[Secure Boot](secure-boot.md)).

## 1. Your config: send it to GitHub

On your computer, as your user. If you haven't yet, sign in to GitHub and
publish, as [What to do first](../start/after-installing.md#keep-your-config-in-git)
explains step by step:

```sh
bunny publish
```

It shows what it will do and asks first. Run it again after every change
you want to keep: it saves what changed in a new commit and sends it.

**Check it worked:**

```sh
git -C /etc/bunny status --short
```

prints nothing when everything is saved, and

```sh
git -C /etc/bunny log -1 --format='%cr: %s'
```

shows when the last commit was made (`2 minutes ago: …`). Your repository
on GitHub shows the same commit.

**Skipping it** costs you the history of your changes and the one-command
install on another computer; the USB copy in step 3 still has the files.

## 2. Get a USB drive ready (once)

You need a USB drive (or an external disk) with room for your `/home`.
See how much that is:

```sh
doas du -sh /home
```

Plug the drive in, then list the disks:

```sh
lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS
```

You should see your own disk (with `/`, `/home` and `/boot` under
MOUNTPOINTS) and the USB drive, usually `sda` or `sdb`, with a partition
under it (`sdb1`) and **nothing** under MOUNTPOINTS. Match it by its SIZE.
In the commands below, put that partition's name where it says
`<your drive's partition>` (for example `sdb1`).

> **Warning:** check the name twice. Your own disk is usually `nvme0n1` or
> `vda`, and its partitions have MOUNTPOINTS. Never use those.

**The drive needs a Linux file system** (`ext4` or `btrfs` in the FSTYPE
column), so it can keep your files' owners and permissions. A drive formatted
for Windows or macOS (`exfat`, `vfat`, `ntfs`) can't. If yours is one of
those, format it for Linux once:

> **Warning:** formatting **erases everything on the drive**. Copy anything
> you want from it first.

```sh
doas mkfs.ext4 -L backup /dev/<your drive's partition>
```

It asks to confirm only if the drive already has something on it (type `y`
and Enter) and ends with `Writing superblocks and filesystem accounting
information: done`. Run `lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS` again:
the partition now says `ext4` and `backup`. (Still empty? Your user's
`lsblk` reads them from what the system noted when the drive appeared; run
it as `doas lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS` to have it read
the drive itself.)

## 3. Copy your files and config to the drive

> **After bunny 0.3.0** one command copies your files and your config, and
> keeps a history: [Back up your files to another drive, with one
> command](backup-to-a-drive.md). It does all of this step. With bunny
> 0.3.0, go on here.

Close big programs first (the browser, mail): a file that changes while
it's copied can be copied half-written. Then, on your computer, as your
user:

```sh
doas mkdir -p /mnt/backup
doas mount /dev/<your drive's partition> /mnt/backup
doas rsync -aH --info=progress2 /home/ /mnt/backup/home/
doas rsync -aH /etc/bunny/ /mnt/backup/etc-bunny/
```

What each line does:

- **`mkdir`** makes an empty folder to see the drive through (once).
- **`mount`** connects the drive to that folder.
- **The first `rsync`** copies everything in `/home`, keeping owners,
  permissions, times and links (`-a`) and hard links (`-H`). It shows how
  far along it is. The first time copies everything; after that, only
  what changed, so it's quick.
- **The second** copies your config the same way.

If `rsync` isn't there (`doas: rsync: command not found`), install it and
run the copy again:

```sh
bunny add net-misc/rsync
```

**Check it worked:**

```sh
doas du -sh /home /mnt/backup/home
```

The two sizes should be about the same. And:

```sh
ls /mnt/backup/home /mnt/backup/etc-bunny
```

shows your user's folder and `bunny.toml`, `bunny.lock` and `hosts`.

Then disconnect the drive before you unplug it, so nothing is left
half-written:

```sh
doas umount /mnt/backup
```

It prints nothing when it worked. Next time, plug the drive in and run the
lines from `doas mount` to `doas umount` again.

**Why there's no `--delete`:** a file you delete from `/home` stays on the
drive. That's on purpose: it means a deleted file can still be found in
the backup. The drive fills up a little faster; once in a while, compare
and tidy it by hand.

## 4. Putting it back

**Your config, on a new install:** the install takes it straight from
GitHub, or from the drive. [Set up the same system on another
computer](another-computer.md) walks through it.

**Your files**, once the system is installed and you've logged in as your
user (same user name as before), with the drive plugged in:

```sh
doas mkdir -p /mnt/backup
doas mount /dev/<your drive's partition> /mnt/backup
doas rsync -aH --info=progress2 /mnt/backup/home/ /home/
doas umount /mnt/backup
```

**Why the same user name:** rsync gives each file back to its owner by
name, and the folder keeps its old name. With the same user name, your
files land in your home folder and are yours again. With a different
name, they land in `/home/<old name>` instead of your new home, and their
owner is whichever account has the old one's number (rsync falls back to
the number when a name doesn't exist), which may not be you. Use the same
name, or fix it afterwards with `doas chown -R <new name>: /home/<old name>`
and move the files over.

Check it worked: `ls ~` shows your folders again. Log out and back in so
programs pick up your settings.

**Only one file back:** mount the drive as above and copy it, for example
`cp /mnt/backup/home/<you>/Documents/<file> ~/Documents/`.

## What it can't do

- **It's not automatic.** You run step 3 yourself. After bunny 0.3.0, [`bunny
  backup`](backup-to-a-drive.md#4-back-up-by-itself-every-hour) can back up
  your files by itself; until then, a weekly reminder in your calendar works.
- **One copy, not a history.** The drive has the newest version of each
  file; a file you changed by mistake is overwritten at the next copy. For
  older versions on the same drive, turn on [earlier
  versions](earlier-versions.md) (every hour, after bunny 0.3.0); for a
  history on another drive, [`bunny backup`](backup-to-a-drive.md) keeps one
  (after bunny 0.3.0 too).
- **The drive isn't encrypted.** Your Bunny Linux disk is, but a copy on a
  plain USB drive can be read by anyone who finds it. Keep it somewhere
  safe. Encrypting the backup drive isn't covered here yet.
- **Extra file details** (access lists and extended attributes, `-A` and
  `-X` in rsync) aren't copied, because a minimal Bunny system's rsync may
  be built without them. Ordinary files in `/home` don't use them.
- **The system itself isn't copied.** It comes back from your config: a new
  install with the same `bunny.toml` and `bunny.lock` is the same system.

*Last checked with bunny 0.2.0.*
