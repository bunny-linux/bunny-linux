# What bunny changes on your system

Everything bunny writes, so nothing is a mystery.

| File | What it is |
|---|---|
| `/var/lib/portage/world` | Gentoo's list of wanted packages. bunny writes it from `packages`, plus the `[security]` tool and bunny's own package. |
| `/etc/portage/package.use/zz-bunny` | USE flags from your config, with `[hardware]`'s `*/* VIDEO_CARDS:` and `*/* CPU_FLAGS_X86:` lines first. Named so Portage reads it **last**, so it wins. |
| `/etc/portage/package.use/00-bunny-kept` | package.use lines bunny can't manage yet (version ranges like `<pkg-2`, wildcards, and graphics-card or CPU-feature lines that `[hardware]` doesn't set), copied word for word. |
| `/etc/portage/make.conf` (bunny's block at the end only) | `MAKEOPTS`, `CFLAGS`, `RUSTFLAGS`, global `USE`, `L10N` and `FEATURES` from [`[build]`](config.md#build), between `# BEGIN bunny` and `# END bunny`. Only when they differ from what the file already says. The rest of the file is kept; if make.conf is a folder, the block is in `zz-bunny` there. |
| `/etc/portage/package.accept_keywords/zz-bunny` | Testing versions allowed by `[pkg] keywords`. Only when your config has some. Other files in the folder are left alone; a single-file `package.accept_keywords` is moved into the folder as `00-yours`. |
| `/etc/portage/package.license/zz-bunny` | Licences accepted by `[pkg] license`, and `[system] licenses` as a `*/* -* …` line. Only when your config has some. Other files in the folder are left alone; a single-file `package.license` is moved into the folder as `00-yours`. |
| `/etc/portage/repos.conf/bunny-<name>.conf` | One per repository in [`repositories`](config.md#repositories), with its git address from Gentoo's list. Removed when the repository leaves your config. A single-file `repos.conf` is moved into the folder as `00-yours.conf`. |
| `/var/db/repos/<name>` | The repositories' files, downloaded with `emaint sync`. |
| `/etc/portage/package.mask/zz-bunny-lock` | The [version pins](lock-and-pins.md) from `bunny.lock`. |
| `/etc/portage/package.mask/zz-bunny-glibc` | Keeps out every glibc older than the one you have, because [glibc can't go back to an older one](../tasks/when-things-go-wrong.md#glibc-cant-go-back-to-an-older-version). Written again at each switch. |
| `/etc/sudoers.d/bunny` or `/etc/doas.conf` | Admin rights for the `wheel` group, from [`[security]`](config.md#security). Only if that section is in your config. |
| `/etc/group` (`wheel` only) | `admins` from `[security]` are added with `gpasswd`. Nobody is ever removed. |
| `/etc/runlevels/default/*` | Services from `services` (and `[desktop]`), added with `rc-update`. `elogind` goes in `/etc/runlevels/boot/`. A service whose package a switch removed is taken out with `rc-update del`. |
| `/usr/share/consolefonts/bunny.psfu`, `/usr/share/consolefonts/bunny-2x.psfu`, `/etc/conf.d/consolefont`, `/etc/runlevels/boot/consolefont`, `/etc/dracut.conf.d/bunny-console.conf` | A console font that can draw bunny's marks (✓ ✗ ⚠) on the text console: kbd's `eurlatgr`, with a ⚠ drawn in place of its smiley ☺ (systems with bunny's earlier copy, which drew ⚠ as `!`, get the new one on their next switch). `bunny install` sets it up; on other systems the first switch does (shown in the plan as "Console font", the settings file backed up). On screens 1440 dots tall or taller it uses `bunny-2x`, the same font at double size (16×32). It also adds `rc_need="udev-settle"` to `/etc/conf.d/consolefont` (when udev-settle exists), so the font loads after the graphics driver has the screen; before that some laptops refuse it ("Unable to load such font with such kernel version"). Skipped if you chose your own font in `/etc/conf.d/consolefont`. The font is set by name (`consolefont="bunny"`); systems with bunny's earlier copy in `/usr/local/share/consolefonts`, which stopped dracut from building startup images, get it moved on their next switch. With dracut installed, bunny also writes `bunny-console.conf` (`i18n_vars`: where Gentoo keeps the keyboard layout and font), unless a file there already sets `i18n_vars` or leaves dracut's `i18n` step out, and rebuilds the startup images once so it counts right away (the old images go to the backup folder; if dracut fails, they stay and the change counts from the next kernel update). |
| `/etc/conf.d/udev` | A few lines (`start_post`) that make each start wait until udev, the program that loads drivers, answers. Gentoo starts udev in the background and asks it straight away to load every device's driver; on a busy start that came too early, and the computer started without its network card. `bunny install` writes them; on other systems the first switch does (shown in the plan as "Drivers at every start", the file backed up). If udev never comes up, the start goes on after about ten seconds. Left alone if udev's own service, or you, already have a `start_post`. |
| `bunny.lock` (next to the config) | Exact versions. |
| `/.snapshots/bunny-*` | Generations, plus small `.toml` notes. |
| `/usr/lib/dracut/modules.d/90bunny-rollback/` | The boot menu's undo step, with [`[boot] undo_entry`](config.md#boot). Added to the startup image (`/boot/initramfs-<version>.img`), which is rebuilt once; the old image goes to the backup folder. bunny checks the image for the step by looking inside it (`lsinitrd`), and rebuilds it again if the step is missing or older than bunny's; without `lsinitrd` it compares file dates. |
| `/boot/bunny/` | Only when `/boot` is its own partition: a copy of each generation's kernel files, so undo can put the kernel back. See [Generations](generations.md#when-boot-is-its-own-partition). `bunny clean` removes copies nothing uses. |
| `/etc/init.d/bunny-finish-undo` | Added with the undo step, in the `boot` runlevel. After an undo from the boot menu on a system where `/boot` is its own partition, it puts `/boot`'s kernel back early in the first start. Does nothing otherwise. |
| `/etc/init.d/bunny-boot-check`, `/etc/runlevels/default/bunny-boot-check` | The start check, added by a switch unless `check = false` under `[boot]` (the plan says "Checking each start"). It runs last at each start, and writes what went wrong to `/var/log/bunny/boot-check.log` and what it found to `/var/lib/bunny/boot-check.toml` (to tell new problems from old ones). In developer mode it also leaves a recording in your `~/.local/state/bunny/sessions/` when something is new. It never stops the computer from starting. `check = false` and a switch take the service away; its log stays. See [Every start is checked](status.md#every-start-is-checked). |
| `/etc/elogind/system-sleep/bunny-boot-check` | Only where elogind is set up (`/etc/elogind` exists), added and removed with the start check above. elogind runs it before and after sleep; after waking, it runs `bunny boot-check --after-sleep` about 15 seconds later in the background, so the log has a block for each wake-up and `bunny status` can say it was checked. See [After waking from sleep](status.md#after-waking-from-sleep). |
| `/etc/init.d/bunny-earlier-versions`, `/etc/runlevels/default/bunny-earlier-versions` | Only with [`[backup] earlier_versions`](config.md#backup): the service that takes a snapshot of `/home` every hour. Removed when you turn it off. It writes only problems, to `/var/log/bunny/earlier-versions.log`. |
| `/home/.earlier-versions/` | Those snapshots, read-only, one folder each. bunny deletes the older ones as they age, and the oldest when the drive is nearly full; turning the setting off keeps them. See [Get back an earlier version of a file](../tasks/earlier-versions.md). |
| `/var/lib/bunny/boot-undo`, `boot-undo-done.toml` | The note an undo from the boot menu leaves for that service, and what the service did (for `bunny status`). |
| `/boot/grub/custom.cfg` | The boot menu's undo entry, between `### BEGIN bunny` and `### END bunny`. The rest of the file is kept. |
| `/var/lib/bunny/last-sync` | Touched after each sync `bunny update` runs; its time is when this computer last asked Gentoo's mirror, so the next update within a day can skip the sync. |
| GRUB's boot code on the EFI partition (`/boot/EFI/Bunny Linux/grubx64.efi`, `/boot/EFI/BOOT/BOOTX64.EFI`) and its modules (`/boot/grub/x86_64-efi/`) | Only after a switch or update in which emerge installed `sys-boot/grub` (from emerge's `>>> Completed` lines, so also when emerge stopped later): bunny runs `grub-install` once for each copy that's there, with `bunny install`'s options, then rebuilds `grub.cfg`. The EFI partition is the FAT32 filesystem mounted at `/boot/efi`, `/efi` or `/boot` (from `/proc/self/mountinfo`); not mounted, bunny says so and changes nothing. A fallback copy that isn't GRUB (shim, systemd-boot) is left alone. The old files go to `grub-boot-code/` in the backup folder first, and go back if grub-install fails. See [Update your system](../tasks/update.md#when-grub-itself-has-an-update). |
| Limine's program on the EFI partition (`/boot/EFI/limine/BOOTX64.EFI`, `/boot/EFI/BOOT/BOOTX64.EFI`), if this computer starts with Limine | Only after a switch or update in which emerge installed `sys-boot/limine`: the package's `/usr/share/limine/BOOTX64.EFI` replaces each copy that's there and is Limine. A copy signed with your own sbctl key gets a signed one; one signed by someone else is left alone. The new file is written beside the old one, signed there, then renamed over it. The old ones go to `limine-boot-code/` in the backup folder. Nothing else on the partition is touched. See [Update your system](../tasks/update.md#when-limine-itself-has-an-update). |
| Limine's menu next to each of those copies (`/boot/EFI/limine/limine.conf`, `/boot/EFI/BOOT/limine.conf`) | Only when `bunny boot-menu` runs with `secure_boot = true` and your own keys, which `bunny switch` refuses with Limine for now. Each copy of Limine is then made anew from `/usr/share/limine/BOOTX64.EFI`, with its menu's hash in it, and signed. With the setting off, both menus go again. A `limine.conf` there that bunny didn't write is left alone. |
| `/var/lib/flatpak` | System-wide Flatpak apps from [`[flatpak]`](config.md#flatpak), installed and removed with the `flatpak` command (below). Apps bunny didn't install are left alone. |
| `/var/lib/bunny/flatpak-apps` | The Flatpak apps bunny installed, one ID per line: only these are removed when they leave `[flatpak] apps`. |
| `/var/lib/bunny/news-seen` | How many unread Gentoo news items bunny last told you about, so the tip only comes back when there's something new. |
| `/var/lib/bunny/applied/` | A copy of the config and lock from the last successful switch, so undoing a later change can put them back. Part of the system, so each generation carries its own. |
| `/var/log/bunny/<time>-emerge.log` | emerge's full output from each switch or update. |
| bunny itself, on a preview install (`app-admin/bunny-9999`) | `bunny update` asks the repository which commit is newest (`git ls-remote`, read only) and, when yours is older, runs `emerge --oneshot =app-admin/bunny-9999` after everything else, inside the update's snapshot. If the build doesn't say which commit it is, bunny notes it in `/var/lib/bunny/preview-commit`. A failed rebuild leaves the bunny you have. See [Update bunny itself](../start/getting-bunny.md#update-bunny-itself). |
| `/boot/initramfs-<version>.img` (the processor's microcode) | When Intel's microcode (`sys-firmware/intel-microcode`, which bunny installs on an Intel computer) is newer than a kernel's startup image, a switch rebuilds the image with dracut so the microcode is in it (shown in the plan as "Startup image, rebuilt so the processor's newest microcode loads at start"). The old image goes to the backup folder; if dracut fails, it stays as it was. See [Your processor's updates](../tasks/hardware.md#your-processors-updates-microcode). |
| `/mnt/<a drive's name>` | Only when you run [`bunny disk --use`](../tasks/open-a-drive.md): an empty folder, and the drive mounted there. If mounting fails, the folder is removed again. bunny shows the line for `/etc/fstab` and doesn't write it. |
| `/var/log/bunny/<time>-services.log` | What OpenRC printed (`rc-update`, `rc-service`) when a switch enabled and started services or set up the console font. |
| `/var/log/bunny/<time>-download-<name>.log` | `emaint sync`'s full output when a new repository is downloaded. |
| `/etc/init.d/bunny-backup`, `/etc/runlevels/default/bunny-backup` | Only with [`[backup] every`](config.md#backup): the service that runs `bunny backup` by itself. Removed when you turn it off. It writes only problems, to `/var/log/bunny/backup.log`. |
| `Bunny backups/<computer>/` on another drive | Only when you run [`bunny backup`](../tasks/backup-to-a-drive.md), or turned on `[backup] every`: one folder per backup, with all of `/home` except what's in `[backup] leave_out`. After each new one, bunny removes ones that were cut short and [old ones](../tasks/backup-to-a-drive.md#old-backups-go-by-themselves): it keeps one a day for a month, then one a week. |
| `/var/log/bunny/last-backup` | When the last `bunny backup` that finished was started, for the **Backup** line of `bunny status`. `last-backup-failed` next to it is there when the last one by itself failed. |
| `/run/bunny-backup/` | Only while `bunny backup` uses the drive named in your config: the drive is mounted there, and unmounted again at the end. `/run` is empty after each restart. |
| `Bunny backups/<computer>/which-home.txt` on another drive | With the first `bunny backup`: the UUID of the file system `/home` is on, so a second computer with the same name gets a folder of its own (`<computer> 2`). |
| `/var/lib/bunny/backups/<time>/` | Copies of the files above, from before each switch. |
| `/home/<you>/<computer> <date>/` | Only when you run [`bunny backup --restore`](../tasks/backup-to-a-drive.md#6-get-files-back): a new folder with all the files one backup has from `/home`, never one that was there already. |

## The package.use takeover

The first switch that changes something moves your own files in
`/etc/portage/package.use/` into the backup folder, and writes `zz-bunny`
from `bunny.toml` instead. Since `bunny import` copies your flags into the
config, nothing is lost:

- Lines tied to a version (`>=media-libs/foo-1.2 flag`, what
  `emerge --autounmask-write` writes) are imported for all versions. In
  `bunny import`'s file, packages whose flags all came from emerge (a
  version like that, or a `# required by` comment above the line) come
  last, under "From emerge (--autounmask-write)", so the ones you wrote
  are easy to find. You can delete any of them that no longer matter;
  bunny works out what's needed by itself when you install something.
  Packages whose flags only choose Python or Lua versions get a note:
  those pins go stale as Gentoo moves on.
- `GROUP: -* value` (like `LUA_SINGLE_TARGET: -* lua5-4`) is spelled out
  from Gentoo's list of the group's values, since a config can't say `-*`
  for one package.
- Lines bunny can't express yet go to `00-bunny-kept`, unchanged.
- Settings in make.conf for every package (`LINGUAS`, Python and
  Lua targets) stay in make.conf; `bunny import` names them, since bunny
  doesn't manage those yet.

**From then on, change USE flags in `bunny.toml`**, not in
`/etc/portage/package.use`.

`bunny backup` copies your bunny config too, next to your files: the same
`rsync` as in the table below, once more for `/etc/bunny/`.

## What bunny runs

| Step | Command |
|---|---|
| Snapshot | `btrfs subvolume snapshot -r / /.snapshots/bunny-<time>` |
| Earlier versions of your files, if turned on (every hour, by the service) | `btrfs subvolume create /home/.earlier-versions` (the first time), `btrfs subvolume snapshot -r /home /home/.earlier-versions/<time>`, `btrfs subvolume delete /home/.earlier-versions/<time>` for the ones that go |
| Back up your files to another drive (only when you run `bunny backup`, or with `[backup] every`) | `findmnt` and `lsblk` to see which drive the folder is on, `du` to measure `/home` the first time, `mount` and `umount` when the drive is named in your config, then `rsync --archive --hard-links --numeric-ids --sparse -xx --link-dest=<the backup before> /home/ <the new one>/`, and `rm -rf --one-file-system` for each old backup that goes |
| Open a drive (only when you run `bunny disk --use`) | `lsblk` and `blkid -p` to see what's on each drive, then `mount -t <its format> -o nosuid,nodev UUID=<its number> /mnt/<its name>` (`mount <folder>` if `/etc/fstab` has it already) |
| See what would be installed | bunny's Portage helper (`bunny-portage.py plan`, Portage's own library); `emerge --pretend --update --deep --newuse --verbose @world` if it can't answer |
| Install / update | `emerge --update --deep --newuse --quiet-build=y @world` |
| Bring a whole backup back (only when you run `bunny backup --restore`) | `du` to measure it, `mount` and `umount` when the drive is named in your config, then `rsync --archive --hard-links --numeric-ids --sparse --no-D --chmod=Fug-s <the backup>/home/ <the new folder>/` |
| See what's unused | bunny's Portage helper (`bunny-portage.py depclean`); `emerge --depclean --pretend` if it can't answer |
| Remove unused | `emerge --depclean =<each package shown>` (after bunny asks, always); plain `emerge --depclean` when the list came from emerge's text |
| New repositories | `wget -qO- https://api.gentoo.org/overlays/repositories.xml` (Gentoo's list), then `emaint sync --repo <name>`, right after the snapshot |
| Flatpak apps | `flatpak remote-add --system --if-not-exists <name> <address>`, `flatpak install --system --noninteractive <remote> <ID>`, `flatpak uninstall --system --noninteractive <ID>` and then `--unused`, after the install and before unused packages are removed |
| Services | `rc-update add <name> default` (`boot` for elogind), `rc-service <name> start` |
| Console font | `psfgettable` and `psfaddtable` (kbd) to copy eurlatgr with ⚠ added, `rc-update add consolefont boot`, `rc-service consolefont restart` |
| Admin rights | `visudo -cf <file>` or `doas -C <file>` to check, `gpasswd -a <user> wheel` |
| Update | `emerge --sync` first, unless the tree was synced less than a day ago (`--sync` syncs anyway) |
| GRUB updated | `grub-install --target=x86_64-efi --efi-directory=/boot --bootloader-id="Bunny Linux"` and `grub-install --target=x86_64-efi --efi-directory=/boot --removable` (each only if that copy is there; `/boot` is wherever the EFI partition is mounted), then `grub-mkconfig -o /boot/grub/grub.cfg`. On a test root (`--root`) they're printed, with `--boot-directory` inside it |
| Limine updated, and the Limine on the EFI partition is signed with your key | `sbctl sign <the new file, before it goes in place>`, once for each copy |
| Limine's menu locked into Limine (`bunny boot-menu` with `secure_boot = true` and your keys) | `limine enroll-config <the new file> <the menu's hash>`, then `sbctl sign <the new file>`, once for each copy |

bunny asks emerge what it would do first (`--pretend`, which changes nothing),
shows that as a short list, and asks. If emerge refuses at that point,
bunny puts the world file, package.use and make.conf back, so nothing has changed. While
installing it shows one progress line; emerge's full output is saved to
`/var/log/bunny/<time>-emerge.log`. With `--verbose`, emerge runs with
`--verbose --ask` and its output is shown live instead, as it used to be.

Services work the same way: OpenRC's own lines ("service sshd added to
runlevel default", "Caching service dependencies … [ ok ]") go to
`/var/log/bunny/<time>-services.log`, and bunny says what happened, like
`✓ Started sshd; it starts at every boot too.` A service that didn't start
gets a note with the command to check it, and the note says where the log
is. `--verbose` shows OpenRC's lines live instead.

When Portage can't work out a plan, bunny's Portage helper also says why,
as data, for three kinds of problem: a package that's only available as a
testing version, a package Gentoo has masked, and a package that needs other
USE flags. bunny explains those from Portage's own answer (including which
packages pulled it in), and everything else from emerge's message.

Either way, bunny reads emerge's output to explain any other problem, turns its
notices (news, reminders) into short tips, and shows the messages packages
leave after installing. Each tip shows once per switch, even when emerge says
it more than once; for unread news that's the latest count ("Gentoo has 2
announcements you haven't read"), and only when it changed since bunny last
said it. Sentences in package messages that say to enable a service bunny
enabled in the same switch are left out: a line `rc-update add <service>`, a
sentence that names the service and "runlevel", and a lead-in ending in `:`
right before one of those. A paragraph that also says `rc-update del` is shown
whole. emerge's log keeps everything.

Unused packages are looked for after removing something from your config,
after USE flag changes, and after updates, since all three can leave
dependencies that nothing needs anymore.

## What bunny leaves alone

The rest of `/etc/portage/make.conf`, other files in `package.accept_keywords`,
`package.license` and `repos.conf`, everything in `binrepos.conf` (where
ready-made packages come from; see
[Pick faster download servers](../tasks/mirrors.md)), the kernel config, and everything in `/etc` outside the files
above.
