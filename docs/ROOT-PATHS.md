# Where bunny changes the system as root

**The map for reviewers.** bunny runs as root, so the parts of it that
write to a system matter more than the rest. This page lists each of them:
which module does it, what it writes or runs, what protects you if it goes
wrong, and what a reviewer should look at first.

Everything else in `crates/bunny/src/` only reads (config, plan, diff,
status, explain, and `import` except the file it writes with `-o`). If you find a place that writes as root and isn't
here, that's a bug in this page: please say so.

The user-facing list of files is the Guide's
[What bunny changes on your system](guide/src/reference/what-bunny-changes.md).
This page is the same ground seen from the code. The overall flow of a
switch is in [ARCHITECTURE.md](ARCHITECTURE.md#how-bunny-switch-flows-through-the-files).

## The safety nets, in short

These come up in every section below.

| Net | What it is | Where |
|---|---|---|
| **`--root`** | Pointed at anything but `/`, a command writes only inside that folder and prints external commands instead of running them (`PrintRunner`). Tests use fake roots and fake runners. | `apply/runner.rs` |
| **Preview** | The plan is shown and bunny asks before changing anything (`bunny plan` shows the same without asking). | `plan.rs`, `commands/switch.rs` |
| **Backup** | Files bunny replaces are copied to `/var/lib/bunny/backups/<time>/` first. | each module, into the switch's backup folder |
| **Snapshot** | A read-only btrfs snapshot of `/` before a switch changes anything. Undo (`bunny rollback`, or the boot menu) puts the whole system back. | `apply/mod.rs` (`take_snapshot`), `rollback.rs` |
| **Checker** | A tool's own checker runs on a new file before it goes in place (`visudo -cf`, `doas -C`; the boot menu's disk-unlock check). | `security.rs`, `boot.rs` |
| **Written beside, then swapped in** | The world file, package.use, repos.conf, sudoers/doas.conf and `[files]` are written to `.<name>.bunny-new` next to the old file, flushed to the disk, renamed over it, and the folder flushed, so a full disk, a crash or a power cut never leaves a half-written file; a full disk says so in plain words and keeps the old file. The boot files on the EFI partition (FAT, where Linux can hold a new file in memory for half a minute) are flushed the same way before bunny goes on: `bunny.cfg`, Limine's menu, grub-mkconfig's `grub.cfg`, dracut's startup images and the undo copies of kernels (fix 15, December 24). `tests/vm/power-cut-switch.sh` cuts the VM's power while the boot menu is written. | `atomic.rs` |
| **Put back on refusal** | If emerge refuses at `--pretend`, or you say no, bunny puts the world file, package.use and make.conf back, so nothing changed. | `apply/install.rs`, `apply/package_use.rs` |

`/boot` on its own partition (the encrypted layout) is **not** in the
snapshot, so anything written there needs its own net. Those places are
marked below.

## Install: disks

**`bunny install`** is the only command that touches disks. It erases a
whole disk (or, with `--mounted`, uses partitions you made yourself).

| | |
|---|---|
| **Modules** | `commands/install.rs` (questions, preview, confirmation), `disks.rs` (which disks can be used; `bunny disk`, which only shows them, reads them with it too), `install/layout.rs` (partitions, LUKS2, btrfs subvolumes, fstab), `install/system.rs` (stage3, Portage settings, then `install/inside.sh` in a chroot), `install/mounted.rs` (`--mounted`), `install/first_config.rs` and `install/starter.rs` (the new system's `/etc/bunny`, its first switch, its git history) |
| **What it runs and writes** | `wipefs --all --force`, a GPT with `sfdisk`, `mkfs.vfat`, `cryptsetup luksFormat`/`open`, `mkfs.btrfs --force`, subvolumes; downloads Gentoo's stage3 from `distfiles.gentoo.org` and unpacks it; writes fstab, make.conf, the kernel and GRUB inside the new system; with `--home-disk`, a key file for the second disk (kept out of git by `.gitignore`). |
| **Safety net** | Only disks with nothing in use are offered (nothing mounted, including the USB it runs from; no swap; nothing opened on top). The preview lists everything on the disk that will be erased, and you **type the disk's name** to confirm. When the install ends for any reason (finished, a step failed, Ctrl+C: `install/mod.rs` `run` holds Ctrl+C until its clean-up has run), `system::finish` stops the processes whose root is under `/mnt/bunny` (`kill -TERM`, then `-KILL`; never with `--mounted`, where the partitions are yours), unmounts it and closes the LUKS mappings; `left_behind` says so plainly when something couldn't be put away. A config given with `--config` is checked before any disk is touched. The stage3's Gentoo signature (`.asc`) is checked with `gpgv` and the release key on the live system, then its SHA512 checksum; a refused download is deleted, never unpacked. `gpgv` and the key are looked for before any disk is touched. |
| **Look at first** | `disks.rs` (the "in use" rules, with `joined_drives.rs` for a btrfs over several disks: a mistake here offers the wrong disk), the confirmation in `commands/install.rs`, and **`--yes`, which skips typing the disk's name** (it's for the graphical installer and tests: check every caller). The stage3 signature check in `install/signature.rs` (`verdict`: only GOODSIG + VALIDSIG pass; `BUNNY_GENTOO_KEY` can name another key file, so check every caller sets it on purpose); the file naming the newest stage3 isn't signature-checked. `--mounted`'s "is it empty" check in `install/mounted.rs`. |

