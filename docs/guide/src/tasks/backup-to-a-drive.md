# Back up your files to another drive, with one command

*For anyone with Bunny Linux and a USB drive (or a second drive) who wants
copies of their files that a dead computer can't take. Before this: [Back up
your files and your config](backup.md), which puts your config on GitHub and
does the same by hand. After this: [Set up the same system on another
computer](another-computer.md).*

> **New after bunny 0.3.0:** this comes in the next release. With bunny
> 0.3.0, `bunny backup` isn't there yet: use [the page
> before](backup.md#3-copy-your-files-and-config-to-the-drive).

At the end of this page you'll have:

- everything in `/home` on another drive, next to what's already on it;
- **your bunny config** (`/etc/bunny`) with it, so a new computer can get the
  same programs and settings;
- **a history:** each backup is a folder with all your files as they were
  that day, and a file that didn't change takes no room twice;
- the same command to run again whenever you like: plug the drive in, run
  `bunny backup`, unplug it. Or no command at all: every hour, or every day,
  by itself;
- a line in `bunny status` that says how long ago that was.

> **Warning:** the backup isn't encrypted. Anyone who has the drive can read
> it, unless the drive itself is encrypted. That includes your config, and a
> password you keep in one of its files (a `[files]` source, for example).

## 1. Mount the drive

On your computer, as your user. Plug the drive in, then list your drives:

```sh
lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS
```

You should see your own disk (with `/` and `/home` under MOUNTPOINTS) and
the other drive, usually `sda` or `sdb`, with a partition under it (`sdb1`).
Look at that partition's FSTYPE, its **format**:

- **`ext4` or `btrfs`:** go on. The files on the drive stay as they are.
- **Anything else** (`exfat`, `ntfs`, `vfat`: usual on a drive from Windows,
  a Mac or the shop): bunny can't back up to it yet. Use another drive, or
  format this one, **which erases everything on it**: [Get a USB drive
  ready](backup.md#2-get-a-usb-drive-ready-once).

**To mount** a drive is to connect it to a folder, so you can see what's on
it. Put the partition's name where it says `<your drive's partition>`:

```sh
doas mkdir -p /mnt/backup
doas mount /dev/<your drive's partition> /mnt/backup
```

Neither prints anything when it worked. If a file manager already opened the
drive, it's mounted: use the folder under MOUNTPOINTS instead of
`/mnt/backup` below.

## 2. Back up

Close big programs first (the browser, mail): a file that changes while it's
copied can be copied half-written. Then:

```sh
doas bunny backup /mnt/backup
```

The first time, it measures your files, says where they go and asks:

```text
The first backup to this drive:
  from  /home (48.2 GB)
        and /etc/bunny, your bunny config
  to    /mnt/backup/Bunny backups/desktop (412.0 GB free)
  What's already on the drive stays as it is.
  Old backups are removed: bunny keeps one a day for a month, then one a week.
  Anyone who has the drive can read the backup, unless the drive is encrypted.
Back up now? [Y/n]
```

Press Enter. The first one copies everything, so it can take hours. The line
shows how far along it is and how long it has taken:

```text
  ⠹ Backing up your files  ·  37%  ·  1h 12m
```

The percentage is how much fuller the drive got, compared to the size of your
files. So it can be off a little, and it appears once there's something to
show. On a btrfs drive it moves in steps, about every half a minute. At the end,
`Writing the last of it to the drive` can take a few minutes on a slow drive.
**It worked** when it says:

```text
✓ Backed up your files to:
  /mnt/backup/Bunny backups/desktop/20261230-190500
  363.8 GB free on the drive, 1 backup on it.
```

Then disconnect the drive before you unplug it, so nothing is left
half-written:

```sh
doas umount /mnt/backup
```

**Next time** it doesn't ask any more, and copies only what changed. You can
run the `doas mount`, `doas bunny backup` and `doas umount` lines again, or let
bunny do all three: that's the next step.

**What the names mean:** `desktop` is your computer's name, so one drive can
hold several computers' backups. The last folder is when the backup was made:
year, month, day, then the time, in UTC (the world's common time, so the
folders stay in order when the clocks change).

**Two computers with the same name** don't share a folder: the second one
gets `desktop 2`. bunny tells them apart by the UUID of the file system
`/home` is on (the number it got when it was formatted), which it writes in
`which-home.txt` in each computer's folder. Leave that file there.

So a computer you give a new name goes on in the folder it had. A computer
you **installed again** has a new `/home`, so it starts a new folder with a
full first backup, and the old backups stay as they are until you delete
them. The question before that first backup then ends with:

```text
  This drive already has backups for a computer called "desktop": another
  one, or this one before you reinstalled it. They stay as they are.
  The new ones go in "desktop 2".
```

**Why each backup is complete but takes little room:** bunny uses `rsync`.
A file that's the same as in the backup before isn't copied again: both
folders point at the one copy on the drive (a **hard link**). The file is
only gone when every backup that has it is.

### Old backups go by themselves

So the drive doesn't fill up with them, bunny removes old backups each time a
new one is done. It keeps:

- every backup from the last day;
- for a month, the last one of each day;
- after that, the last one of each week.

When some went, the backup says so:

```text
  Removed 3 old backups. bunny keeps one a day for a month, then one a week.
```

What that means for you: a file you made and deleted again between two backups
that stay can't be brought back once the ones in between are gone. The newest
backup always stays, and when a backup fails, no old one goes.

**To keep one for good,** give its folder another name. Put that backup's name
where it says `<the backup>`:

```sh
doas mv "/mnt/backup/Bunny backups/<your computer>/<the backup>" "/mnt/backup/Bunny backups/<your computer>/<the backup> keep"
```

It prints nothing when it worked. bunny only removes folders with the names it
gives them, in this computer's own folder, so this one stays until you delete it.

**Check it worked:** run the backup again, then list them. The one you renamed is
still there:

```sh
ls "/mnt/backup/Bunny backups/<your computer>"
```

> **If you see this:**
>
> ```text
> ⚠ Couldn't remove every old backup (bunny tries again next time):
> ```
>
> Your new backup is fine. Part of an old one is still on the drive, in a folder
> ending in `.removing`, and the next backup goes on with it. If you see this
> every time, the drive may be damaged: look at it with `doas dmesg | tail`.

> **If you see this:**
>
> ```text
> ✗ Not backed up: /mnt/backup is on the same drive as your system or your files, so a dead drive would take the backup too.
> ```
>
> Usually the drive isn't mounted, so `/mnt/backup` is only an empty folder
> on your own disk. Do step 1 again. Nothing was changed.
>
> If the drive is mounted there, part of your own files are on it too:
> another partition of it belongs to your system, or btrfs joined it with your
> system's drive. To see which drives btrfs joined: `doas btrfs filesystem
> show`. Back up to another drive.

> **If you see this:**
>
> ```text
> ✗ Not backed up: it stopped halfway. Was the drive unplugged?
> ```
>
> The backups before it are whole. Plug the drive in, mount it (`doas umount
> /mnt/backup` first if `mount` says it's already mounted), and run the same
> command again. That one takes longer: a file that was being written when
> the drive went can look right and be damaged, so bunny reads all your files
> and what's already on the drive, and copies only what's missing or
> different. Until then the folder's name ends in `.unfinished`.

> **If you see this:**
>
> ```text
> ✗ Not backed up: the drive is full. What was copied this time was removed again.
> ```
>
> On a full drive bunny deletes none of your backups to make room. It names the
> oldest one; if you don't need it any more, delete it, with its folder's name where it says
> `<the oldest backup>` (check the name twice: this can't be undone):
>
> ```sh
> doas rm -r "/mnt/backup/Bunny backups/<your computer>/<the oldest backup>"
> ```
>
> The other backups stay complete.
>
> If a backup was cut short before, bunny names what's left of it instead:
> a folder ending in `.unfinished`. That was never a whole backup, so delete
> it first, with the same command and that folder's name. (It can hold a file
> you've since deleted from your home folder. If you want that one back, copy
> it out first.)
>
> **Check it worked:** run the backup again. It ends with `✓ Backed up your
> files to:`. If the drive is still full, bunny names the oldest
> backup.

> **If you see this:** `bunny copies your files with rsync, which isn't
> installed`: run `bunny add net-misc/rsync`, then the backup again.

## 3. Let bunny mount the drive from now on

*Optional. Without it, you mount and unmount the drive yourself each time.*

The first backup to a drive ends with the lines that name it in your config:

```text
Next time, bunny can mount this drive by itself. Add this at the end of /etc/bunny/bunny.toml:

    [backup]
    drive = "<your drive's UUID>"

Then plug the drive in and run `bunny backup`, without a folder.
```

Open the config and paste them where the message says, with the long number
it printed for you:

```sh
doas nano /etc/bunny/bunny.toml
```

(If you already have a `[backup]` section, the message shows only the `drive`
line, and it goes right under `[backup]`.) You don't need `bunny switch`
for this line.

**What a UUID is:** a number the drive got when it was formatted. Names like
`sdb1` can change each time you plug something in; this one stays. If the
message is gone, plug the drive in and look for it in the last column:

```sh
lsblk -o NAME,SIZE,FSTYPE,LABEL,UUID
```

From now on, plug the drive in and run:

```sh
bunny backup
```

It asks for your password, mounts the drive, backs up, and unmounts it again.
**It worked** when it says:

```text
✓ Backed up your files to:
  Bunny backups/desktop/20270102-090500
  363.1 GB free on the drive, 2 backups on it.
You can unplug the drive now.
```

If your file manager has the drive open too, bunny leaves that alone and says
where: close it there before you unplug the drive.

> **If you see this:**
>
> ```text
> ✗ Not backed up: the drive named in your config isn't there.
> ```
>
> Plug it in and run the same command again. An encrypted drive has to be
> unlocked first: clicking it in your file manager does that. If you
> formatted the drive again, it has a new UUID: put that one in `drive`.

> **If you see this:**
>
> ```text
> ✗ Not backed up: the drive of an earlier backup is still mounted, and something is using it.
> ```
>
> bunny was stopped from outside before it could unmount the drive, and a
> program still has a file on it open. Restarting the computer clears that.

**How old is the last one?** On your computer, as your user, with or without
the drive:

```sh
bunny status
```

You should see this line among the others:

```text
✓ Backup        backed up 20 minutes ago
```

When the last one is more than 7 days old, the line warns you instead:

```text
⚠ Backup        last backed up 9 days ago
                Plug the drive in, then run:
                  bunny backup
```

It only warns when your config names a drive. Without one, the line starts
with `·` and only says how old the last backup is.

## 4. Back up by itself, every hour

*Optional. Without it, your files are only backed up when you run `bunny
backup`, and `bunny status` reminds you after 7 days.*

This needs the `drive` line from step 3, and one backup on that drive that you
started yourself. On your computer, as your user:

```sh
doas nano /etc/bunny/bunny.toml
```

Add an `every` line under `[backup]`, above or below the `drive` line you have:

```toml
[backup]
every = "hour"
```

`"day"` instead of `"hour"` backs up once a day. Save, close, then:

```sh
bunny switch
```

It shows what it will do, and asks:

```text
Backups by themselves ([backup] every):
  + the bunny-backup service: every hour, when the drive in your config is
    plugged in, what `bunny backup` does.
    The first backup to a drive is still yours to start: bunny backup
```

From now on, a **service** (a program that runs in the background) looks once a
minute. When the last backup is an hour old and the drive is there, it mounts
the drive, backs up, and unmounts it again.

- **You can leave the drive plugged in,** or plug it in now and then. When it's
  there again and the last backup is over an hour old, a new one starts within
  a minute or two.
- **Before you unplug it,** see whether a backup is running: `pgrep -x rsync`
  prints nothing when there's none. If you do pull it out halfway, the backups
  before it stay whole, and the next one goes on from there.
- **You shouldn't notice it.** Everything else on the computer goes first.
- **The same rules as by hand:** the folders in `leave_out` stay out, old
  backups go, and a full drive loses none of your backups. Changing `drive`,
  `leave_out`, or `"hour"` to `"day"` counts from the next backup on, without a
  switch.

**Check it worked:** an hour later, with the drive plugged in:

```sh
bunny status
```

You should see:

```text
✓ Backup        backed up 20 minutes ago
```

> **If you see this:**
>
> ```text
> ⚠ Backup        backed up 5 hours ago, but the last try didn't work
>                 What went wrong:
>                   doas tail /var/log/bunny/backup.log
> ```
>
> The command under it shows why, in the same words as `bunny backup`. The boxes
> in steps 2 and 3 say what to do. bunny tries again an hour later (with
> `"day"`, a day later), or as soon as you unplug the drive and plug it in
> again. To try right away: `bunny backup`.

> **If you see this** in that log:
>
> ```text
> ✗ Not backed up: this computer has no backup on that drive yet, and the first one is yours to start.
> ```
>
> A new drive, or one you formatted again. bunny doesn't fill a drive you didn't
> say yes to. Run `bunny backup` once and answer the question; the rest goes by
> itself.

**To turn it off,** take the `every` line out and run `bunny switch`. The
backups on the drive stay.

## 5. Leave folders out

*Optional. Without it, everything in `/home` is copied, also downloads and
games you could get again, so the drive fills up sooner.*

Name the folders in your config. On your computer, as your user:

```sh
doas nano /etc/bunny/bunny.toml
```

Add a `leave_out` line under `[backup]` (add the `[backup]` line too, at the end
of the file, if it isn't there yet):

```toml
[backup]
leave_out = ["~/Downloads", "~/.cache"]
```

- **`~/Downloads`** is the `Downloads` folder in **everybody's** home folder on
  this computer, not only yours: a backup copies all of `/home`.
- **`/home/<you>/Downloads`**, with your user name where it says `<you>`, is only
  that one.
- A file works too: `"~/big-film.mkv"`.
- Only that folder is left out, with everything in it. A folder with the same
  name somewhere else, like `~/work/Downloads`, is still copied.

`~/.cache` holds what programs can make or download again, so it's a good
first one. You don't need `bunny switch`: each backup reads the list again.

> **Warning:** what you leave out is in no new backup. If the computer's drive
> dies, it's gone. So leave out only what you can get again.

**Check it worked:** the next backup says so, each time:

```text
✓ Backed up your files to:
  Bunny backups/desktop/20270103-090500
  361.0 GB free on the drive, 3 backups on it.
  Left out, as your config says: ~/Downloads, ~/.cache
You can unplug the drive now.
```

**Older backups keep what they have.** So leaving a folder out doesn't free
its room on the drive until you delete the backups that have it.

> **If you see this:**
>
> ```text
> ⚠ In your config's leave_out, but not on this computer (check the spelling):
>     ~/Downlods
> ```
>
> There's nothing with that name, so nothing was left out for it: the backup has
> everything else. Correct the name in the config. If the folder is only on
> another computer that uses the same config, that's fine.

> **If you see this:**
>
> ```text
> ✗ Not backed up: `leave_out` in [backup] has "~/*.iso", and patterns (*, ?, [ or \) don't work there.
>     Where: /etc/bunny/bunny.toml, line 42
>     Fix: Write the name of one folder or file, like "~/Downloads".
> ```
>
> Name one folder or file for each entry, then run the backup again. Nothing was
> copied, because bunny doesn't guess what you meant.

## 6. Get files back

Mount the drive as in step 1, also when bunny mounts it for backups: bunny
unmounts it again each time. The backups are ordinary folders. To see them:

```sh
ls "/mnt/backup/Bunny backups/<your computer>"
```

**One file:** copy it to where you want it. In a file manager, or:

```sh
cp "/mnt/backup/Bunny backups/<your computer>/<the backup>/home/<you>/<your file>" ~/
```

**Everything, on a computer you're using:** for a laptop that died, or to
look through an old backup. bunny copies all the files it has from `/home`
into **one new folder** in your home folder, so nothing you have now is
written over. On that computer, as your user:

```sh
bunny backup /mnt/backup --restore
```

(If your config names the drive, `bunny backup --restore` is enough, and bunny
mounts it for you.) It asks whose files, when the drive has more than one
computer's, then which backup, and what to call the new folder. Enter takes
the newest backup, and the computer's name with the backup's date. Before it
copies anything it shows:

```text
All the files this backup has from /home are copied to a new folder:
  from  laptop, Dec 28 2026, 5:02 PM (48.2 GB)
  to    /home/you/laptop 2026-12-28 (412.0 GB free)
  The files you have now stay as they are, and so does the backup.
Restore now? [Y/n]
```

**It worked** when it says:

```text
✓ Restored your files to a new folder:
  /home/you/laptop 2026-12-28
  Move what you need to where you want it. The backup is still on the drive.
```

In the new folder there's one folder for each user the old computer had. Your
programs' settings are in there too, hidden (their names start with a dot),
and nothing uses them there. Once you've moved what you need, delete the
folder in your file manager, before your next `bunny backup`: the folder is in
`/home` too, so that backup would copy all of it to the drive again.

- **It needs as much free room as the backup is big,** and 1 GB more for the
  system. bunny checks that first.
- **A name that's taken gets a number** (`laptop 2026-12-28 2`). Two backups
  are never mixed in one folder.
- **The permission to run as another user** (setuid) is taken off programs
  in it, and device files are left out. Ordinary files have neither, and a
  drive from someone else could use them to take over your computer.

> **If you see this:**
>
> ```text
> ✗ Not everything was restored: 2 files or folders couldn't be read from the drive:
> ```
>
> The drive was unplugged, or parts of it can't be read any more. What did
> arrive is kept, in a folder whose name ends in `(not complete)`. Plug the
> drive in again and run the same command: it starts over in a folder of its
> own. If the same files fail again, the drive is probably failing: an older
> backup on it may still have them.

> **If you see this:**
>
> ```text
> ⚠ You may not be able to open them: they belong to user number 1001,
>   and here you're number 1000. If they're your files, this fixes it:
> ```
>
> Linux keeps the owner of a file as a number, and you had another one on the
> old computer. Run the command it shows under those lines.

**Everything, on a new install:** once you've logged in as your user, with
the same user name as before:

```sh
doas rsync -aHS "/mnt/backup/Bunny backups/<your computer>/<the backup>/home/" /home/
```

> **Warning:** this one writes over files with the same name in `/home`. It's
> for a new system, not for one you've been using.

Your programs and settings come back another way: [step
7](#7-get-your-system-back-on-a-new-computer).

`-a` and `-H` keep owners, permissions, times and links as they were. `-S`
keeps a virtual machine's disk from growing: a disk that says 100 GB but has
only 10 GB in it takes 10, in the backup and after this command.

**Check it worked:** `ls ~` shows your files. Log out and back in, so your
programs pick up their settings.

**Why the same user name:** your files keep the number of the user they
belong to. The first user on a Bunny install has the same number every time.
If your files turn out to belong to someone else, `doas chown -R <you>:
/home/<you>` makes them yours.

## 7. Get your system back, on a new computer

*For when the computer is gone, or its disk is dead. Your files are step 6;
this is for your programs and settings. If your config is on GitHub, you can
[install from there](../reference/install.md#your-config) instead.*

Each backup has your config as it was that day, in `etc/bunny` next to
`home`. An install can start from it.

**On the live USB**, plug the backup drive in, find it with `lsblk -o
NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS`, and mount it:

```sh
mkdir -p /mnt/backup
mount /dev/<your drive's partition> /mnt/backup
```

See which computers and which backups are on it (under each computer's name,
the last one is the newest):

```sh
ls "/mnt/backup/Bunny backups/"*
```

Then install from that config, with the old computer's name and the backup's
where it says `<your computer>` and `<the backup>`. The quotes are needed,
because there's a space in the path:

```sh
bunny install --config "/mnt/backup/Bunny backups/<your computer>/<the backup>/etc/bunny/bunny.toml"
```

It checks the config before anything is erased:

```text
✓ Your config (/mnt/backup/Bunny backups/…/etc/bunny/bunny.toml) looks good.
```

> **Warning:** the install erases the disk you pick. Check that it's the new
> computer's own disk and not your backup drive. bunny doesn't offer a drive
> that's mounted, so leave the backup drive mounted until the install is
> done.

Give the same user name as before, so your files are yours again in step 6.

**On your new system**, after the restart: mount the drive as in step 1, and
bring over the files that belong to your config but aren't in `bunny.toml`
itself (the ones `[files]` uses, and your other computers' host files):

```sh
doas rsync -a --ignore-existing --exclude=.git --exclude=bunny.lock "/mnt/backup/Bunny backups/<your computer>/<the backup>/etc/bunny/" /etc/bunny/
bunny switch
```

- **`--ignore-existing`** never writes over what the install made. That
  matters for `hosts/<computer name>.toml`: the new one knows the new disk.
  Did you have your own lines in the old one (a graphics card, say)? It's
  still on the drive: copy over the lines that fit this computer.
- **`--exclude=bunny.lock`**: the old lock names the versions you had, and
  Gentoo may not have all of them any more. Without it you get today's
  versions.

**Check it worked:** `bunny status` shows ✓ for your config.

> **If you see this** near the end of the install:
>
> ```text
> ⚠ The first bunny switch didn't finish (the message is above). The system is
>   installed and will start. After restarting, run: sudo bunny switch
> ```
>
> and the message above it says `The source for "…" in [files], …, isn't
> there`: your config uses `[files]`, and those files are still on the drive.
> Restart, then do the "On your new system" part: it brings them over and
> runs the switch.

## What it can't do

- **By itself: every hour or every day,** nothing else yet. It doesn't wait for
  a laptop to be on its charger.
- **`bunny status` doesn't look at the drive.** It says when a backup last
  finished, not whether the drive still works. Once in a while, mount it and
  open a file from the newest backup.
- **The 7 days before it warns can't be changed yet.**
- **bunny doesn't unlock an encrypted drive.** Unlock it first, then run
  `bunny backup`.
- **How many old backups stay can't be changed yet.**
- **The computer's clock has to be right.** Which backups are old depends on it.
  With a clock that's years ahead, all but one a week go.
- **One drive in the config,** and only in `bunny.toml`, not in a computer's
  own file in `hosts/`. Computers that share a config can share the drive:
  each has its own folder on it. For a second drive, give its folder, as in
  step 2.
- **Only `ext4` and `btrfs` drives.** Drives in Windows' formats, a NAS and
  another computer are planned.
- **Only `/etc/bunny` of the system.** The programs themselves aren't in the
  backup (your config brings them back), and neither is anything else you
  changed in `/etc` by hand: [Keep your own system files in the
  config](files.md) brings those along. If `/etc/bunny/bunny.toml` is a
  link, the link is copied: a file it points to in `/home` is in the backup
  under `home`, one anywhere else isn't in it.
- **Only the first backup shows a percentage.** How much a later one will copy
  isn't known until bunny has looked at every file. That includes the one
  after a first backup that was cut short.
- **A copied disk looks like the same computer.** If you copied one
  computer's whole disk to another (with `dd` or Clonezilla), both have the
  same UUID, so bunny can't tell them apart. Use a different drive for each.
- **Another drive mounted inside `/home` isn't copied,** nor is a btrfs
  subvolume you made there. bunny names each one it left out.
- **No patterns in `leave_out`,** like `*.iso`, and no "only these folders".
  A folder with `*`, `?`, `[` or `\` in its name can't be in the list: leave out
  the folder it's in, or rename it.
- **`leave_out` is only for this backup.** [Earlier versions of your
  files](earlier-versions.md) still keep those folders.
- **A drive mounted with compression** (btrfs can do that) may have room for
  more than bunny counts on. The first backup compares your files' size
  without compression to the free space, so it can say they don't fit when
  they just would.
- **Extra file details** (access lists and extended attributes) aren't
  copied. Ordinary files in `/home` don't use them.

*Last checked with bunny 0.3.0 (and this branch, before its release).*
