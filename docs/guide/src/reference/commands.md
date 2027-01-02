# Every command

`[config]` defaults to `/etc/bunny/bunny.toml`. Commands that change the
system ask for your password by themselves, through sudo or doas
(whichever your system uses; see [`[security]`](config.md#security)).
`--root <folder>` (where offered) points bunny at another system's files: it
reads and writes there and only *prints* commands instead of running them.
That's useful for testing.

## Looking (never change anything)

| Command | What it does |
|---|---|
| `bunny status [config]` | One screen saying whether everything is in order, and what to do if not, ending with a warning when the disk is 90% full or has less than 5 GB free. Add `--check` to exit 1 when anything needs a look (the disk warning included). Every line it can show: [bunny status, line by line](status.md). |
| `bunny diff [config]` | Your config and your system side by side, and how to fix each difference either way. Also lists packages with the locked version but built with other USE flags. Exits 1 if they differ. |
| `bunny check [config]` | Finds mistakes in the config and says which file and line each is on (`Where:`; the main file or this computer's host file) and how to fix it, including package names no package repository has (with close names). It also warns (⚠, without failing) about `[pkg] use` flags the package doesn't have, which emerge ignores without a word, with the closest real flag when one is close, and about flags Gentoo's profile keeps on or off whatever you write ([why](../tasks/use-flags.md#if-gentoo-decides-the-flag)). Names from a listed repository that isn't downloaded yet are checked by the next `bunny plan` instead. |
| `bunny plan [config]` | Shows what a switch would change: packages, USE flags (and ones that do nothing, because the package doesn't have them or Gentoo's profile decides them), services, packages that don't exist, and differences from `bunny.lock`. Needs no admin rights, but where `/boot` can only be read as root (encrypted installs, whose `/boot` is the EFI partition), the boot menu isn't checked and it says so: run `sudo bunny plan` to include it. |
| `bunny hardware` | Looks at the graphics chips (`lspci -nn`, or `/sys/class/drm`) and the processor (`cpuid2cpuflags`, if installed) and prints a [`[hardware]`](config.md#hardware) block to paste into this computer's host file, with notes for NVIDIA (an older card needs an older driver) and for CPU features, and a [`[build]`](config.md#build) `makeopts` worked out from the threads and memory in `/proc` (the smaller of the threads and the memory in GB ÷ 2). |
| `bunny disk [--devices]` | Shows each drive in this computer (from `lsblk`), the one the system runs from first: its name (its biggest file system's label, or the model), kind and size, one sentence about it, a bar, and what's on it with how much is used. "Free" is the free space in what's mounted; "Not set up yet" is space in no partition (from 1 GB). What isn't mounted shows its size, since nobody can tell how full it is. `--devices` adds device names, formats and mount folders. Needs no admin rights; where `lsblk` shows no format (Gentoo can build it without udev), it asks udev, or as root the drive itself (`blkid -p`), and it says when running it as root would help. [See your drives](../tasks/drives.md). |
| `bunny disk --use [<drive>] [--yes]` | Opens (mounts) a drive that has files on it already, in a folder of its own: `/mnt/<its name>`, or the folder `/etc/fstab` gives it. `<drive>` is its name or device name; without one bunny lists the ones it can open and asks. It shows what it will do and asks (`--yes` doesn't, and refuses to choose between several). ext4, btrfs, XFS, exFAT, FAT and NTFS, mounted with `nosuid,nodev`; on the last three the files belong to whoever runs it. Never the drive the system runs from, one that's in use or locked, part of a RAID or LVM, or start-up files. It formats nothing, and prints the line for `/etc/fstab` that opens the drive at every start, without writing it. Needs admin rights. [Open a drive that already has files on it](../tasks/open-a-drive.md). |
| `bunny search <words>` | Searches package names and descriptions. Marks installed ones. When a single word matches nothing, suggests close names. |
| `bunny rollback list` / `bunny generations` | Lists saved generations, numbered, with what each was saved before. |
| `bunny explain [file]` | Explains an emerge message. Without a file, paste it and press Ctrl+D. |
| `bunny repo list [--config file]` | Lists the repositories in `repositories`, each marked "downloaded" or "not downloaded yet: the next switch gets it", after Gentoo's own (always there). |
| `bunny completions bash` (or `zsh`, `fish`) | Prints the script that makes Tab finish bunny's commands and options in that shell, made from bunny's own command list (options bunny passes only to itself are left out). In a terminal it adds a note on stderr saying the line that turns it on; through a pipe, only the script. For package names (`add`, `remove`) and generations (`rollback`) the script asks `bunny tab-names`, a hidden command that only reads: it prints one `name<Tab>description` per line, or exits 1 when no name goes there. Any other shell is refused with exit 2 and nothing on stdout. See [Finish bunny's commands with Tab](../tasks/tab-completion.md). |
| `bunny import -o <file>` | Writes a config describing the system as it is now: packages, services, package repositories (bunny's and any you added), USE flags, accepted licences and the profile. It creates the file's folder if it doesn't exist yet, and never overwrites a file unless you add `--force`. |
| `bunny rewind [<file>]` | Lists the earlier versions of a file or folder in `/home` (with [`[backup] earlier_versions`](config.md#backup)), newest first and numbered: for a file, when each version was saved (its modification time), its size, and "the same as now"; a file that didn't change between snapshots is listed once. A deleted file works too. Only a name means the folder your terminal is in. When there are none, it looks for about a second for the same name in the newest earlier version of your home folder (hidden folders last, links not followed) and lists up to five as commands to paste. Without a file, says how many there are and the newest and oldest. Needs no admin rights: the snapshots keep your files' owners and permissions. |
| `bunny rewind <file> --restore <number>` | Copies that version back next to the file as `<name> (from YYYY-MM-DD HH.MM).<ext>` (local time; ` 2`, ` 3`… when that name is taken), with `cp -a --reflink=auto`, so it's instant on btrfs. Never over the file you have; a file that isn't there any more comes back under its own name. Changes nothing else. |
| `doas bunny rewind --now` | Takes an earlier version now and thins out the old ones, as the `bunny-earlier-versions` service does every hour. |
| `bunny backup [<folder>]` | Copies `/home` to the drive mounted at `<folder>`, as `<folder>/Bunny backups/<computer>/<YYYYMMDD-HHMMSS>/home` (UTC), with rsync: a file that's the same as in the newest backup is a hard link to it. Nothing else on the drive is touched. Once the new backup is whole, old ones of this computer are removed: every one from the last day stays, then the newest of each day for 30 days, then the newest of each week (days and weeks in UTC). A folder with any other name than bunny's stays. While one is removed its name ends in `.removing`; the next backup goes on with what's left. Folders in [`[backup] leave_out`](config.md#backup) aren't copied or measured; a mistake in `[backup]` stops it before anything is written. The first time on a drive it measures `/home`, stops if it won't fit, and asks (`--yes` skips the question). Refused: a folder on the same drive as `/` or `/home`, a network folder, and any format but ext4 and btrfs. While it runs the folder's name ends in `.unfinished`; one that was cut short is gone on from, then removed, by the next backup, which then compares what's in the files instead of only their size and date (slower, once). On a full drive it's removed at once. Without a folder, it uses the drive named in the config ([`[backup] drive`](config.md#backup); `--config <file>` reads another one): finds it by its UUID, makes the same checks before it mounts it, mounts it at `/run/bunny-backup/drive` (`nosuid,nodev`, only root can look in), and unmounts it when the backup is done, failed or stopped with Ctrl+C. A drive that's mounted somewhere else too stays mounted there. After the first backup to a folder, it shows the lines that name that drive. Exits with an error whenever your files aren't backed up. `bunny status` says how long ago the last one was ([Backup](status.md#backup)). New after bunny 0.3.0. See [Back up your files to another drive](../tasks/backup-to-a-drive.md). |
| `doas bunny boot-check [--quiet] [--after-sleep]` | What went wrong at this start (services that didn't start, microcode that didn't load), added as a block to `/var/log/bunny/boot-check.log`. The `bunny-boot-check` service runs it after every start, and elogind's sleep script after waking from sleep (`--after-sleep` marks the block "after waking from sleep"; a check run by hand after the computer slept is marked so too). `bunny status`'s **Start check** line says whether it ran since this start and since the last wake-up. In developer mode a new problem is kept for `bunny report`. Writes only its log and `/var/lib/bunny/boot-check.toml`. See [Every start is checked](status.md#every-start-is-checked). |
| `bunny backup [<folder>] --restore` | The other way round: copies all the files one backup has from `/home` to a new folder in your home folder, `<computer> <YYYY-MM-DD>` (the day of the backup, in your time zone), and writes over nothing. Asks which computer (when the drive has several), which backup (Enter: the newest), the folder's name (`--name <name>` gives it; a taken one gets ` 2`, ` 3`…), then shows the size and the free room before it starts. `--yes` asks nothing and takes the newest backup, but stops when there are several computers. Without `<folder>` it uses the drive in the config, mounted and unmounted as for a backup. Stops before it copies when the files and 1 GB for the system don't fit. Owners (by number), permissions, times and hard links are kept; setuid and setgid are taken off files, and device files left out. The new folder is yours and only you can open it. Its name ends in ` (not complete)` until everything is there, and stays that way when files couldn't be read, the drive went away or you pressed Ctrl+C; on a full disk it's removed again. Exits with an error unless every file arrived. New after bunny 0.3.0. See [Get files back](../tasks/backup-to-a-drive.md#5-get-files-back). |

`bunny backup` also copies your bunny config: all of `/etc/bunny`, when it's
there, to `etc/bunny` in the same backup, next to `home`. Always that folder,
also with `--config <another file>`. [Get your system back, on a new
computer](../tasks/backup-to-a-drive.md#5-get-your-system-back-on-a-new-computer)
says how to install from it.

## Changing (show the plan and ask first)

| Command | What it does |
|---|---|
| `bunny switch [config]` (also `bunny apply`) | Makes the system match the config. Keeps packages at their locked versions. Afterwards it removes generations older than the newest 10 (`[generations] keep`; 0 turns it off) with one line saying how many, and warns when the disk is 90% full or has less than 5 GB free. |
| `bunny add <names> [--config file]` | Adds packages to the config, then switches. |
| `bunny add --flatpak <IDs> [--config file]` | Adds Flatpak apps (by ID, like `org.videolan.VLC`) to `[flatpak] apps`, then switches. An app that's already installed isn't downloaded again and stays yours (bunny never removes it). Refuses an app installed from a file or another remote, and says why. |
| `bunny remove <names> [--config file]` | Removes packages from the config, then switches. |
| `bunny repo add <name> [--config file]` | Adds a repository from [Gentoo's list](https://repos.gentoo.org) to `repositories`, then switches (which downloads it). First it checks the name is on the list and shows the repository's description; the plan then shows the trust note. A name that isn't on the list changes nothing. It writes the same line you could write by hand; bunny never adds a repository unless you ask. With `--root` (a test root), the name is checked at the switch instead. |
| `bunny repo remove <name> [--config file]` | Takes a repository out of `repositories`, then switches (bunny stops using it; its files stay in `/var/db/repos/<name>` until you delete them). Before that, it lists installed packages that came from it (from `/var/db/pkg/*/*/repository`), since they can't be updated without it. |
| `bunny update [config] [--sync]` | Syncs the package tree, updates Portage on its own first when a new version of it is available, updates everything else, records new versions in the lock. Syncs at most once a day: if the tree was synced less than 24 hours ago (the newest of `/var/db/repos/gentoo/metadata/timestamp.chk`, `.git/FETCH_HEAD` and bunny's own note `/var/lib/bunny/last-sync`), it skips the sync for every repository and says "The package tree was synced at 2:52 PM, so bunny uses that." `--sync` syncs anyway. When GRUB was updated, it also refreshes GRUB's boot code on the EFI partition with `grub-install` (as `switch` does too). Keeps going when a package fails (`emerge --keep-going=y`): the rest is updated, the summary starts "⚠ Updated, except N packages" and lists each package held back with why (the step that failed and its log, or the failed package it needs); see [When one package fails](../tasks/update.md#when-one-package-fails). See [Update your system](../tasks/update.md#once-a-day-when-bunny-skips-the-sync). |
| `bunny lock [config]` | Accepts the system as it is now: writes `bunny.lock` from the installed versions and the USE flags they were built with. |
| `bunny rollback [number]` | Puts the system back to a generation (the last switch if no number). Takes effect after a reboot. |
| `bunny clean [--keep N]` | Removes old generations and rollback leftovers, after asking. Keeps the newest 5 by default. |
| `bunny secure-boot enroll [--yes]` | Puts your own Secure Boot keys (made by a switch with `[boot] secure_boot = true`) into the firmware, keeping Microsoft's, and with any you added to sbctl yourself (in `/var/lib/sbctl/keys/custom`). GRUB only: with Limine it stops and says so. Checks the firmware is in Setup Mode and that GRUB's boot files and the newest kernel are signed (and lists older kernels and undo copies that aren't), shows what it will do and asks (Enter means no). Never turns Secure Boot on itself; says to restart, and to turn it on in the firmware if `bunny status` doesn't say "on" after. See [Secure Boot](../tasks/secure-boot.md). |
| `bunny wifi` | Joins a Wi-Fi network: scans, lists the networks by signal (`1. Home-5G  ▂▄▆█  secured`; on the plain Linux console, `TERM=linux`, `████`/`███░`… since its fonts have no ▂ or ▆), the 10 strongest first and then "Type m for more (32 networks)." when there are more (`m` shows all; any number from the whole list works), asks "Which one? [1]", then "Show the password as you type? [y/N]" (Enter: hidden), then the password, and connects. After joining it waits, up to 20 seconds ("Waiting until this computer is online (up to 20 seconds)…" when it isn't at once), until the Wi-Fi device has a default route (an address from the router) and `distfiles.gentoo.org` looks up (`getent hosts`), then says `✓ Connected to <network>, and online.`; otherwise `⚠ Joined <network>, but the router hasn't given this computer an address yet…` (no address on the Wi-Fi device apart from a link-local one), `⚠ Joined <network> and got an address, but the router gave no way out to the internet…` (an address, no default route) or `⚠ Joined <network> and got an address, but names don't look up yet (DNS…)`, and exits 0 either way (it did join). If joining fails with a typed password, it offers "Type the password again, showing it this time? [Y/n]" (once). With NetworkManager, nmcli asks for the password itself, with `--show-secrets` when it's shown; it's never on a command line. Uses NetworkManager when it's running, otherwise iwd; with iwd the password goes into iwd's own file for the network (`/var/lib/iwd/<name>.psk`, root only) and iwd remembers it. On an installed system whose config doesn't start iwd at boot, it offers to add it (`services`, and the package if needed), shown as a plan and applied with a switch. With neither iwd nor NetworkManager installed, it stops and shows the lines that add iwd to your config. |
| `bunny publish [repository]` | Sends your config folder (`/etc/bunny`) to a GitHub repository, with your own GitHub sign-in (needs `gh auth login` first, as yourself). The first time, it starts the folder's git history if there's none, makes the repository (private; `my-system` unless you name one, like `laptop-config` or `you/laptop-config`) and connects the folder to it; after that it commits what changed ("Saved with bunny publish") and sends it. `--dry-run` shows the exact commands; `--yes` doesn't ask. Root's git asks your `gh` for the password each time (`runuser … gh auth git-credential`), so nothing is copied into root's files. A repository that's public gets a warning, and Enter means no. It also lets your user read the folder's history: it adds the folder to git's `safe.directory` in `/etc/gitconfig`, once (without it, `git log` there as yourself says "detected dubious ownership", since the folder belongs to root). |

`switch`, `add`, `remove`, `repo add`, `repo remove` and `update` take:

- `-y` / `--yes`: skip the questions. **Removing packages from the system
  still asks**, even with `--yes`. Without `--yes`, it asks a second time
  only when emerge wants to remove more than the plan showed (usually
  dependencies nothing else uses).
- `-v` / `--verbose`: show emerge's full output as it runs, and let emerge ask
  its own questions, instead of bunny's list and progress line.

## Installing

| Command | What it does |
|---|---|
| `bunny install` | Erases a disk and installs Bunny Linux on it, from a live USB. Shows exactly what will be erased and asks you to type the disk's name, then sets up your config (a starter one, or yours with `--config`) and applies it. Options and every step: [bunny install, in detail](install.md). |

## Developer mode

| Command | What it does |
|---|---|
| `bunny report [--dry-run] [--yes]` | Sends recorded commands that haven't been sent yet as one GitHub issue. `--dry-run` shows what would be sent. Needs `[dev] report` on; see [Developer mode](developer-mode.md). |

## One at a time

Only one command that changes the system runs at a time. If another is
still going (say a long `bunny update` in another terminal), bunny says so
and changes nothing. If something fails before the system was touched
(the snapshot, the startup image), `add` and `remove` put the config back
too.

## How questions work

- **`[Y/n]`**: Enter means yes. Used when the change can be undone (a snapshot
  is taken first).
- **`[y/N]`**: Enter means no. Used when it can't be undone (`clean`, or a
  switch on a system without `/.snapshots`).
- **Erasing a disk** (`bunny install`) asks you to type the disk's name
  instead, so it can't happen by pressing Enter.
- Anything other than yes or no is asked again rather than guessed.

## Exit codes

| Code | Means |
|---|---|
| 0 | It worked (or you answered no, and nothing was changed). |
| 1 | Something went wrong. bunny says what. |
| 4 | Stopped because of what was typed, and nothing was changed: a package name that doesn't exist, a mistake in the config, or no password at sudo's or doas's question (Ctrl+C there included). |

`bunny diff` has its own: 0 when there are no differences, 1 when there are.