## Switch and update: Portage's files and emerge

**`bunny switch`**, **`bunny update`**, and `bunny add`/`remove` (which edit
`bunny.toml` and then switch). The steps run in order from `apply::switch`
in `apply/mod.rs`; each starts only when the one before worked.

### emerge itself

| | |
|---|---|
| **Modules** | `apply/install.rs` (step 4), `apply/mod.rs` (`remove_unused`, step 6), `apply/cycle.rs` and `apply/portage_first.rs` (install order for circular dependencies and Portage updates), `helper.rs` + `helper/bunny-portage.py`, `sync.rs` (`emerge --sync` at most once a day) |
| **What it runs** | `emerge --update --deep --newuse @world`; `emerge --depclean` for the packages shown; `emerge --sync` on `update`. Writes `/var/log/bunny/<time>-emerge.log` and `/var/lib/bunny/last-sync`. |
| **Safety net** | Snapshot first. Portage's own answer (or `emerge --pretend`) is shown, and bunny asks again if it's more than the plan said. depclean shows its list and asks, unless you already said yes to a plan that showed exactly those packages. Version pins from `bunny.lock` keep a switch from updating by surprise. |
| **Look at first** | That depclean only removes the packages shown (`=<pkg>` per package; plain `emerge --depclean` only when the list came from emerge's text). That a "no" or a refusal really calls the put-back. |

### Files bunny writes for Portage

| What | Module | Safety net |
|---|---|---|
| `/var/lib/portage/world` | `portage.rs` | Backup, put back on refusal, snapshot |
| `package.use/zz-bunny`, `package.use/00-bunny-kept` (the takeover moves your own files into the backup) | `apply/package_use.rs`, `portage.rs`, `hardware.rs` (`*/*` lines) | Backup of the whole folder, put back on refusal, snapshot |
| make.conf: bunny's block between `# BEGIN bunny` and `# END bunny` (or `make.conf/zz-bunny`) | `make_conf.rs` | Only written when a value differs; the rest of the file kept word for word; backup, put back on refusal, snapshot. The plan warns when `FEATURES` would drop `getbinpkg` |
| `package.accept_keywords/zz-bunny`, `package.license/zz-bunny` (a single file is moved in as `00-yours`) | `portage.rs` | Backup, snapshot |
| `package.mask/zz-bunny-lock` (version pins) | `lock.rs`; `apply/held.rs` lifts some for a moment, to ask emerge what else the lock holds back | Snapshot; put back before anyone is asked, and after Ctrl+C or a no |
| `repos.conf/bunny-<name>.conf`, then `emaint sync --repo <name>` into `/var/db/repos/<name>` | `apply/repositories.rs`, `overlays.rs` | Snapshot (taken just before); the address comes from Gentoo's list at `api.gentoo.org` |
| `package.env/bunny-grub`, `env/bunny-grub.conf`, `env/sys-boot/grub:2` (keeps GRUB's menu tidy on reinstall) | `boot/tidy.rs` | Backup, snapshot |
| The Gentoo profile (`[system] profile`): the `/etc/portage/make.profile` link | `profile.rs` | Only between "minimal" and "desktop"; any other profile is left alone; the old link is backed up and put back if the switch stops; snapshot |
| Waiting `._cfg0000_*` config updates | `config_updates.rs` | bunny's own files keep bunny's version; files you changed are never replaced without asking; the replaced file goes to the backup |

**Look at first:** `apply/package_use.rs` (the takeover moves the user's
own files; `restore_files` and `put_back` are what make a "no" safe), and
`make_conf.rs`'s block parsing (it must never eat a line outside its
markers).

### Admin rights: sudoers and doas.conf

| | |
|---|---|
| **Modules** | `security.rs`, `apply/admin.rs` (step 5) |
| **What it writes** | `/etc/sudoers.d/bunny` or `/etc/doas.conf` (rights for `wheel`); `gpasswd -a <user> wheel` for each admin |
| **Safety net** | The new file is checked with `visudo -cf` or `doas -C` **before** it goes in place. Nobody is ever removed from `wheel`, so a config mistake can't lock you out. Backup, snapshot. Runs after the install, so the tool and its checker exist. |
| **Look at first** | That a failed check leaves the old file in place. That the file's owner and mode are what sudo and doas insist on. `doas.conf` is a whole file, not a drop-in: check what happens to lines the user wrote. |

### Services, firewall, network, desktop settings

| What | Module | Safety net |
|---|---|---|
| `rc-update add/del`, `rc-service start` (step 7); a removed package's services taken out | `init.rs` (`InitSystem` trait), `apply/services.rs`, `apply/mod.rs` | Snapshot (runlevels are in `/etc`); OpenRC's output to `/var/log/bunny/<time>-services.log` |
| ufw rules for SSH and KDE Connect, before ufw is turned on | `firewall.rs` | Only adds missing rules, never removes one; the plan says so |
| `/etc/NetworkManager/conf.d/bunny-dns.conf` (`[network] dns_cache`) | `network.rs` | Snapshot |
| dconf profile and `00-bunny-dark`, `/etc/gtk-3.0` and `gtk-4.0` `settings.ini`, `dconf update` (`[desktop] dark`) | `dark.rs` | A file of yours already there is left alone; turning it off removes bunny's files |
| Console font: `/usr/share/consolefonts/bunny.psfu` and `bunny-2x.psfu`, `/etc/conf.d/consolefont` (the font's name and `rc_need="udev-settle"`), the `consolefont` service, `/etc/dracut.conf.d/bunny-console.conf`, and one rebuild of the startup images | `console_font.rs`, `psf.rs` | Settings backed up; a font you chose is left alone; old startup images go to the backup; if dracut fails the old images stay |
| The processor's microcode: `sys-firmware/intel-microcode` on an Intel computer (a package like any other), and a rebuild of each startup image in `/boot` older than it (step 7b') | `microcode.rs`, `apply/mod.rs`, `apply/boot_menu.rs` (`rebuild_images`) | Only with dracut; each image is built to a `.bunny-new` file and swapped in only when complete; the old one goes to the backup folder first; if dracut fails, the old images stay and the switch ends with a note. `/boot` may be outside the snapshot, so the backup folder is the put-back. Checked again after the packages are in, so an image Gentoo already rebuilt isn't rebuilt twice |

### `[files]`: your own files copied into place

| | |
|---|---|
| **Module** | `files.rs` |
| **What it writes** | Each listed file, copied from next to `bunny.toml` to its target, owned by root, mode 0644 unless given |
| **Safety net** | Targets only under `/etc` and `/usr/local`, never a file bunny manages itself, never a folder or a home folder. The plan shows each one as new or changed. The old file is backed up; snapshot. |
| **Look at first** | The target checks: path normalisation (`..`, symlinks in the target's folders), the "managed by bunny" list, and the mode parsing. This is the place where a config file decides a path that root writes to. |

### GRUB defaults and boot code

| What | Module | Safety net |
|---|---|---|
| `[boot] kernel_options`: bunny's block at the end of `/etc/default/grub` | `boot/options.rs` | Options bunny sets itself (`root`, `rd.luks.uuid`, `init`, …) are refused; backup; snapshot |
| Boot menu tidying: `GRUB_THEME` commented out, `GRUB_DISTRIBUTOR`, `/etc/grub.d/10_bunny` (and `10_linux`, `31_efi_bootnext` made non-executable); the disk-unlock setting (`rd.luks.uuid`) put back if a GRUB update dropped it | `boot/tidy.rs` | Every file backed up; all in `/etc`, so in the snapshot |
| `grub-mkconfig` | `boot.rs`, `apply/boot_menu.rs` | **Before the new `grub.cfg` is used, `boot::cfg_problem` checks that the main entry still has `rd.luks.uuid=` when the system started with one**, and stops with an explanation if not (a laptop once stopped asking for its disk password) |
| `[boot] other_starts`: entries in Limine's menu that restart into another of the firmware's starts (`efi_boot_entry`) | `boot/other_starts.rs`, written by `boot/limine.rs` | bunny only reads the firmware's list (efivarfs), never changes it; a name that isn't in it is left out of the menu; names that could break the menu file are refused by `bunny check`; the menu is written beside and swapped in, as above |
| With `[boot] secure_boot`: a hash of every kernel and startup image in Limine's menu | `boot/limine_hashes.rs`, from `boot/limine.rs` | Only reads those files (`b2sum`, run directly, not through the Runner: it changes nothing). If a main entry's file can't be read, the old menu stays; a lost undo copy goes without a hash. A wrong hash can stop a start, so they're worked out again at every rewrite. A switch still refuses the setting with Limine |
| With `[boot] secure_boot` and your keys: Limine's menu locked into both copies of Limine on the EFI partition (`limine enroll-config`, `sbctl sign`), each with its own `limine.conf` next to it | `boot/limine_lock.rs`, from `boot/limine.rs` | Only those two folders, only where Limine is; a `limine.conf` there that bunny didn't write is left alone. Both commands run directly, not through the Runner, and only on a new file with a temporary name; the hash and the signature are read back from it before anything moves. Then the old program is renamed away first and the new one comes in last, each step flushed: a power cut leaves that copy whole or without its program, never with the wrong menu, and the other copy is whole. A failed step puts the old pair back. **Not in the snapshot**; the program comes from `/usr/share/limine`, and `bunny boot-menu` makes both files again |
| GRUB's boot code on the EFI partition (`grub-install`, both copies), only after emerge installed `sys-boot/grub` | `apply/boot_code.rs` | Old files copied to `grub-boot-code/` in the backup and put back if grub-install fails; only copies that are there are refreshed; a fallback that isn't GRUB is left alone; the EFI partition is found from what's mounted, never guessed. **Not in the snapshot** |
| Limine's program on the EFI partition (`EFI/limine/BOOTX64.EFI` and the fallback `EFI/BOOT/BOOTX64.EFI`), only after emerge installed `sys-boot/limine`; signed again (`sbctl sign`) if the old one was signed with your key | `apply/limine_code.rs` | Only those two files, only when they're there and are Limine: nothing else on the partition is written or signed (the Fortnite start's files must never be). Old files copied to `limine-boot-code/` in the backup; the new one is written beside, signed there, its signature read back, then swapped in (`atomic::write_then`). Any failure (full partition, sbctl, someone else's signature) keeps the old one, with a note. **Not in the snapshot** |

| With `[boot] secure_boot`: your Secure Boot keys (`sbctl create-keys`, under `/var/lib/sbctl`), the signatures on GRUB and the kernel (`sbctl sign -s`) and on the undo entries' kernel copies in `/boot/bunny/files` (`sbctl sign`, no `-s`); a public copy of your certificate in `/var/lib/bunny/secure-boot/db.pem` (0644, no key) | `apply/secure_boot.rs`, `apply/boot_code.rs` (`sign`) | Keys made before anything is installed, once; signing goes through the Runner; GRUB's old boot code is backed up and put back as above. **Keys and signed files on /boot aren't in the snapshot** |
| `bunny secure-boot enroll`: your keys into the **firmware** (`sbctl enroll-keys --microsoft`, with `--custom` when there are certificates in `/var/lib/sbctl/keys/custom`) | `commands/secure_boot.rs` | Refuses with Limine, without keys, without a TPM, or when GRUB or the newest kernel isn't signed with your key; names every added certificate, shows what it will do and asks. **Firmware isn't in the snapshot and bunny can't back it up**: undo is the firmware setup's "reset to Setup Mode / default keys" (the Guide says how). Runs sbctl directly, not through the Runner (a follow-up) |

**Look at first:** `apply/boot_code.rs`, `apply/limine_code.rs` and `boot/limine_lock.rs` (a mistake here can leave a
computer that doesn't start, and the snapshot can't undo it: check the
EFI-partition detection and `restore`), then `boot.rs`'s `cfg_problem`.

## Undo: rollback and finish-undo

| | |
|---|---|
| **Modules** | `rollback.rs` (`bunny rollback`, `bunny clean`), `commands/undo.rs`, `boot.rs` + `boot/bunny-rollback.sh` + `boot/module-setup.sh` (the same swap from the startup image, with `bunny.rollback=<generation>`), `finish_undo.rs` + `boot/bunny-finish-undo.initd` (`bunny finish-undo` early in the next start), `applied.rs` (puts the matching config back) |
| **What it changes** | On the btrfs top level: the current `@` is kept as a snapshot, then replaced by a writable copy of the chosen generation (takes effect on restart). `bunny clean` deletes old snapshots. finish-undo puts `/boot`'s kernel files back, rebuilds the boot menu, and writes `/var/lib/bunny/boot-undo-done.toml`. The config and lock in `/etc/bunny` are replaced by the copy in `/var/lib/bunny/applied/`. |
| **Safety net** | The current system is snapshotted first, so a rollback can itself be undone. It refuses when `/` isn't mounted from `@` ("reboot first"). The generation must exist. Separate subvolumes inside `@` are listed before anything changes, and a failed listing stops `rollback` and `clean` (never read as "none"). `clean` and `rollback` show what they'll do and ask (unless `--yes`). finish-undo keeps a copy of the newer kernel before putting the old one back, and tries again at the next start if rebuilding the menu fails. |
| **Look at first** | The subvolume swap in `rollback.rs` (`rollback`, `root_mount`, `nested_subvolumes`): the swap is one exchange (`mv --exchange`) so the disk always has an `@`; with an older `mv` it is two renames, and an error or power cut between "move `@` away" and "put the copy in place" is the worst case (the startup image's `bunny_mend` puts `@` back at the next start). Then `boot/bunny-rollback.sh`, which does the same in the startup image with no bunny around to explain errors. |

## Boot menu entries and kernel copies on /boot

| | |
|---|---|
| **Modules** | `boot.rs` (the "Undo the last change" and "Earlier versions" entries), `apply/boot_menu.rs` (step 0 and step 8), `kernels.rs` (a kernel per generation) |
| **What it writes** | `/boot/grub/bunny.cfg` and `/etc/grub.d/11_bunny`; the dracut module in `/usr/lib/dracut/modules.d/90bunny-rollback/` and a rebuild of the startup images; `/etc/init.d/bunny-finish-undo` in the boot runlevel; when `/boot` is its own partition, `/boot/bunny/files/` and `/boot/bunny/generations/`. An older `custom.cfg` entry is moved. |
| **Safety net** | Old startup images go to the backup folder before a rebuild. bunny checks the image really has the undo step (`lsinitrd`). Identical kernel files are stored once; `bunny clean` removes only copies no generation uses. **`/boot` on its own partition isn't in the snapshot**, which is why `kernels.rs` exists. |
| **Look at first** | `kernels.rs`'s bookkeeping (a generation that points at a missing file can't put its kernel back) and space on `/boot` (a full EFI partition halfway through a copy). |

## Wi-Fi: iwd password files

| | |
|---|---|
| **Modules** | `wifi.rs`, `commands/wifi.rs` |
| **What it writes** | With iwd: `/var/lib/iwd/<name>.psk` with the password, then `iwctl` connects. With NetworkManager: `nmcli` stores it itself. On an installed system it can add `iwd` to `bunny.toml`'s services (after asking). |
| **Safety net** | The file is created with mode 0600 (root only), so the password never appears on a command line or in `ps`. Network names are turned into iwd's file names the way iwd does it (names with odd characters get the `=<hex>` form). |
| **Look at first** | The file-name encoding (a network name chosen by a stranger becomes a path root writes to: check `/`, `..` and the hex form), and that the 0600 mode is set when the file is created, not after. |

## Publish: git and GitHub

| | |
|---|---|
| **Modules** | `commands/publish.rs`, `config_repo.rs`; `dev.rs` and `commands/report.rs` for `bunny report` |
| **What it runs** | `git` in `/etc/bunny` (commit, remote, `push`); `gh repo create --private` and `gh api` run **as you**, not root, so root's git asks your own `gh` for the password each time. `bunny report` files an issue with `gh api` as you. |
| **Safety net** | The preview lists every step and says the repository will be private. `.gitignore` keeps `/keys/` (the `/home` disk's key) and editor leftovers out. No token is copied into root's files. `bunny report` swaps personal details for placeholders and asks before sending; `--dry-run` shows it. |
| **Look at first** | That the `gh` calls really run as the invoking user (`run_as`), the `.gitignore` list (anything secret in `/etc/bunny` that isn't on it gets pushed), and `dev.rs`'s placeholder swaps. |

## Earlier versions: snapshots of /home

**`[backup] earlier_versions = true`** (off by default) adds a service that
runs as root all the time; `doas bunny rewind --now` does one turn by hand.

| | |
|---|---|
| **Modules** | `earlier/mod.rs` (the service, whether `/home` can be used), `earlier/take.rs` (one turn, the hourly loop), `earlier/keep.rs` (which ones go), `earlier/find.rs` (listing and bringing back) |
| **What it runs and writes** | `btrfs subvolume create /home/.earlier-versions` (once), `btrfs subvolume snapshot -r /home …`, `btrfs subvolume delete` for the ones too old to keep, or the oldest when the drive is nearly full. The service file and its runlevel link; `/var/log/bunny/earlier-versions.log`. `bunny rewind <file> --restore` runs `cp -a` as whoever runs it, not as root. |
| **Safety net** | Only names shaped `YYYYMMDD-HHMMSS` inside `/home/.earlier-versions` are ever deleted, and the newest always stays. A `/home` that isn't its own btrfs subvolume is refused before anything changes. Bringing back never writes over a file. Not part of a generation: a rollback doesn't touch them. |
| **Look at first** | `take.rs` `steps` and `keep.rs` `to_remove`: they decide what is deleted. `stamp_time` in `mod.rs`: the only names they can see. |

## Opening a drive

**`bunny disk --use`**, only when someone runs it. (`bunny disk` alone writes
nothing and needs no root.)

| | |
|---|---|
| **Modules** | `disk_use.rs`, with the drives from `disks.rs` |
| **What it runs and writes** | One new folder in `/mnt`, then `mount -t <format> -o nosuid,nodev… UUID=<number> /mnt/<name>`, or `mount <folder>` for a drive `/etc/fstab` has already. Nothing is formatted, and fstab isn't written: the line is shown. |
| **Safety net** | Refused: the drive the system runs from, anything mounted, swap, unlocked or part of a set, start-up files, a format it doesn't know, and two drives with the same number. It shows the drive and the folder, and asks. A drive's name is cut down to letters, digits and dashes before it becomes a path, and its UUID is only hex digits and dashes. If mounting fails, the folder it made is removed (`remove_dir`: only ever an empty one). |
| **Look at first** | `problem` (what may be opened), `free_folder` and `is_free` (where: never over a folder with something in it), and `fstab_line` (`nofail` and `0 0`: without them a missing or damaged drive can stop the start). |

## Backups to another drive

**`bunny backup [<folder>]`**, when someone runs it, or by itself with `[backup] every` (off by default; the `bunny-backup` service, as root). Each backup also
gets `/etc/bunny` (your bunny config), by the same `rsync`, in `etc/bunny`
next to `home`. It's only read here, and files only root can read stay that
way on the drive.

| | |
|---|---|
| **Modules** | `commands/backup.rs` (the order of things, the question), `backup/drive.rs` (whether the folder, or the drive named in the config, can be used), `backup/named.rs` (mounting and unmounting the named drive), `backup/copy.rs` (rsync, and removing what was cut short), `backup/thin.rs` (removing old backups), `backup/leave_out.rs` (what isn't copied), `backup/last.rs` (writes `/var/log/bunny/last-backup`, for `bunny status`) |
| **What it runs and writes** | `rsync` from `/home` into `<folder>/Bunny backups/<computer>/<time>.unfinished/home`, renamed to `<time>` once it's all on the drive (`syncfs`). Nothing is formatted. Without a folder: `mount --rw -t <its format> -o nosuid,nodev` of the drive in `[backup] drive` at `/run/bunny-backup/drive`, and `umount` of that folder, never of another. After a new backup is whole: `rm -rf --one-file-system` of each old one that's too many, renamed to `<time>.removing` first. |
| **By itself** | `backup/by_itself.rs` (the service file), `commands/backup_service.rs` (when). The same code and checks as by hand, but it refuses a drive that has no backup of this computer yet. It reads the config the last switch used; if that's in `/home`, whoever can write it can change `drive` and `leave_out` without a password, but only to another drive that already has this computer's backups. |
| **Safety net** | Refused before anything is written: a folder on the same disk as `/` or `/home` (also when the drive isn't mounted), a network folder, any format but ext4 and btrfs, and a link where bunny's folders go. The first backup to a drive asks. A second one at the same time is kept out (`flock`). Only folders named `<time>`, `<time>.unfinished` or `<time>.removing` in this computer's own folder are ever removed, old whole ones only after the new one is on the drive, and never the newest. Which folder is its own: `backup/whose.rs`, by the UUID of `/home`'s file system in the folder's `which-home.txt`, never by the computer's name alone. The named drive is checked the same way **before** it's mounted, and a UUID is only hex digits and dashes (it becomes part of a path). An entry in `leave_out` is one exact path in `/home`, never a pattern; a wrong one stops the backup before it writes. |
| **Look at first** | `drive.rs` `problem` (a mistake here fills the system's drive), `earlier/keep.rs` `to_remove` with `thin.rs` `too_many` and `half_gone` (they decide which backups are deleted), and `copy.rs` `how_it_ended`: it decides whether a backup counts as finished. `joined_drives.rs`: which drives one btrfs is spread over, so a drive that holds part of your files counts as theirs. `named.rs` `mount` and `end`: a bunny killed from outside (not Ctrl+C) leaves the drive mounted until the next backup or a restart. |

**`bunny backup [<folder>] --restore`** copies one backup to a new folder.

| | |
|---|---|
| **Modules** | `commands/restore.rs` (the questions, the order of things), `backup/restore.rs` (what's on the drive, the folder's name, rsync) |
| **What it runs and writes** | `rsync` from `<backup>/home` into `/home/<you>/<name> (not complete)`, made new for this; then `chown` and `chmod 700` of that folder only, `syncfs`, and a rename to `<name>`. The named drive is mounted and unmounted as above. Nothing is written to the drive. |
| **Safety net** | The folder is made with `create_dir`, which fails when anything is there, a link included. Room for the files and 1 GB more is checked first. The drive isn't trusted: `--no-D`, `--chmod=Fug-s`, mounted `nosuid,nodev`, a `home` that's a link is refused, names with odd characters are left out. Only on a full disk is the new folder removed again. |
| **Look at first** | `restore.rs` `bring_back`: it decides whether it counts as whole (only when rsync ended with 0), and `bad_name`: what's typed there becomes part of a path that root writes to. |

## Small writes worth knowing

- `/var/lib/bunny/applied/` (`applied.rs`), `/var/lib/bunny/news-seen`
  (`notes.rs`), the snapshot notes, and `/var/log/bunny/`: bunny's own
  state and logs.
- `bunny.toml` and `bunny.lock` themselves (`edit.rs`, `lock.rs`): `bunny
  add` and `remove` edit the config keeping comments, and `switch` rewrites
  the lock.
- `/etc/bunny-preview.toml` (`dev.rs`): developer mode's settings on the
  live USB.

## Review gates: the hotspots

Some of the places above can do harm the snapshot can't undo, or that
nobody would notice until it's too late. These are the **hotspots**:

| Area | Files | Why |
|---|---|---|
| Disk selection and confirmation | `disks.rs`, `joined_drives.rs`, `install/layout.rs`, `install/mounted.rs`, `commands/install.rs`, the graphical installer (`crates/bunny-installer`) | A mistake erases the wrong disk |
| `[files]` path checks | `files.rs` | A config decides where root writes |
| Boot code and boot menus | `boot.rs`, `boot/` (GRUB and Limine), `apply/boot_code.rs`, `apply/boot_menu.rs`, `kernels.rs`, `secureboot.rs`, `commands/secure_boot.rs` (keys into the firmware); the live USB's menu `tools/iso/grub.cfg` and its check `tools/iso/menu-check.sh`; the USB startup image's run-from-memory progress line `tools/iso/ram-progress.sh` and its dracut module `tools/iso/dracut-ram-progress/` | A computer that doesn't start; not in the snapshot. A broken USB menu stops every install before it starts; a broken startup-image module stops the USB from starting |
| Rollback | `rollback.rs`, `commands/undo.rs`, `finish_undo.rs` | The way back has to work when everything else didn't |
| Release workflows | `.github/workflows/release.yml`, `.github/workflows/iso.yml`, `tools/release-notes.sh` | What everyone downloads |
| Opening a drive | `disk_use.rs` | The line it shows for fstab can stop a start; the next jobs (erasing) build on its choice of drive |
| This gate itself | `tools/root-paths.list`, `tools/root-path-check.sh`, `.github/workflows/root-path.yml` | Weakening it would be quiet |

The exact list is [`tools/root-paths.list`](../tools/root-paths.list)
(paths there start at the repository's top; `crates/bunny/src/` is left out
in the table). A pull request that changes any of them needs, **in the same
pull request**:

1. **A VM test of the failure case**, not only the happy path: its
   `tests/vm/<branch>.sh` has a line `# failure case: <what it breaks on
   purpose>` and checks what bunny does then (a tool that fails, a full
   disk, Ctrl+C, a "no", a wrong disk name). For the files that run on
   GitHub (`ci` in the list) there's no VM: the checklist's "Failure case"
   says how it was shown instead (a run on the branch, the check's own
   self-test).
2. **The reviewer checklist below**, copied into the description under a
   heading "Root-path checklist", each item ticked and answered in a few
   words.
3. **The label `root-path`.**

The check **"Root paths"** (`.github/workflows/root-path.yml`) runs on every
pull request: it lists the hotspots touched, adds the label when it can,
and fails with a plain list of what's missing. `tools/root-path-check.sh
--checklist` prints the checklist to paste.

The morning review reads `root-path` pull requests line by line, starting
with this page's "Look at first" for each file. A second, human review joins
when someone volunteers ([GOVERNANCE.md](../GOVERNANCE.md)).

### The reviewer checklist

```markdown
## Root-path checklist

- [ ] **Runner and --root:** every external command goes through the Runner, and every write stays inside --root.
- [ ] **Preview:** the change is shown before anything destructive happens, and answering no changes nothing.
- [ ] **Failure case:** what happens when it stops halfway (a tool fails, the disk is full, Ctrl+C), and the test that shows it.
- [ ] **Outside the snapshot:** anything written outside the btrfs snapshot (/boot, the EFI partition, a disk, firmware) has its own backup and put-back.
- [ ] **Outside input:** paths and names that come from outside bunny (the config, a network name, a disk name) are checked before root uses them.
- [ ] **This map:** docs/ROOT-PATHS.md still describes this code, or this PR updates it.
```

Tick an item by answering it after the colon, for example `- [x] **Preview:**
the plan lists the new boot entry; "no" leaves grub.cfg untouched (the VM
test answers no and compares it)`. "Doesn't apply" is a fine answer when you
say why ("no external commands here: it only builds a string").

## For reviewers: where to start

If you have an hour, in this order:

1. `apply/runner.rs`: every external command goes through `Runner`. If
   something writes without it (or without `--root`), that's the first bug.
2. `apply/mod.rs`: the order of a switch, and what runs before the snapshot
   (only step 0, the startup image).
3. `disks.rs` and the confirmation in `commands/install.rs`.
4. `apply/boot_code.rs` and `rollback.rs`: the two places the snapshot
   can't save you.
5. `files.rs` and `wifi.rs`: paths that come from outside bunny.

Found something that looks like a security problem? Please report it
privately rather than in a public issue: use the **Report a
vulnerability** button on the repository's
[Security tab](https://github.com/bunny-linux/bunny-linux/security);
[SECURITY.md](../SECURITY.md) says what counts and what happens next.
Anything else: open an issue.
