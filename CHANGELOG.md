# Changelog

Every change people would notice, newest first. Each pull request adds its
line under **Unreleased**; a release moves those lines under its version
(see `docs/RELEASING.md`).

The format follows [Keep a Changelog](https://keepachangelog.com), and
versions follow [Semantic Versioning](https://semver.org) (while it's 0.x,
a minor version can change how things work).

## [Unreleased]

### Added

- **The Guide's Sound page covers programs that only know ALSA**, such as some
  games: one more word in `bunny.toml`, and how to tell when it's missing.
- **The Guide has a page for a quieter Firefox**: no telemetry, no sponsored
  shortcuts or stories, no AI buttons. One small file, kept with your config.
- **Earlier versions of your files.** With `earlier_versions = true` under
  `[backup]`, bunny keeps a snapshot of `/home` every hour (one an hour for
  a day, one a day for a month, then one a week), on the same drive.
  `bunny rewind <file>` lists a file's earlier versions, even one you
  deleted, and `--restore <number>` brings one back as a copy next to it,
  never over yours. When a file has none, it lists the same name in your
  other folders, so you can pick the one you meant.
  `bunny status` says how old the newest is. They aren't
  a backup: a dead drive takes them too.
- **Back up your files to another drive** with one command: `doas bunny
  backup <the drive's folder>`. Each backup is a plain folder with all of
  `/home`, next to what's already on the drive, and a file that didn't
  change takes no room twice. Two computers can share a drive, also when they
  have the same name. A drive pulled out halfway never leaves
  something that looks like a finished backup. ext4 and btrfs drives. Name the
  drive in `bunny.toml` (`drive` under `[backup]`; the
  first backup shows the lines) and `bunny backup` is enough: it mounts the
  drive, backs up and unmounts it again. Folders you don't need a copy of stay
  out with `leave_out = ["~/Downloads"]` under `[backup]`. Old backups go by
  themselves after each new one: bunny keeps one a day for a month, then one a
  week. With `every = "hour"` (or `"day"`) it backs up by itself whenever the
  drive is plugged in. `bunny status` says how long
  ago the last backup was, and warns after 7 days when the config names a
  drive, or at once when a backup by itself failed.
- **Tab finishes bunny's commands and options** in bash, zsh and fish.
  `bunny completions bash` (or `zsh`, `fish`) prints the script; one line
  in your shell's start-up file turns it on (the Guide's "Finish bunny's
  commands with Tab" says which). It finishes package names too: `bunny add
  fire` offers `firefox` and `firejail`, `bunny remove` offers what's in your
  config, and `bunny rollback` shows the saved generations with what each was
  saved before.
- **`bunny backup` takes your bunny config along** (`/etc/bunny`), so the
  drive alone can bring back a dead computer: your files, and a new install
  with the same programs and settings. The Guide has the steps.
- When an install needs other settings first, **bunny shows the lines to
  write in `bunny.toml`**, not only which packages need something. Enter lets
  bunny write them; `n` shows every line again with the file they go in, so
  you can write them yourself. With `needed_settings = "show"` under
  `[system]`, bunny never asks and only shows them.
- When a package, service or repository is on your system but not in
  `bunny.toml`, `bunny plan` and `bunny status` now **show the lines that add
  it**, the file they go in and where to paste them, instead of only "Add them
  to `services`". `bunny diff` says how to keep a repository too.
- **More messages show the line to write**, with the file and the place, where
  they only named a setting: prebuilt packages that would stop, a switch that
  would leave nobody an admin, Flatpak leaving while an app still needs it, and
  `bunny wifi` without a Wi-Fi program.
- With Limine as the boot menu, **an update of Limine now reaches the
  start.** Until now bunny copied Limine to the EFI partition only when you
  installed, so a newer one never got there. If you signed Limine with your
  own Secure Boot keys, bunny signs the new one too, before it goes in
  place. If anything goes wrong, the old one stays and still starts.
- **`bunny.lock` also notes the USE flags each package was built with.** Two
  computers with the same versions can still be built differently, and bunny
  used to call them the same. `bunny diff` now lists those packages and which
  flags differ; `bunny plan` and `bunny status` mention them. The flags are
  only noted, not held. A lock you already have gets them at the next
  `bunny switch`.
- **Your other systems in Bunny's boot menu** (Limine only, for now):
  `other_starts = { Fortnite = "Gentoo EAC" }` under `[boot]` adds an entry.
  Picking it restarts the computer once, straight into that start. It works
  for Windows too.
- **See your drives: `bunny disk`.** Each drive is one long bar with plain
  names ("Bunny Linux and your files, 250 GB used"), what it's for and
  how much is free. It says so when a drive is locked or it can't tell
  what's on it. Device names only with `--devices`. It only looks; setting
  up and erasing drives come later.
- **Get everything back from a backup: `bunny backup --restore`.** For a
  laptop that died, or to look through an old backup. All of it goes into one
  new folder in your home folder, like `laptop 2026-12-28`, and the files you
  have now stay as they are. You pick the computer, the backup and the
  folder's name. If something couldn't be read, it says so, and the folder's
  name says it isn't complete.
- The Guide has a page to **choose your Firefox**: the newest (recommended)
  or the long-term one, what each does differently, and how to move from one
  to the other.
- **Open a drive that already has files on it: `bunny disk --use`.** It lists
  the drives you can open, puts the one you pick in a folder named after it,
  like `/mnt/my-games`, and shows the line that opens it at every start.
  Nothing is erased. For Linux, Windows and USB drives (ext4, btrfs, XFS, NTFS,
  exFAT and FAT). When one can't be opened, it says why.
- `bunny hardware` says when an **older NVIDIA card** (GTX 10 series and
  before) needs an older driver, because Gentoo's newest one no longer works
  with it. The Guide's "Set up your graphics card" has the steps. Neither
  tells you to add the `kernel-open` flag any more: the newer drivers don't
  have it.
- The Guide has a **Computer Hardware** section: laptops by model, PC hardware
  by part. The first laptop is the ASUS ROG Zephyrus G16 (GU605CM), with fixes
  for its screen brightness and its keyboard light, in any colour, and
  shortcuts for its ASUS and Copilot buttons.
- The Guide's **Play Fortnite** page has a step for Limine: sign it once, and
  Secure Boot stays on for your normal start and the Fortnite one, instead of
  switching it in the firmware each time. It also has the fix for the crash
  when you leave a match for the lobby: a memory limit that Gentoo leaves low
  (found by rizitis, on Slackware).
- A new daytime VM test cuts the power at random seconds of `bunny apply`,
  three times in a row, and checks each time that the computer starts with
  its disk whole and that `bunny status` says whether the switch finished;
  then the same command must finish it. Over many days the cuts land in
  every part of a switch, not only the two the nightly test picks.

### Fixed

- **A switch no longer stops at glibc** when Gentoo's prebuilt packages are
  newer than your package list (December 30 was such a day, and fresh
  installs came up without your programs). bunny then planned to go back to
  an older glibc, which glibc refuses. Now it never does. If plain `emerge`
  stops there, the message says what to do instead of "remove glibc from
  your config".
- **An install leaves the system it runs from alone.** The new system
  shared `/run` with it, so a newer OpenSSH going into the new system could
  stop the SSH server you were logged in through: your session stayed, but
  nobody could log in again. The new system has a `/run` of its own now,
  and its services start at its first start, not during the install.
- The graphical installer opens at the right size for the screen: twice as
  big on a sharp laptop screen like a 16" 2560×1600 one, where it was tiny,
  and as before on ordinary monitors and in VMs.
- **A drive that btrfs joined with another one is never taken for free.** Linux
  shows such a pair as mounted on only one of the two. `bunny install` could
  offer the other one for erasing when run on a computer in use, and `bunny
  backup` could write a backup to a drive that holds part of your own files.
  Both now refuse it.
- `bunny secure-boot enroll` now also puts in keys you added to sbctl
  yourself, and names them before it asks. It used to leave them out, so a
  start signed with one of them, like the Fortnite one, would have stopped
  working. With Limine it says plainly that it can't do this yet, instead of
  suggesting `secure_boot = true`, which bunny refuses there.
- **`bunny import` keeps `earlier_versions` on.** On a system that keeps
  earlier versions of your files, the imported config didn't say so, and the
  next switch would have turned them off.
- A config with brackets nested thousands deep no longer gets only the TOML
  reader's "recursion limit exceeded" under a 100,000-character line: bunny
  cuts long lines short (with …) and says in plain words what's wrong and
  what to look for. Found by the new daily fuzz run, which throws millions
  of random configs at bunny on GitHub's machines to make sure none makes
  it crash.
- A program that needs systemd, which Bunny Linux doesn't use, now gets a
  plain answer: which USE flag to turn off, or that it can't be installed
  here. Before, bunny suggested turning `systemd` on for more packages, then
  showed emerge's list of blocked packages. Found by the tinderbox, the
  daytime test that installs random packages with random flags.
- When the settings bunny finds aren't enough to install something, it now
  explains what's still in the way itself, instead of quoting emerge.
- `bunny diff` could say the system didn't match your config, and
  exit with 1, without listing anything. That happened when the only
  differences were things bunny sets up itself (the console font, waiting
  for udev at every start, the start check, microcode, a tidier boot menu)
  or settings outside Portage (Flatpak, the firewall, dark by default, the
  DNS cache, Secure Boot keys, the Gentoo profile). Each now has its own
  line, under "Other settings" or "Still to set up by bunny".
- If the power went off while `bunny apply` (or `bunny switch`) was
  removing a package, running the same command again said the system
  already matched, left the package installed, and `bunny status` kept
  saying the switch didn't finish. Now the same command finishes it: its
  preview says "A switch didn't finish" and lists what's left to remove,
  and the Unfinished line goes once it's done.
- `bunny status` no longer asks you to restart into the Fortnite start's
  kernel, over and over. That kernel has its own start entry; it isn't a
  newer one of Bunny's.
- `bunny check`, `bunny plan` and a switch now warn about USE flags that
  Gentoo's profile keeps on or off whatever you write (like one for another
  kind of processor). Before, the switch said the system matched your
  config, but the flag wasn't on the package. Found by the tinderbox, the
  daytime test that installs random packages with random flags.
- With Limine as the boot menu, `bunny status` no longer suggests
  `secure_boot = true`, which bunny then refused, and no longer asks you to
  sign kernels that start fine as they are. It says what works with Limine
  today instead.
- With Limine and Secure Boot on, `bunny status` now warns when one of
  Limine's two copies isn't signed with your key, and gives the command that
  signs it. It used to say ✓, although the computer might not start.
- A package you ask for with a slot (the part after the colon, like
  `rapid` in `www-client/firefox:rapid`) is at the top of the install list
  again, and bunny tells you when it has a ready-made version. Before, bunny
  didn't recognise it, and it could be hidden under "… and 4 more". The same
  mistake made an install with your own config skip the first switch when a
  package the computer needs to start was written with a slot.
- **Moving a program to another slot** (`firefox-bin:esr` to
  `firefox-bin:rapid`) no longer leaves you without it. When `bunny.lock`
  held the new one back, bunny took the old one for it: it installed nothing,
  offered to remove the old one, and said the system matched. Now it asks
  whether to let the new one in.
- **After a power cut or a stopped switch, the same command now installs
  everything that was left.** When the package you asked for was already in,
  bunny said it was done and left the others out, and a changed USE flag could
  be written down without its package being rebuilt. `bunny update` caught up
  on both.
- **When `bunny.lock` holds back several packages, bunny asks once.** A newer
  Firefox can need newer versions of three or four others. bunny used to ask
  about each in a round of its own, show the whole plan again every time, and
  give up after the fourth. Now it finds all of them first, shows one list, and
  after your yes goes straight on to the install. A program that also needed a
  testing version stopped there without offering the choice; now it does.

## [0.3.0] - 2026-12-28

**Bunny Linux 0.2 alpha**, with version 0.3.0 of its tool, bunny.

**Build it your way. Break it. Go back.** Every change saves your system
first, so you can try something new and still go back to what worked, even
from the boot menu.

It's an alpha and one person's project: try it in a VM or on a spare computer
first, and tell us what confused you, on GitHub or the
[Fluxer server](https://fluxer.gg/lsOH4EAo).

The live USB image is `bunny-linux-0.2-alpha-x86_64.iso`, attached below. It
starts at the terminal: connect with `bunny wifi` (or a cable), then run
`bunny install`. The [Guide](https://bunnylinux.org/guide/start/installing.html)
walks through it.

**Already on Bunny Linux 0.1?** Its installer copied bunny in by hand, so
`bunny update` doesn't bring you the new one. It takes a few commands, once:
[Coming from Bunny Linux 0.1](https://bunnylinux.org/guide/start/getting-bunny.html#coming-from-bunny-linux-01).

**What's new, in short:**

- **Write your config first, then install from it.** The new computer starts
  the way you described it.
- **Limine** as a second boot menu, next to GRUB. Both can undo the last
  change.
- **An update keeps going** when one package fails, and bunny says which one
  was held back and why.
- **Every start is checked.** `bunny status` says what went wrong and what to
  do about it.
- **Flatpak apps** can go in `bunny.toml`, next to everything else.

**Known problems:**

- If the power goes out while bunny is removing a program, the removal can
  stay unfinished.
- `bunny diff` can miss some changes.
- Secure Boot with your own keys works with GRUB only, not yet with Limine or
  an NVIDIA card, and has only been tested in a VM. The USB itself needs
  Secure Boot turned off.
- The installer runs in the terminal. The graphical one comes back later.

<details>
<summary><b>All changes since Bunny Linux 0.1 (bunny 0.2.0)</b></summary>

- Fixed: when a package repository's server answered with an error (Codeberg
  gave hyproverlay, where Hyprland comes from, a "504" one night), bunny told
  you to check that your computer was online. Now it tries again twice, 30
  seconds apart, and if the server still fails it says the problem is on the
  server's side. Running the same command again also downloads the
  repository again: a failed download used to leave an empty folder that
  bunny took for a finished one.
- Bunny Linux is on X too, as [@bunnylinuxorg](https://x.com/bunnylinuxorg). The README, the Guide
  and the bottom of every page of the website link to it.
- The website has a News page, <https://bunnylinux.org/news.html>: releases
  and stories from the project, newest first.
- A new Guide page, "Privacy": what bunny and the website contact, what the
  other side sees, and how to check. bunny has no telemetry.
- A new Guide page: "Play Fortnite (NVIDIA, by hand)". It adds a second way
  to start the computer, with a kernel Easy Anti-Cheat accepts, and leaves
  the normal start as it is. It uses firesand's Gentoo-EAC-v2-Fortnite
  project and CachyOS's signed kernel.
- Fixed: some starts came up without a network card, or without the graphics
  card's driver. The computer asked udev (the program that loads drivers) to
  load them before udev was listening, and it never heard. Each start now
  waits until udev answers. New installs and the live USB have this; on a
  system you already have, the next `bunny switch` adds it (the plan says
  "Drivers at every start"), and it counts from the next restart.
- `bunny wifi` no longer says "Connected" the moment it joins a network.
  It waits (up to 20 seconds, saying so) until the router has given the
  computer an address and a name looks up, then says "✓ Connected to
  <network>, and online." If one of those doesn't come, it says which, in
  plain words, and what to try, instead of leaving you to find out from a
  failed download.
- A power cut just after a switch writes the boot menu or a startup image
  can no longer leave them empty or half-written: bunny now makes sure each
  one is on the disk before it goes on. Before, on the EFI partition, a new
  boot menu could wait in memory for up to half a minute, and a computer
  that lost power then could start to an empty GRUB or Limine menu.
- A new nightly VM test cuts the power in the middle of `bunny apply`
  (twice: while emerge installs, then while the boot menu is written) and
  checks the computer starts again, `bunny status` says the switch didn't
  finish, and running the same command finishes it.
- With Secure Boot on, `bunny status` warns about a kernel in /boot that
  isn't signed with your key (one installed by plain `emerge`, or one whose
  signing failed), because the firmware won't start it. The warning names
  the kernel and gives the command that signs it.
- When `bunny secure-boot enroll` fails because the firmware's storage for
  its settings is full ("no space left on device"), it now says what to
  do: move out the crash records `bunny status` shows, restart, and try
  again.
- Five different configs are now installed for real in the nightly VM
  tests, one a night in turn: the minimal starter, a Hyprland desktop set up
  as the Guide says, Limine on an encrypted disk, a few changed USE flags
  with one package compiled from source, and a Flatpak app. Each installed
  system is checked, and started where the test machine can (not yet the
  encrypted one: it can't type the disk password).
- The Guide's "Install Bunny Linux" page is now run as written in a VM test
  every night: its commands, in order, with the answers it gives, so the
  page can't quietly drift from what `bunny install` asks and prints.
- A new Guide page, "Choices Bunny makes for you, and how to change them",
  goes through Gentoo's Handbook step by step: what Gentoo lets you choose,
  what Bunny Linux picked, and whether you can change it (a setting, at
  install, by hand with a recipe, or not yet). It has recipes for the time
  zone, the language, the keyboard layout, the system logger, cron, time
  sync, file indexing, Tab completion and a fixed IP address, and says in
  one place what isn't possible (systemd, musl, BusyBox, MBR booting, ZFS).
- Undoing a change (`bunny rollback`, or "Undo the last change" in the boot
  menu) now swaps the old and new system in one step, so a power cut at the
  wrong moment can't leave a disk that won't start. On a system whose `mv`
  is older than coreutils 9.5 it still takes two steps, and if the power
  goes between them, the next start puts your system back as it was by
  itself. bunny also makes sure the swap is on the disk before it says
  "restart", and `bunny clean` removes the copy a cut-off undo leaves
  behind. The check at each start only runs on a system that starts from
  `@`, so a system set up another way gets no warning.
- The Guide's list of pages is grouped by job: Your desktop, then Everyday
  tasks as Software, Keeping it healthy, Hardware, System and security,
  Gentoo's way of building, and More than one computer. Groups fold, so the
  list fits on one screen. Every page keeps its address.
- The "checked by an older bunny" line now really shows after bunny itself
  is updated: the older bunny's notes don't keep a time, so the notes
  file's own time is used. A notes file that can't be read as notes (cut
  short, or edited) is no longer "nothing wrong": the Start check line
  says its notes are broken and how to check this start again.
- `bunny rollback` no longer goes ahead when it can't look for separate
  subvolumes inside the system (like `/srv` or `/var/lib/docker`): before,
  a failed look counted as "none", and the restored system had empty
  folders where they were (the data was safe, but looked gone). Now it
  stops before changing anything, says so in plain words and gives the
  command that shows btrfs's own message. `bunny clean` stops the same way.
  When the temporary mount bunny uses for this can't be unmounted
  afterwards, it says so instead of staying quiet.
- The Guide has a new page, "How your desktop starts", first under
  Desktops: what a seat, the runtime folder (`XDG_RUNTIME_DIR`) and D-Bus's
  two buses are, the order they come up in when you log in, what each costs
  if it's missing (with the exact error), which desktop needs what, two
  commands to check your own system, and what isn't possible yet (seatd,
  greetd, auto-login). The glossary gains D-Bus, elogind, PAM and Seat.
- "Edit it again?", asked when a config you're editing during the install
  still has a mistake, now says what answering no really does. With
  `--new-config`, and with `--edit` before the install, no stops there:
  nothing is installed or erased, the file keeps your changes (mistake
  included), and bunny says how to check it. With your own `--config` and
  `--edit`, no puts your config back as it was before the edit, keeps your
  edits next to it as `bunny.toml.edited`, and the install goes on; the
  two commands it prints to apply them later use `doas` if your config
  chose it, `sudo` otherwise. It used
  to promise "the starter settings that work" in all three places. Also,
  no answer at all (Ctrl+C, or nobody typing) now counts as no instead of
  opening the editor again and again.
- The live USB's "run from memory" entry no longer shows a blank screen
  while it copies itself into memory, which looked like a freeze. It now
  shows one line with how far it is ("Copying Bunny Linux into memory...
  40% (360 of 900 MB)"), says plainly when the computer doesn't have
  enough memory for it and what to pick instead, and says so when the copy
  stops moving (a slow or failing USB stick). The other entries are
  unchanged.
- The Guide's "Install Bunny Linux" page is now one short main path, in
  seven steps. Making the USB drive, installing from another computer over
  SSH, writing your config before installing, and what to do when the
  install goes wrong each have a page of their own under it, linked with
  what skipping each one costs.
- The Guide's "Check that everything is in order" now leads with the job:
  run `bunny status`, here's what a healthy screen looks like, and what to do
  with a ⚠ or ✗ line (each line's name links to what it means). Every line
  and message it can show moved to a new page under Going further, "bunny
  status, line by line", which also says what the Secure Boot line shows
  now that Secure Boot can be turned on.
- The Guide's table of contents is easier to follow. "What to do first" and
  "Your first five minutes" are one page now: people coming from an existing
  Gentoo start with its first section (hand your system to bunny), then
  carry on with everyone else (old links still land there). "Reading
  Gentoo's docs the Bunny way" moved into Start here, and "Helping test"
  into Going further. "Graphics cards and CPU features" is two pages:
  "Graphics drivers and processor updates, in detail" (a task) and "Build
  programs for your processor (CPU features)" (build tuning). A new page,
  "Back up your files and your config", says why generations aren't
  backups and walks through copying `/home` and `/etc/bunny` to a USB
  drive and putting them back. `bunny hardware` now names the Guide page
  that really has the NVIDIA recipe ("Set up your graphics card").
- Right after a new bunny replaces an older one, `bunny status` no longer
  says the start check "didn't run" when the older bunny did run it: it
  says "checked … by an older bunny", with `doas bunny boot-check` to
  refresh its notes. Notes from an earlier start still say "this start
  wasn't checked".
- `bunny status` says when a switch or update didn't finish: stopped with
  Ctrl+C, stopped by an error, or cut off (bunny closed, the computer went
  off). It shows what it was doing and both ways on, each command on its own
  line: run the same command again to finish it, or `bunny rollback` to go
  back to just before it. Before, status only said the config wasn't applied
  yet, and "Last change" quietly kept naming the switch before.
- The project's Bluesky account now uses the handle `@bunnylinux.org`, so
  the links to it in the README, the Guide and the website footers point at
  <https://bsky.app/profile/bunnylinux.org>.
- The website has a Help page, <https://bunnylinux.org/help.html>: where to
  look in the Guide, where to ask a question (the Fluxer help forum), where
  to report a bug (GitHub issues) and how to report a security problem
  privately, plus what to include when asking. The top menu's "Community"
  link is now "Help"; the Fluxer invite is on that page and on the home page.
- The project's social accounts, Mastodon
  (<https://mastodon.social/@bunnylinux>) and Bluesky
  (<https://bsky.app/profile/bunnylinux.bsky.social>), are now linked from
  the README, the Guide's front page and the footer of the website's home
  and download pages.
- After `bunny update`, `bunny status` says the last change was "an
  update", not "a switch", and `bunny rollback list` says "before an
  update" and "Running now: your system after the update at …". Updates
  from before this change keep reading as a switch.
- The project's Mastodon account, <https://mastodon.social/@bunnylinux>, is
  linked from the website's home page, so Mastodon can show its website as
  verified. Nothing changes on the page itself.
- The website and the Guide have their own address: <https://bunnylinux.org>.
  bunny and the live USB now point there; the old
  `bunny-linux.github.io` links forward to it.
- The website, the Guide and the README show the real bunny logo, and the
  browser tab shows it as the favicon.
- Bunny Linux has its real logo: a hand-drawn bunny by Nataliia Fedorova.
  The files are in `branding/logo`, and the Guide's Credits page names her.
  The system still shows the placeholder logo until it's swapped in.
- The live USB's boot menu entry that runs everything from memory is now
  called "Bunny Linux live USB (run from memory)", so it fits the screen;
  before, its long name was cut off on laptops. The Guide's install page
  lists every menu entry and when to pick it. Building the USB image now
  checks the menu first (titles that fit, every entry finds the USB), and
  the image's automatic check starts the run-from-memory entry too.
- The start check now also runs after waking from sleep, where elogind is
  set up (any desktop): a switch adds a small script that elogind runs
  after waking, and the log marks that block "after waking from sleep".
  `bunny status` has a new **Start check** line that tells "checked, fine"
  from "not checked": when it last ran, whether that was after waking, and
  how to check now when this start or this wake-up wasn't checked.
- A full disk no longer breaks a switch halfway: with less than 1 GB free,
  `bunny apply` and `bunny update` stop before changing anything, say the
  disk is full and what to free. A change that only removes things still
  goes ahead. And if the disk fills up during a switch anyway, `bunny
  explain` (and the switch's own summary) now says so in plain words.
- `bunny status` fits an 80-column window, the plain console included. The
  Updates, Security, Flatpak, restart and "not a package" lines used to run
  past the edge; now their sentences wrap, and each command (`doas bunny
  update`, `glsa-check --dump 202512-14`, `bunny add --flatpak …`, `doas
  reboot`) is on a line of its own, whole, so it can be copied. A very long
  command goes on over a second line ending in ` \`, which still pastes as
  one command.
- New Guide page: "Pick faster download servers (mirrors)". How to find a
  server near you on Gentoo's list and use it for source code, ready-made
  packages and the package list, how to check each one, and how to go
  back. bunny itself is unchanged: it leaves these settings alone, and a
  `mirrors` setting in the config is planned.
- On a preview install, `bunny update` updates bunny itself: it checks
  whether bunny's code has moved on since yours was built, says so before
  asking, and rebuilds it after everything else. Before, a preview bunny
  only got newer by running emerge by hand.
- Ctrl+C during `bunny install` cleans up after itself: bunny stops what's
  running in the new system, unmounts it and locks the disk again, so the
  same command can simply be run again. Before, the disk stayed mounted and
  unlocked, and the next install said it was in use.
- A config that isn't valid TOML is explained: under the reader's message,
  bunny says what it means and what to change ("a list isn't closed … the
  mistake is usually at the end of line 3", "the closest one is
  `undo_entry`"). A package name that doesn't exist and a USE flag its
  package doesn't have now say which file and line they're on.
- Every start is checked by itself: a small service, `bunny-boot-check`,
  runs last at each start and writes what went wrong (a service that didn't
  start, microcode that didn't load) to `/var/log/bunny/boot-check.log`,
  marking what's new since the start before. In developer mode, anything
  new is kept for `bunny report` (and sent by itself with `report =
  "auto"`). A switch adds it; `check = false` under `[boot]` turns it off.
- `bunny status` lists system-wide Flatpak apps that aren't in your config
  (installed from the COSMIC Store, with `flatpak install`, or from a file),
  and says where each came from. Apps from Flathub get one command that keeps
  them all: `bunny add --flatpak <IDs>`, which is new and adds Flatpak apps to
  `[flatpak] apps` (an app that's already installed isn't downloaded again,
  and bunny still never removes it). An app installed from a file is
  explained plainly: it won't update and can't come back from the config.
- `doas bunny status` also says when Linux crashed in an earlier start (the
  kernel's own words, kept by the firmware, and how to save and clear
  them), when the processor reported a hardware error, and when a driver
  asked for a firmware file that isn't installed (and which package has
  it). As your user, it says that `doas bunny status` checks these.
- After moving to NetworkManager, dhcpcd (and iwd, wpa_supplicant, connman
  or a netifrc `net.*` service) no longer keeps starting at boot beside it
  when its package stays installed or you took it out in two steps. While
  `NetworkManager` is in `services`, the plan lists them under "Stops
  starting at boot (NetworkManager handles the network)" and the switch
  takes them out of the boot list, without cutting the connection in use.
  A network service you list in `services` stays. The "Move the network to
  NetworkManager" Guide page uses `doas` and says how to check it worked.
- When a program you add needs a newer version of something bunny.lock
  keeps where it is (Firefox picking LLVM 23 while you have lld 22), bunny
  no longer shows emerge's "have been masked" message or calls it a Gentoo
  block. It says what's held back and asks: keep the version you have (it
  adds the USE flag that picks it, like `llvm_slot_22`, to the program's
  `[pkg]` section), let the newer one in for this switch only, or stop.
- A mistake in the config says which file and line it's on (`Where:
  hosts/laptop.toml, line 20`), so with a host file you no longer have to
  guess which of the two files to open. `bunny check`, `bunny plan`,
  `bunny switch` and the installer all show it.
- `bunny status` no longer warns about firmware when the driver loaded
  another version of it (Intel's Wi-Fi asks for its newest file first, then
  takes the one that's installed), and its Secure Boot note wraps to the
  window.
- `bunny status` says what went wrong at the last start: a service that
  failed to start and still isn't running (with what to do about it), and,
  on an Intel computer, microcode that was installed but didn't load.
- On an Intel computer, bunny installs the processor's newest microcode
  (Intel's own fixes for the processor) and rebuilds the startup image so
  it loads at start. Without it, the processor runs the older microcode from
  the computer's firmware; a laptop with a new Intel processor crashed
  ("Not all CPUs entered broadcast exception handler") when its charger was
  pulled. `[hardware] microcode = false` turns it off. Run
  `doas bunny switch` once to get it.
- The console font loads at boot on laptops where it failed with "Unable to
  load such font with such kernel version" and "consolefont failed to start"
  (seen on an Intel laptop): it now waits until the graphics driver has the
  screen. Big screens (1440 dots tall or more) get a double-size copy of
  bunny's font, so the text console stays readable. Run `doas bunny switch`
  once to get both.
- Two wrong explanations fixed, found by the canary's new checks on the newest
  Portage: a package blocked on purpose (`package.mask`) was explained as a
  testing version when some versions were also testing, and a package that
  only needed its licence accepted was called "not available for your kind
  of computer". bunny now explains the easiest version's real obstacles:
  the block first, then a licence and a testing keyword, both when both are
  needed.
- "Restart to use the new kernel" no longer stays on forever after you remove
  a newer kernel: a leftover drivers folder in `/lib/modules` doesn't count,
  only kernels that are installed.
- The install list is easier to read on wide screens: one long rebuild reason
  no longer pushes every `compile` label to the far edge, and when
  everything compiles (or everything is ready-made) the first line says so
  instead of every row.
- Secure Boot, from the milestone's outside review: `bunny status` says
  "with your own keys" only when the firmware's list of trusted keys has
  your certificate (also as your user, from a public copy bunny keeps),
  and otherwise says it couldn't check; "signed with your key" before
  enrolling matches the signature's signer record exactly and stops when
  your certificate can't be read. The Guide says plainly what Secure Boot
  doesn't check (GRUB's menu, the kernel's options, the startup image) and
  why disk encryption matters.
- A computer installed from a **preview USB** gets bunny compiled from its
  newest code, the same code as the USB, instead of the last release. The
  release could be older than the USB and unable to read what the install
  wrote (`loader = "limine"` stopped every bunny command on a laptop
  installed from a preview). Its `hosts/<computer>.toml` says so, with the
  two lines to remove once a newer release is out. A config of your own that
  installs the released bunny (`app-admin/bunny-bin`) from a preview USB
  stops before the first switch and says what to change. Release USBs are
  unchanged.
- Flatpak apps can be listed in `bunny.toml` (`[flatpak] apps =
  ["org.videolan.VLC"]`): `bunny check` checks the IDs, `bunny plan` shows
  them, and `bunny switch` installs them for every user (adding Flatpak and
  Flathub itself) and removes the ones it installed once they leave the
  list. Apps you installed yourself are left alone, and undo puts the apps
  back as they were. New Guide page: "Install desktop apps with Flatpak".
- The Guide has a Credits page: Gentoo, NixOS's idea, OpenRC, the boot tools,
  the desktops, the libraries bunny uses, and how Bunny Linux was made.
- With Secure Boot on, the boot menu's "Undo the last change" entries start
  too: `bunny apply` signs their kernel copies with your key.
- Secure Boot with your own keys (new, VM-tested, GRUB only):
  `secure_boot = true` under `[boot]` makes the keys, signs the kernel and
  GRUB, and `bunny secure-boot enroll` puts the keys into the firmware. A
  kernel that comes ready-made, signed by whoever built it, is signed with
  your key too, and enroll checks for your key, not just any signature. It
  needs a TPM, and enroll refuses without one. Not yet with Limine or an
  NVIDIA card. See the Guide's Secure Boot page.
- `bunny install` checks Gentoo's signature on the base system (stage3) it
  downloads, with Gentoo's key from the USB, before using it, and says which
  key signed it. A checksum from the same mirror could be changed along with
  the file; the signature can't. A download that fails the check is deleted,
  never unpacked, and the install stops with the reason. If the computer
  lacks what the check needs (`gpgv`, Gentoo's key), the install says so
  before touching any disk.
- The website's download page says plainly what you're getting before you
  download: it's an alpha (try it in a VM first), it erases the whole disk
  you pick, what you need (UEFI, Secure Boot off, internet, a USB stick),
  back up first, and how to get back if it won't start. It also shows how
  bunny works in four steps and a real emerge error beside bunny's
  explanation of it (a test keeps that explanation the same as what bunny
  really prints).
- For contributors: a pull request that changes the risky parts of bunny
  (picking the disk, `[files]` paths, boot code and menus, rollback, the
  release workflows) now needs a VM test of what happens when it goes
  wrong, an answered reviewer checklist and the label `root-path`. The new
  "Root paths" check says, in plain words, what's still missing
  (`docs/ROOT-PATHS.md`, "Review gates").
- `bunny install` with "compile everything" no longer stops at the kernel
  with "Module 'btrfs' cannot be installed": the tools the kernel's
  startup image needs (btrfs, and cryptsetup for an encrypted disk) are
  installed first.
- After a kernel or NVIDIA driver update, `bunny apply`/`update` end with
  "Restart to use the new kernel" (or driver), and `bunny status` keeps
  saying it until you restart.
- `bunny install`'s plan says what this install really does: Limine or GRUB,
  compiled or prebuilt, and, with your own config, that everything it lists
  (a desktop too) comes before you restart. It no longer says "with sudo"
  when your config picks doas.
- The Guide's install page shows how to carry on from another computer over
  SSH (and what to do about a changed host key or an unknown terminal type),
  and why the long install itself runs on the new computer.
- `bunny wifi`'s signal bars on the plain screen (the live USB, a computer
  without a desktop) are blocks its font can draw, `███░`, instead of
  `#▆#`. Terminals on a desktop still show `▂▄▆█`.
- On the live USB, `bunny hardware` says to paste into the config you'll
  install from (not the USB's own host file) and to check it with the
  install's dry run, and it reads the CPU features: the USB now has
  `cpuid2cpuflags`. The USB also knows kitty's terminal type, for SSH from
  kitty.
- bunny itself is a package on a Bunny install now, so `bunny update` keeps
  it up to date: `app-admin/bunny-bin`, or `app-admin/bunny` (compiled) when
  you choose to compile everything. The installer's copy in `/usr/local/bin`
  is removed once the package's is there. On a system installed before this,
  `bunny status` says so and how to fix it. Each release also has a source
  tarball with its Rust crates, so `app-admin/bunny` compiles a release
  without downloading anything else.
- `bunny install --new-config FILE --loader limine` writes `loader = "limine"`
  into the new config, and installing from a config that doesn't name a boot
  menu follows `--loader` instead of refusing.
- Downloads are signed: the bunny binary, every release's USB image and the
  Preview carry a GitHub attestation, so you can check they were built by
  Bunny Linux's own workflow, not only that they downloaded whole:
  `gh attestation verify <file> --repo bunny-linux/bunny-linux`. The Guide's
  install pages show how.
- Repositories and git: the starter `bunny.toml` says why `dev-vcs/git` is
  there; `bunny check` and `bunny plan` warn when `repositories` lists one
  but git isn't in `packages`; a switch installs git first when the config
  has it but it isn't installed yet; `bunny add eselect-repository` says you
  don't need it; `bunny status` lists repositories added outside bunny.
  Guide: "Add a repository" and "Bunny on plain Gentoo" (no
  eselect-repository needed).
- Limine as a boot menu, chosen at install: `bunny install --loader limine`.
  bunny writes Limine's menu itself (the newest kernel, older ones under
  "Other kernels", your `[boot] kernel_options`) after every switch and every
  kernel install. GRUB stays the default.
- Limine's menu has "Undo the last change" and "Earlier versions" too
  (`[boot] undo_entry`), starting the kernel copies bunny keeps on `/boot`.
- `bunny add` and `bunny check` catch typos one or two keys away (`mvp` →
  media-video/mpv, `tumx` → app-misc/tmux), and a name is no longer
  "ambiguous" because of Gentoo's account or virtual packages (`bunny add
  openssh` picks net-misc/openssh).
- `bunny status` shows whether Secure Boot is on (read from the firmware),
  as information. New Guide page "Secure Boot": where it stands and what's
  planned.
- `bunny install` checks the answers given as options (`--user`,
  `--hostname`, `--timezone`, `--keymap`, and what `--yes` needs) before
  showing the disks, so a name like `--user sudo` is refused at the start,
  not after you've confirmed the erase.
- `[desktop] wayland = true` now also turns on the `wayland` USE flag for
  every package, so apps open on a Wayland desktop instead of failing with
  "The DISPLAY environment variable is missing" or "EGL: Failed to
  initialize". It's added on top of your own flags (make.conf's `USE=` line
  or `[build] use`), the plan shows it marked "from [desktop]" with the
  packages it rebuilds, and `"-wayland"` in `[build] use` keeps it off.
- A switch that stops because the disk is full (or read-only) while writing
  package.use, the keyword and licence files or the world file now puts back
  everything it had already changed, make.conf and the profile included,
  like a switch you said no to. Before, those stayed changed until you ran
  the command again or `bunny rollback`.
- `bunny update` keeps going when one package fails: everything else is
  updated, and it says which packages were held back and why (the step that
  failed and the command to read its log, or the package it needed). They
  stay at the versions you had. `bunny switch`, `add` and `remove` still
  stop at the first failure.
- `bunny hardware` also suggests how many programs compile at once
  (`[build] makeopts`), worked out from the processor's threads and the
  memory, so a big compile can't freeze a computer with little memory.
- After each switch, bunny removes generations older than the newest 10, with
  one line saying how many (`[generations] keep` in bunny.toml changes the
  number; 0 turns it off). `bunny status` and switches warn when the disk is
  nearly full. `bunny apply` works as another name for `bunny switch`.
- Config first, then install: `bunny install --new-config bunny.toml` writes
  a config to change by hand (nothing is erased), and `bunny install --config
  bunny.toml` follows it from the very first package (licences, compiling
  everything, the kernel). `--edit` now opens the config before anything is
  installed. `--editor nano|vim` picks the editor.
- `bunny install` asks two more questions: which software may be installed
  (free software only, free software and firmware, or everything) and
  whether to download ready-made programs or compile everything on this
  computer. Both are one line to change later. `--licenses` and
  `--compile-all` answer them ahead of time. New Guide page: Licences.
- The website has a home page and a download page, in the same look, with
  no scripts. The Guide moved to `/guide/`; old Guide links still work and
  move you to the new address.
- The Guide has the same top bar and footer as the website mockups (Download,
  Community, GitHub), "Previous page / Edit this page on GitHub / Next page"
  under every page, and amber "If you see this" boxes.
- The Guide has the Bunny Linux look: black, Geist fonts shipped with the
  site (no requests to other sites), calmer code blocks and note boxes, and a
  lighter warm-paper theme for people who choose it.
- A full or read-only disk never leaves half a file: bunny writes make.conf,
  its package.use, package.accept_keywords and repos.conf files, and the
  world file beside the old one and swaps it in, like it already did for
  `[files]` and the sudo or doas file. The error says in plain words that
  the disk is full (or read-only) and what to do.
- Undoing a change when `/boot` is its own partition never puts back half a
  kernel: if a kept kernel file is missing, `/boot` is left as it is and
  bunny names the missing file.
- Guide: a new page, "What bunny promises (and what it doesn't)": exactly
  what bunny.lock pins and what it doesn't, what "the same system on
  another computer" means, what undo brings back, how a switch differs from
  NixOS's, and step-by-step recovery when a switch stops halfway, the power
  goes out or the system won't start.
- `bunny repo add` no longer repeats the repository's name or the trust note
  (the plan already shows it).
- New: a "Tested on" page in the Guide (every computer Bunny Linux has run
  on, what works and what doesn't, and how to add yours), a map of every
  place bunny changes the system as root for reviewers
  (`docs/ROOT-PATHS.md`), and `GOVERNANCE.md` (who decides, and how to
  become a reviewer or maintainer).
- Guide: new everyday pages on how programs are built (make.conf, CPU,
  USE flags), services, sound, the firewall, sudo or doas, and keeping your
  own system files in the config. Also: setting up your graphics card
  (Intel, AMD, NVIDIA), the kernel, and reading Gentoo's wiki the Bunny way,
  plus friendlier openings on a few older pages.
- Security: a SECURITY.md that says how to report a security problem
  privately (GitHub's "Report a vulnerability" button), what counts, and
  that only the latest release gets fixes. Every change is now checked for
  known security problems and licences in the crates bunny is built from
  (cargo-deny); `serde_json` moved to 1.0.157 to fix three advisories.
- NVIDIA's driver (and other kernel modules from outside the kernel: ZFS,
  VirtualBox, Broadcom Wi-Fi) gets the `dist-kernel` USE flag by itself when
  the system uses Gentoo's ready-made kernel, so it's rebuilt with every
  kernel update. Before, a kernel update could leave NVIDIA with no driver.
- `bunny add` no longer offers to add a repository by itself (it used to for
  Hyprland, Mango and Howdy). Adding GURU, hyproverlay or any other
  repository is your choice, in `bunny.toml`; when a package isn't found,
  bunny points to the Guide's "Add a repository" page.
- New: `bunny repo add <name>`, `bunny repo list` and `bunny repo remove <name>`
  add, show and take out package repositories (GURU, hyproverlay, …). `add`
  checks the name against Gentoo's list and shows who runs the repository
  first; `remove` warns about installed packages that came from it.
- Guide: a new everyday page, "Software that isn't in Gentoo": checking
  other repositories first, then Flatpak, AppImages, vendor downloads in
  `/opt`, Ubuntu or Arch tools with distrobox, and Python and Node tools in
  your home folder, with a way to keep a note of what isn't in bunny.toml.

</details>

## [0.2.0] - 2026-12-13

**Bunny Linux 0.1 alpha.** The first alpha of Bunny Linux, the distribution,
with version 0.2.0 of its tool, bunny. They have two version numbers because
bunny was released on its own first (0.1.0, November 17, for existing Gentoo
systems); from now on each Bunny Linux release says which bunny it has.

Alpha means it installs from its own USB and runs day to day on the
maintainer's laptop, but it's young: try it in a VM or on a spare computer
first, and tell us what confused you, on GitHub or the
[Fluxer server](https://fluxer.gg/lsOH4EAo).

The live USB image is `bunny-linux-0.1-alpha-x86_64.iso`, attached below. It
starts at the terminal: connect with `bunny wifi` (or a cable), then run
`bunny install`. The [Guide](https://bunny-linux.github.io/bunny-linux/)
walks through it.

**Known issues:**

- On some laptops the console's font doesn't load at start-up ("consolefont
  failed to start"), so ✓ and the Wi-Fi signal bars show as other
  characters on the laptop's own screen. Over SSH and in a desktop's
  terminal they look right.
- The USB's boot menu entry "load everything into memory…" is cut off at
  the edge of the screen.
- The graphical installer isn't on the USB yet; it comes back once it's
  finished and can join Wi-Fi itself.
- The desktop pages in the Guide (Hyprland, KDE Plasma) are new and still
  being tested on real hardware.

**Changes since bunny 0.1.0:**

- When a sync fails because the download didn't match Gentoo's signed list of
  files (a mirror being updated), `bunny update` says so and to try again in a
  few minutes, instead of blaming your internet connection.
- `bunny install` refuses user names that are also a command or one of the
  system's own accounts or groups (`sudo`, `doas`, `wheel`, `audio` and the
  like), and says why in plain words, instead of accepting them.
- `bunny update` syncs the package tree at most once a day, as Gentoo's
  mirrors ask: if it was synced less than 24 hours ago, bunny says when
  ("The package tree was synced at 2:52 PM, so bunny uses that.") and uses
  it. `bunny update --sync` syncs anyway.
- When an update (or switch) installs a new GRUB, bunny now also runs
  `grub-install`, with the options `bunny install` used, for both copies on
  the EFI partition, then rebuilds the boot menu, and says so. Before, only
  the menu was rebuilt, and GRUB's old boot code next to its new files could
  stop the computer from starting. If grub-install fails, the old boot code
  is put back. With `sbctl` on the computer, a note says how to sign the new
  files for Secure Boot.
- `bunny wifi` shows the 10 strongest networks first, then "Type m for more
  (32 networks)." Type `m` to see them all; any number still works, even for
  a network that isn't shown yet.
- The Guide has a new page, "Add a repository (GURU, hyproverlay and others)":
  every step to copy and paste, with what you should see, including testing
  versions, checking it worked and taking a repository away again.
- The Guide has a page per desktop (KDE Plasma, Hyprland, Mango and Sway),
  each a full recipe: the bunny.toml lines, the exact `bunny add`, the
  restart, how to start it, the first keys and what to do when it fails.
  "Add a desktop" is now a short chooser, so not wanting Mango is never a
  dead end.
- The Guide's "Install a program" is more practical (what to do when a
  package isn't found, how to check it worked, Flatpak step by step), and a
  new page, "Make apps look right on a Wayland desktop", covers dark mode,
  fonts, portals and themes.
- A note from the maintainer, [Why I'm making Bunny Linux](STATEMENT.md), and
  a community server on Fluxer, linked from the README, the Guide and
  CONTRIBUTING.
- CONTRIBUTING is now a short, friendly page about ways to help (most aren't
  code); the code map and the rules moved to `docs/ARCHITECTURE.md`. New
  issue templates: something went wrong, something was confusing, an idea.
- The live USB starts at the terminal: the graphical installer is off the USB
  until it's finished and can join Wi-Fi itself (a later version). Install
  with `bunny wifi` (or a cable), then `bunny install`, as the Guide shows.
- `bunny install` (and so the graphical installer) checks that the computer is
  online before asking anything, and says how to connect if not. Before, an
  install without a network erased the disk and then waited forever at
  "Setting the clock". Setting the clock now gives up after a minute.
- `bunny wifi` asks "Show the password as you type?" (Enter keeps it hidden),
  and when a connection fails after typing a password, it offers to type it
  again with it showing.
- The Guide's "What to do first" explains where programs come from before
  adding any: Gentoo's tree, other repositories like GURU, testing versions,
  which ones bunny asks about, and the lines to write for the rest.
- The Guide's "Add a desktop" commands now name foot by its right package,
  `gui-terms/foot` (they said `gui-apps/foot`, which doesn't exist).
- The live USB has vim as well as nano.
- `bunny update` updates Portage on its own first when a new version of it is
  available, like Gentoo asks ("An update to Portage is available"), then
  plans the rest of the update with the new version. `bunny explain`
  understands that notice too.
- The live USB images have clearer names: a preview is named after the day
  it was built (`bunny-linux-preview-2026-12-12-x86_64.iso`) and a release
  after Bunny Linux's version (`bunny-linux-0.1-alpha-x86_64.iso`), and the
  live system's `/etc/os-release` says the same.
- Config files with new versions waiting (what `dispatch-conf` is for) are
  sorted out after a switch: bunny keeps its own files, takes new versions of
  files you never changed, and asks about the ones you did (keep yours, use
  the new one, or see both). It also understands emerge's "config file …
  needs updating" for a single file.
- The installer's last screen keeps Restart on the screen with the details
  open: the steps fold into one line ("All 15 steps done", or where it
  stopped).
- `[build] features`: Portage's `FEATURES` can now live in bunny.toml. It's the
  whole list, like make.conf's line, so `bunny plan` warns in capitals when
  the new list leaves out `getbinpkg` and prebuilt packages would stop. `bunny
  import` reads it from make.conf, leaving out the line `bunny install` writes.
- "Then run … again" names the command that ran (`bunny add app-text/tree`,
  `bunny update`), not always `bunny switch`.
- `[files]` in bunny.toml: system files you keep next to your config (in
  `/etc` or `/usr/local`), copied into place on every computer, shown in the
  plan and `bunny diff`, backed up and undone with the switch. The Guide's
  NetworkManager page uses it to turn off Wi-Fi power saving.
- `[hardware] video_cards` now brings video decoding on the graphics card
  (VA-API: Intel's driver, `vaapi` on FFmpeg, Mesa and Qt's multimedia, and
  `vainfo`), so videos play on the card. `video_decoding = false` leaves it
  out; `bunny import` writes that, since an imported system doesn't have it
  yet.
- `[desktop] dark = true`: apps start dark (Firefox, Signal, Flatpak, GTK and
  libadwaita apps), through the portal's color scheme and GTK's settings.
- `[network] dns_cache = true`: a DNS cache through NetworkManager's own
  dnsmasq, so repeat name lookups stay on the computer.
- Installed systems start without the "Failed to set the system clock" and
  "binfmt-misc module needs to be loaded" warnings.
- The live USB says Bunny Linux in `/etc/os-release` (fastfetch, `cat
  /etc/os-release`), not Gentoo.
- `[build] languages` and `[build] rustflags`: the languages packages install
  translations for (make.conf's `L10N`) and the Rust compiler's options
  (`RUSTFLAGS`) can now live in bunny.toml. `bunny plan` says which packages a
  language change rebuilds, and `bunny import` reads both from make.conf.
- When a switch gives dracut the console's settings, it also rebuilds the
  startup images, so the disk password prompt gets the keyboard layout and
  font right away instead of after the next kernel update.
- dracut can build startup images again on systems with bunny's console
  font. The font moved next to kbd's (`/usr/share/consolefonts/bunny.psfu`,
  set by name), and bunny tells dracut where Gentoo keeps the keyboard layout
  and font (`/etc/dracut.conf.d/bunny-console.conf`), so the disk password
  prompt uses them too. Existing systems get this on their next switch.
- bunny now looks inside the startup image to see whether it has the boot
  menu's undo step, instead of trusting file dates. Dates could be wrong, so
  some systems kept saying "The boot menu's undo entry wasn't updated" after
  every switch even though the image was fine.
- `bunny status`, `bunny diff` and saved versions now mention kernel option
  changes; before, a change to only `[boot] kernel_options` showed as "1
  change not applied yet:" with nothing after it.
- Smaller wording fixes: `bunny import`'s note about languages names only
  what make.conf sets, "packages are checked once downloaded" sits under the
  repositories it's about, and the "run with doas to check it too" notes
  wrap cleanly.
- Clearer wording in several places: "1 package" and "1 line was" instead of
  "1 packages" and "line(s)"; `bunny rollback` says which kernel it puts back
  or removes; after switching to NetworkManager, the tip says `bunny wifi`;
  a package that isn't found suggests searching for its short name;
  `bunny report` says when nothing has ever been recorded; and when `bunny
  add` gives up, it says bunny.toml is back as it was.
- Global USE flags can now go in `bunny.toml`: `use = ["wayland", "-X"]`
  under `[build]` becomes make.conf's `USE` line. `bunny plan` says roughly
  how many installed packages will be rebuilt for it, and which, and that
  those compile on your computer instead of downloading. `bunny import`
  reads make.conf's USE line into `[build]` instead of leaving it out.
- A `bunny rollback` that changes the kernel now restarts into the restored
  system. Before, the rebuilt boot menu pointed at the system being
  replaced, so the restart came back to the old one and the rollback never
  finished.
- When a startup image doesn't have the boot menu's undo step (for example
  one put back from a backup), `bunny plan` now offers to put it back, and
  the next switch rebuilds just that image. Before, the plan said nothing
  and every switch said "The boot menu's undo entry wasn't updated".
- After an undo from the boot menu on an encrypted disk, you can go forward
  again with the right kernel. bunny now keeps the newer kernel's files
  before putting the older ones back, like `bunny rollback` already did.
  Before, they were deleted, so the newer version came back without its
  kernel.
- `[build]` in bunny.toml: `makeopts` (how many compile jobs at once) and
  `cflags` (the compiler's options), kept in bunny's own block at the end of
  /etc/portage/make.conf. Changes show in `bunny plan`, undo puts them back,
  a host file can have its own, and `bunny import` reads the ones you have.
  The first part of "make.conf in bunny.toml"; global USE flags come next.
- `[boot] kernel_options` in bunny.toml: extra kernel start-up options (like
  a laptop's backlight fix), kept in bunny's own block of /etc/default/grub so
  a GRUB update can't drop them. `bunny import` suggests the ones the system
  started with.
- After an undo from the boot menu on an encrypted disk, bunny always
  rebuilds the boot menu. Before, it only did when the kernel had changed
  too, so a menu broken by the undone change stayed broken.
- It also really tries again when it couldn't rebuild the menu. Before, the next try
  saw that the kernel files were already back and stopped there, so the menu
  stayed out of date while `bunny status` kept saying it would try again.
- When installing something needs more USE flags than the first search
  found, bunny asks again with the rest instead of stopping (up to four
  rounds). Adding `www-client/firefox-bin` to a fresh system used to stop
  after the first round.
- On an encrypted disk, the boot menu can no longer lose the password
  question. If a GRUB update dropped the disk-unlock setting from
  /etc/default/grub, `bunny plan` offers to put it back, and bunny never puts
  a new boot menu in place whose main entry can't unlock the disk: it keeps
  the old one and says why. (A laptop stopped before asking for its password
  after a switch.)
- The graphical installer's "Show the details" panel follows the newest
  lines as the install runs (it stayed at the top), and can be scrolled.
- "USB stick" is now "USB drive" everywhere bunny, the installers, the live
  USB and the Guide say it.
- The live USB says "The USB stick was removed" (on the console and as a
  full screen in the graphical installer) when the stick is pulled out,
  instead of quietly failing; during an install it says the install
  stopped.
- The live USB has `lspci` and `lsusb`, and no longer shows hwclock's
  "select() … timed out" line on a quiet start.
- The graphical installer's buttons are a little bolder and deeper in
  colour, easier to read on washed-out laptop screens.
- Turning on ufw no longer cuts off SSH: when `ufw` comes into `services`
  and sshd starts at boot, bunny runs `ufw allow ssh` first. With
  `kde-misc/kdeconnect` in the config, it also opens KDE Connect's ports.
  The plan lists these under "Firewall (ufw), before it's turned on".
  A rule ufw saved but couldn't apply yet (before its service starts) isn't
  reported as a failure.
- `bunny import` is easier to read: packages whose flags emerge wrote
  (`--autounmask-write`) come last under their own heading, Python/Lua
  version pins say they go stale, `LUA_SINGLE_TARGET: -* lua5-4` is
  imported instead of skipped, and make.conf's `L10N`/`LINGUAS` are named
  (they stay in make.conf).
- When emerge stops over "circular dependencies" (packages that need each
  other to be built, like glib → docutils → pillow → harfbuzz → glib on a
  fresh system), bunny offers to install Gentoo's prebuilt copies of them
  first, then asks emerge again. If it's still stuck, it explains the
  circle and what to do.
- New installs no longer say "ERROR: user.you failed to start" at every
  console login: OpenRC's per-user services (which need elogind) are turned
  off. The Guide says how to do the same on an older install.
- Fixed: on a Gentoo install moved to Bunny Linux, the boot menu still said
  "Gentoo" although the plan said it would say "Bunny Linux". bunny now
  sets the menu's name when `/etc/os-release` says Bunny Linux, and the
  plan describes the title change accurately.
- New: `bunny wifi` joins a Wi-Fi network without remembering iwctl or
  nmcli. It lists the networks by signal, asks which one and the password
  (not shown), and connects. On the live USB the welcome now points to it.
  On an installed system it offers to start iwd at boot when the config
  doesn't.
- The text console now draws ⚠ as a warning sign instead of `!` (on the
  live USB, new installs, and existing systems at their next switch). It
  takes the place of the console font's smiley ☺, the one character it's
  least likely to need.
- Undoing the very first switch made by `bunny add` or `bunny remove` now
  puts `bunny.toml` back as it was, instead of leaving the edit in place.
- `bunny add` with a full name (`gui-apps/nwg-displays`) no longer says the
  package doesn't exist when a repository in your config isn't downloaded
  yet: the switch downloads it first and checks the name then. Packages are
  also found when a repository's cache is behind its packages.
- `bunny add howdy` and `bunny add hyprshot` say which repository has them
  (kcning, hyproverlay) and offer to add it.
- `bunny plan` run without doas or sudo now says the admin-rights file
  wasn't checked (only root can read it), like the boot menu, instead of
  leaving it out silently.
- Developer mode no longer sends a report for a plan that only *mentions*
  ✗ or ⚠ (the console-font step lists the marks it draws).
- `bunny report` no longer says "Adding `bunny status` to the report…" a
  second time after you answer "Send it?".
- Clearer plans: `-bin` packages are "ready-made" instead of "compile"; a
  package being removed no longer gets its own USE line; a service whose
  package is installed in the same switch says so instead of a "not
  installed yet" note; and long lines wrap under their text.
- A download that failed because the computer couldn't look up the server
  (DNS) now says so, instead of blaming the connection or the server.
- Clearer wording when emerge needs settings changed: "To install this, these
  settings need to change:", "what you asked for" instead of Portage's
  `@selected`, each line gives its own reason (a USE flag no longer says
  "only a testing version"), and surprising flags say why.
- When emerge skips several updates for now, bunny says so in one line
  instead of a note for each (twelve of them could bury the real problem).
  `bunny explain` with the log it names lists them all.
- "Use the terminal instead" in the graphical installer now leaves a
  terminal you can type in: the installer gives the screen and keyboard back
  when it closes, and the live USB makes sure of it afterwards.
- Fixed: reports sent under `sudo bunny …` or `doas bunny …` said "gh
  isn't signed in", because they used root's GitHub sign-in. They now use
  the sign-in of whoever ran sudo or doas, like `bunny publish`.
- The starter and imported configs mention that sudo-rs (sudo rewritten in
  Rust) is coming as a `privilege` choice once Gentoo marks it stable.
- With `privilege = "doas"` and `persist = true` (the default), doas now
  really remembers your password: bunny turns on doas's `persist` USE flag,
  which Gentoo's prebuilt doas is built without, so doas asked every time.
  sudo kept in `packages` next to doas keeps its `-sendmail` default.
- When NetworkManager is added while iwd, dhcpcd or another network
  service runs, the switch no longer starts it right away: it starts at
  the next restart. Starting it took Wi-Fi away from iwd and cut the SSH
  session running the switch. The plan says so, with the `nmcli` command
  to join Wi-Fi afterwards. New guide page: "Move the network to
  NetworkManager".
- When a switch removes a package, its services stop starting at boot
  too. Before, removing dhcpcd and iwd left them listed as starting at
  boot. The plan says so ("Stops starting at boot (its package is
  removed)"); services you wrote yourself are never touched.
- `bunny diff` lists Bunny Linux's repository under its old address (from
  before the move to bunny-linux on GitHub), as `bunny status` and the
  plan already did. Before, it printed only "Comparing … with this system."
- `bunny check` and the plan warn about USE flags a package doesn't have
  (like Firefox's `lto`, which its ebuild dropped). emerge ignores them
  without a word; bunny lists them under "USE flags that do nothing",
  with the closest real flag when there is one.
- When a package fails to build or install, bunny reads the end of its
  log to say why. emerge's short output only says "Failed to emerge" and
  where the log is, so a failed download used to be explained as nothing
  more than the news line. A download that the server answers with 404
  now says the file is gone (not your connection) and what to do. `bunny
  explain` reads the logs too, on the machine where emerge failed.
- A skipped update ("One or more updates/rebuilds have been skipped") is no
  longer shown as the reason a switch stopped, and bunny no longer suggests
  compiling a package to get it: it's a note that emerge carried on without
  that update. When emerge does stop, its other notes are listed apart,
  under "emerge also mentioned (not why it stopped)".
- The Guide's VM page says which build of bunny to use on real hardware
  (`cargo build --release`, or the CI-built binary), and why a `+crt-static`
  build from a Gentoo machine can stop with "Illegal instruction" elsewhere.
- bunny can accept licences. `[pkg."media-sound/spotify"] license =
  ["Spotify"]` allows one package's licence, and `[system] licenses` (like
  `["@FREE", "@BINARY-REDISTRIBUTABLE"]`, or `["*"]`) sets what every package
  may have. When emerge needs a licence accepted (Spotify, say), bunny lists
  it with the other settings it worked out and asks before adding it;
  `bunny plan` shows licence changes, `bunny import` reads package.license
  and make.conf's ACCEPT_LICENSE, and `bunny explain` explains emerge's
  "license changes" message.
- A package listed with its slot (`net-misc/freerdp:3`) no longer stops a
  switch as "left out" when emerge is installing it.
- When emerge still can't work out a plan after bunny's settings, bunny shows
  the part of its message that says what's wrong (not the list of ignored
  prebuilt packages at the end), and keeps the whole message in
  /var/log/bunny for `bunny explain`.
- When emerge needs settings, bunny now also works out a single flag a
  package needs (like a program that only supports Python 3.13) and "exactly
  one of" choices (like which Lua a program uses).
- `bunny plan` marks flags for a package that isn't installed with "(not
  installed; applies when it is)", so a switch with nothing to build for it
  makes sense.
- Messages from installed packages no longer tell you to enable a service
  bunny just enabled (elogind's "not started from any runlevel" after
  `[desktop]`). They're still in the log.
- The project moved on GitHub: it's now
  [bunny-linux/bunny-linux](https://github.com/bunny-linux/bunny-linux), and
  the overlay is bunny-linux/bunny-overlay. Old GitHub links redirect. The
  Guide moved to https://bunny-linux.github.io/bunny-linux/ (the old address
  doesn't redirect). `bunny switch` updates the bunny overlay's old address
  in repos.conf for you, and shows it in the plan first.
- The Lab workflow can try any branch's bunny on the test machine
  (experiment `bunny`): it builds bunny and runs its read-only commands there.
- `bunny check` catches package names that don't exist and suggests close
  ones (`www-client/firefx` → firefox), instead of saying the config looks good.
- "Did you mean" puts the same name in another category first:
  `bunny add app-misc/tree` suggests app-text/tree.
- `bunny search` suggests close names when nothing matches a word
  (`firefx` → firefox), like `bunny add` does.
- "Did you mean" puts the same name in another category first:
  `bunny add app-misc/tree` suggests app-text/tree.
- `bunny import` now lists the system's package repositories (bunny's own
  and any you added), so `bunny plan` on an imported config no longer offers
  to stop using them.
- bunny's other long messages, errors included, now wrap between words on an
  80-column console too (like developer mode's "Couldn't send a report… the
  GitHub CLI isn't installed", which split `dev-util/github-cli`). Commands to
  copy get a line of their own.
- `bunny status`: the Kernel lines after an undo from the boot menu fit an
  80-column console, and `bunny finish-undo` is on a line of its own.
- The tidied boot menu stays tidy when GRUB is reinstalled (an update, or a
  rebuild after a profile change): it no longer says "Gentoo" again.
- `tools/bunny-vm.sh` remembers each VM's user once `VM_USER` is given (ssh,
  put and stop use it), `put` copies several files and says which it copied,
  and `stop` asks you to power off from the VM window when it can't log in.
- "Did you mean" puts the same name in another category first:
  `bunny add app-misc/tree` suggests app-text/tree.
- After a switch, bunny says how many packages went into or out of bunny.lock
  (`+ 140 packages, - 2`) instead of listing every one; `--verbose` lists
  them, and `bunny update` still shows each new version.
- The unread-news tip shows once per switch, with the latest count, and says
  "1 announcement" (not "1 announcements").
- `bunny status`: "N changes not applied yet" counts the changes it lists
  (it said "2 changes" next to three).
- `bunny import -o /etc/bunny/bunny.toml` works on a system without
  `/etc/bunny` yet (it creates the folder), as `bunny status` suggests.
- `[hardware]` in bunny.toml (or, better, this computer's host file):
  `video_cards = ["intel", "nvidia"]` and `cpu_flags = [...]` set Gentoo's
  VIDEO_CARDS and CPU_FLAGS_X86 for every package. `bunny hardware` suggests
  them for this computer, and `bunny import` reads existing `*/* VIDEO_CARDS:`
  lines into it. New Guide page: "Graphics cards and CPU features".
- `[system] profile = "minimal"` or `"desktop"`: switch between Gentoo's plain
  and desktop profiles from bunny.toml. New installs say `"minimal"`;
  `bunny import` records which one a system uses.
- An install over Wi-Fi comes up online: iwd starts at boot on computers that
  have Wi-Fi (from the host file, so a shared config still works on a
  desktop), and the network you joined on the USB is copied over.
- SSH from kitty works on a fresh install (kitty's terminal type is in the
  base system).
- After turning on `[desktop]`, bunny says to restart once (logging out
  wasn't enough for a desktop to take over the screen and keyboard).
- When emerge crashes (a Python error inside Portage), bunny says so in plain
  words and shows Portage's one-line error, instead of the last 20 lines of
  the trace.
- Slot conflicts are explained one by one, with which version each program
  wants and whether it's prebuilt; a prebuilt package built against an older
  version gets the right advice (update, or `prebuilt = false`).
- When emerge needs settings changed before it can install something (USE
  flags, testing versions), bunny now works them all out in one go, the way
  you would by hand round after round, and asks once: "Add these to
  bunny.toml and continue?" It never flips a flag you set; it gives the
  package that pins it the same flag instead, so a matching prebuilt copy is
  used. This is what makes a desktop installable from a minimal system.
- `[pkg."…"] prebuilt = false`: always compile a package instead of
  downloading Gentoo's prebuilt copy.
- `bunny add` no longer stops with "emerge's plan leaves out …" for a package
  that's already installed (like `sys-apps/dbus` after turning on `[desktop]`).
- `bunny add mangowm` (or another package from a known repository) asks to add
  the repository again when an earlier, stopped `bunny add` had downloaded it
  but never put it in bunny.toml. Before, emerge said there's no such package.
- After the kernel is put back following an undo from the boot menu, `bunny
  status`'s "(it had … from the version you went back from)" now names only
  the kernels that were taken out, not one that stayed.
- `bunny status` run as yourself on an encrypted install (where only root can
  read `/boot`) no longer skips the kernel check without a word: it says the
  kernel wasn't checked and to run it with sudo or doas.
- When the USB stick is the only disk `bunny install` finds, it now says the
  stick is left out on purpose and no other disk was found, and what to
  check: that the disk is fitted and turned on in the firmware (the NVMe/RAID
  storage mode on many laptops), then `lsblk` to look.
  The disk list also calls the stick "the USB stick you started from"
  instead of "in use (mounted at /run/initramfs/live)".
- Long notes after a switch or undo (like "If this change stops the system
  from starting…") now wrap between words on an 80-column console, instead of
  breaking a word in two at the screen's edge.
- The bunny.toml a new install writes has a few commented-out examples (a
  package, a service, a package's USE flags and keywords), each pointing to
  its Guide page. Remove the # to use one.
- The live USB no longer shows dracut's warning about a renamed boot option
  (`rd.overlay` replaces `rd.live.overlay.overlayfs`), or an `insmod …`
  line, when it starts. "Show start-up messages" still shows everything.
- New Guide page, "Finding and using USE flags" (Everyday tasks): how to read a
  package's flags on packages.gentoo.org and the Gentoo wiki, check them with
  emerge or equery, write them in bunny.toml and see what they change, with
  Firefox as the example.
- `bunny status` says "Updates: package list from 18 hours ago" instead of
  "last checked 18 hours ago": it counts from when Gentoo made the list, which
  read oddly on a system installed minutes before.
- A switch that turns on services or the console font no longer shows OpenRC's
  raw lines ("service consolefont added to runlevel boot", "WARNING: you are
  stopping a boot service"). bunny says what it did in a line, and keeps
  OpenRC's output in /var/log/bunny/<time>-services.log. `--verbose` still
  shows it.
- On a preview USB, an install from the graphical installer is now recorded
  and its recording kept in the new system, like an install from the
  terminal ("Keeping the recording of this install"), so `bunny report`
  can send it after restarting.
- A rolling **Preview** pre-release on GitHub with the newest live USB image,
  rebuilt whenever a change on main touches it. The Guide points there until
  the first release.
- After an undo from the boot menu on an encrypted disk (where `/boot` is its
  own partition), bunny now puts `/boot`'s kernel back to the one that version
  used, early in the first start afterwards, and rebuilds the boot menu.
  `bunny status` says what it did. The next switch adds the small
  `bunny-finish-undo` start-up service for this.

- `tools/convert-layout.sh` fixes from the code review: it now stops
  before changing anything if `/boot` isn't its own partition (it used to stop
  partway and could leave the computer unable to start); a `/home` that was
  already a subvolume isn't copied twice or mounted twice; folders that are
  their own filesystem (like a tmpfs `/var/tmp/portage`) are left alone;
  and `--finish` only edits the boot menu on the real system.
- `bunny status --check` exits with code 1 when anything needs a look, so
  scripts and scheduled checks can tell.
- Fixed: the install's recording said it took "0 s". It now says how long
  the install ran.
- `bunny report` says "Adding `bunny status` to the report…" while it
  works that out, instead of seeming to hang, and leaves it out if it takes
  over a minute.
- `bunny remove` asks once instead of twice when it removes exactly what
  the plan showed. It still asks again when emerge wants to remove more
  (like dependencies nothing else uses), and always with `--yes`.
- Existing systems now get the console font that draws ✓ ✗ ⚠ too (before,
  only new installs did): the next `bunny switch` sets it up, shown in the
  plan first, and undo takes it away again. A font you chose yourself is
  left alone.
- Fixed: `bunny plan` (and `check`, `switch`, `diff`) with a copy of
  `bunny.toml` somewhere else left out this computer's host file, so GRUB,
  the kernel and the rest showed as "would be removed". A copy with no
  `hosts/` folder next to it now uses this computer's file from
  `/etc/bunny/hosts/`, and says so.
- The boot menu's "Earlier versions" and `bunny generations` say what each
  version was before in words: "before removing tree" or "before adding
  tmux and cronie" instead of "before − tree" or "before a switch: + tmux".
- `bunny install` is quieter: each step is its heading and one "✓ Done"
  line, instead of what wipefs, mkfs, btrfs and cryptsetup print. Their
  output goes to `/var/log/bunny/<time>-install.log` (copied into the new
  system); a failing tool shows its last lines. `--verbose` shows it all.

- Fixed: the first switch on a new install rebuilt curl, gettext, iputils,
  libb2 and portage-utils. Gentoo's base system is built with a few
  features off; the install now swaps those packages for Gentoo's prebuilt
  ones with the usual settings, so the first switch rebuilds nothing.

- The live USB starts quietly: OpenRC's "Starting … [ ok ]" lines only show
  with the boot menu's "show start-up messages" entry. Errors still show.

- The live USB image is about 850 MB instead of about 1.45 GB, so a 1 GB
  USB stick is enough. It no longer carries a compiler, Portage, Python or
  firmware for phone chips, cameras and sound; network and graphics drivers
  and firmware all stay, and installing works the same.
- Test VMs: each named VM (`VM=…`) now has its own SSH port (2223, 2224, …,
  kept in its folder and shown when it starts), so two can run at once. The
  main VM stays on 2222. `tools/bunny-vm.sh port` prints it.

- `bunny status`, `bunny generations`, `bunny rollback` and `bunny clean`
  now show times in your own time zone (like "Nov 18, 7:03 PM"), the same
  as the boot menu, instead of UTC.
- A first graphical installer (`bunny-installer`): one question per screen
  on black, over `bunny install`, which still checks every answer and does
  the work. Try it in a window with `bunny-installer --demo`.
- The graphical installer: a short explanation of zram vs. a swap file vs.
  hibernate on the setup screen; a ✓ when the two passwords you typed match;
  confirming the erase is now a button and a popup ("Erase and install?"),
  not typing the disk's name; and a spinner so a running step doesn't look
  frozen.
- `bunny install` can take every answer as an option (`--recommended`,
  `--user`, `--hostname`, `--timezone`, `--keymap`, `--password-stdin`,
  `--yes`) and list the disks as JSON (`--list-disks`).
- `bunny install` asks "Use the recommended setup?": Enter gives an encrypted
  disk with compressed swap in memory (zram, like Fedora); `n` asks about
  encryption and swap one at a time (zram, a swap file too, hibernate, or
  none). The summary shows the options that repeat your choices on another
  computer. New systems get zram swap by default (`--no-zram` turns it off).
- When emerge refuses a switch because a package is a testing version, is
  masked, or needs other USE flags, bunny now explains it from Portage's own
  answer (through bunny's Portage helper), including which packages pulled
  it in. Other problems are still read from emerge's message.
- New installs say Bunny Linux instead of Gentoo (in `/etc/os-release`, so
  in fastfetch too, with a placeholder logo): the starter config adds
  `sys-apps/bunny-release` from Bunny Linux's own repository, `"bunny"`,
  which bunny now knows by name.
- Fixed: pressing Ctrl+C at doas's password question now gets the same
  "nothing was changed" message as sudo.
- The boot menu is tidier: no Gentoo theme, the main entry is "Bunny Linux"
  (not "Bunny Linux GNU/Linux") with "Advanced options" under it, and the
  "(EFI BootNext)" entries are gone. New installs get it straight away;
  existing systems with the boot-menu undo entry get it on the next switch,
  shown in `bunny plan` first and undone by undo.
- Fixed: `git log` in `/etc/bunny` as your own user said "detected dubious
  ownership". `bunny install` and `bunny publish` now add `/etc/bunny` to
  git's `safe.directory` in `/etc/gitconfig`, once.
- `bunny install` no longer refuses a password under 8 characters. It says
  it's easy to guess and suggests a longer one, then lets you keep it (type
  it again) or choose another (press Enter).
- `bunny install --dry-run` no longer asks for a password: a dry run
  encrypts nothing and makes no account.
- Fixed: `bunny plan` without sudo said the boot menu's undo entry couldn't
  be set up, when it just couldn't read `/boot`. It now says the boot menu
  wasn't checked and to run `sudo bunny plan` to include it.
- Developer mode's `"auto"` no longer sends a report when you mistype a
  package name, make a config mistake, or don't give sudo your password
  (Ctrl+C at its question). These now end with exit code 4 ("stopped
  because of what was typed; nothing was changed") instead of 1.

- A package you add that emerge can't install (for example one with only a
  testing version) is now explained, instead of emerge quietly leaving it out
  and bunny saying the system matches your config.
- Fixed: with a user name like `bunny`, `bunny report` swapped the word
  everywhere, turning `bunny update` into `you update`. Names that are also
  bunny's own words are now only swapped where they're used as names.
- Fixed: a switch that stopped while setting up a repository (before
  changing anything) left its snapshot behind as a generation that changed
  nothing. It's deleted now, like a cancelled switch's.
- The reminder to only add repositories you trust is now marked `·`
  instead of ⚠, so with developer mode's `report = "auto"` a switch that
  adds a repository and works isn't sent as a problem.
- Downloading a new repository shows one line ("✓ Downloaded guru · 17.5
  MB") instead of the download tool's whole output, which is kept in
  `/var/log/bunny/` (`--verbose` still shows it all).
- A package installed again at the same version now says why in the list
  before a switch: "(rebuild: USE +adns)" for a USE flag change, or
  "(rebuild: libunistring changed)" when a library it uses changed.
- Undo (`bunny rollback` and the boot menu) now puts this computer's host
  file, `hosts/<computer name>.toml`, back too, not only `bunny.toml` and
  `bunny.lock`.

- Fixed: when sudo or doas doesn't give bunny admin rights (no password, a
  wrong one, or Ctrl+C at the question), bunny now says that nothing was
  changed and what to do, instead of stopping with only sudo's own line.
- New: a `[desktop]` section. `wayland = true` sets up what a Wayland
  desktop like Mango or Sway needs (elogind logins and seats, D-Bus), so
  "XDG_RUNTIME_DIR must be set" and "No backend was able to open a seat"
  don't happen. `bunny plan` and `bunny diff` mark these "(from [desktop])",
  and your own `[pkg]` settings still win.
- The `elogind` service is now added to the `boot` runlevel, as Gentoo
  recommends (other services still go in `default`).
- Removing unused packages now asks Portage itself what can go (through
  bunny's Portage helper) instead of reading emerge's screen text, says
  when a package goes only because another one in the list does, and
  removes exactly the packages it showed. Reading emerge's text is still
  the fallback.
- The boot menu's undo entry moved up, right under Bunny Linux's own entries
  (it was at the bottom, under every firmware entry), and says what it
  undoes and when, in your time zone. New: "Earlier versions" in the boot
  menu, with the newest 10 saved versions, what came after each, and "Go
  back to this version".
- Fixed: `bunny install` now really sets your time zone (`date` showed `-00`
  before), lists the services the base system starts (`local`, `netmount`)
  so `bunny status` doesn't warn right after installing, and marks Gentoo's
  older announcements as read.
- Guide: the git steps in "What to do first" work as written (branch
  `main`, a name for root's commits, signing root in to GitHub), and
  "Helping test" signs in to GitHub before turning on developer mode.
- `bunny install` makes `/etc/bunny` a git repository, with a first commit
  "As installed", so your config has a history from the start (the `/home`
  disk's key is kept out of it).
- New: `bunny publish` sends `/etc/bunny` to a private GitHub repository
  with your own GitHub sign-in (no need to sign root in), and sends new
  changes each time you run it again. The Guide's git steps are now just
  this command.
- Live USB: the welcome no longer says "Not online yet" while the network is
  still starting. It waits up to about 15 seconds ("Checking the
  connection…"), checks the internet and names (DNS) separately, so
  "online, but names don't work" has its own message, and `welcome` checks
  again.
- Live USB: "Welcome to your new account!" no longer appears above the
  welcome each time it starts.
- `bunny install --dry-run` now shows each step in plain words (its name
  and what it does) instead of a wall of commands. `--dry-run --verbose`
  shows every command and file, as before.
- The live USB and newly installed systems use a console font that can draw
  ✓ and ✗ (they showed as `v` and `x`); ⚠ shows as `!`.
- `tools/bunny-vm.sh`: each VM remembers its own SSH key, so a new VM no
  longer trips "REMOTE HOST IDENTIFICATION HAS CHANGED". New `forget-key`
  for after a reinstall, and `VM_USER` for a VM whose user isn't `you`.
- New: `repositories` in `bunny.toml` for package repositories besides
  Gentoo's own (like GURU). bunny looks them up in Gentoo's list, sets them
  up and downloads them before installing, so a package from one installs in
  the same switch.
- New: `keywords` under `[pkg]` allows testing versions (`["~amd64"]`).
  emerge's "only available as a testing version" is now explained with the
  lines to add.
- `bunny add` knows where a few packages that aren't in Gentoo's own tree
  went (Mango, Hyprland), and offers to add their repository and testing
  versions.
- New: `bunny install` puts Bunny Linux on a computer from a live USB. It
  lists the disks (leaving out ones in use), shows exactly what will be
  erased, asks you to type the disk's name, and installs a minimal encrypted
  system with the Bunny Linux layout. Options for no encryption, a swapfile,
  hibernation, a second disk for `/home`, and SSH; `--dry-run` shows every
  step without changing anything.
- `bunny install` asks for your time zone and keyboard layout, writes a
  starter `bunny.toml` for the new system, and applies it before you restart,
  so the system starts matching its config (with the boot menu's Undo entry
  on). `--config` installs from your own config (a file, or a git repository
  like `github:you/my-system`), checked before anything is erased; `--edit`
  lets you change it first.
- `bunny install --mounted <folder>` installs onto partitions you made and
  mounted yourself, without erasing anything. It explains what limits your
  layout (like no undo on ext4) and can make the standard btrfs subvolumes
  on an empty filesystem.
- New: the Bunny Linux live USB image. `tools/build-iso.sh` builds it; it
  starts to a terminal with a welcome that explains `bunny install`, links
  the Guide and says how to get online.
- Guide: a new "Install Bunny Linux" chapter (the USB, `bunny install` step
  by step, first start), "What to do first" (git, a desktop) and "Helping
  test" (developer mode).
- New: host files. `hosts/<computer name>.toml` next to `bunny.toml` adds
  packages, services and USE flags for one computer only, so the main config
  works everywhere. `bunny install` writes one with what the computer needs
  to start and a record of its disk.
- Safety fixes from the code review:
  - Only one bunny command changes the system at a time, and none while a
    rollback waits for a restart (their changes would have been lost).
  - A `bunny update` that stops partway keeps what finished and records it
    in `bunny.lock`, instead of setting things up for a downgrade. The Ctrl+C
    message now says to run `bunny update` again.
  - Rolling back makes the restored copy first, then swaps with two renames,
    checks that putting things back worked, and holds off Ctrl+C meanwhile.
  - `switch` and `update` work when `EMERGE_DEFAULT_OPTS` has `--ask`.
  - `add` and `remove` put the config back when something fails before the
    system was touched.
  - Undo no longer writes through a config that's a link into `/home`.
  - With doas, your own rules in `/etc/doas.conf` are kept after bunny's.
  - The guide says to push a config repository in `/etc/bunny` to a remote,
    since undo takes `/etc/bunny` back too.
- Undo now puts the kernel back on systems where `/boot` is its own partition
  (usually encrypted ones). Each generation keeps a copy of its kernel on
  `/boot`, shared when nothing changed; `bunny rollback` restores it and says
  which kernel you'll get, and the boot menu's undo entry starts it.
  `bunny status` warns if `/boot` has a kernel the system has no drivers for.
- `tools/bunny-vm.sh stop` shuts the test VM down from your desktop.
- `bunny --help` described `report` with `import`'s words; each now has its own.
- `tools/convert-layout.sh` moves an existing Gentoo on btrfs (with `/` at the
  top of the volume) to the Bunny Linux layout, so undo works. Plan first,
  nothing deleted, and a boot menu entry back to the old system.

- Ctrl+C is safe everywhere. At a question it counts as "no" and the config
  is put back; during an install, bunny says how far it got and how to undo
  (`bunny rollback`) or finish (`bunny switch`) it. Before, it stopped with
  no explanation, and could leave a package in `bunny.toml` that was never
  installed.
- BunnyOS is now called **Bunny Linux**. The boot menu entry reads
  "Bunny Linux: undo the last change". The `bunny` command is unchanged.

- The install progress line keeps moving: a spinner, how long the current
  package has taken, a percentage when the build reports one, and otherwise
  how long it took last time. It never wraps in a narrow terminal.
- The install list shows what you asked for first, then "And N packages it
  needs", folded after 15, so it stays readable in a narrow terminal.
- Before a big compile, bunny says when a prebuilt version exists
  (`www-client/firefox-bin` for `www-client/firefox`).
- Developer mode (`[dev] report`): bunny records every command as it looked
  in the terminal, and `bunny report` sends the recordings to a private
  GitHub repository as an issue, with personal details swapped out. With
  `report = "auto"`, problems are sent by themselves.

- bunny installs with emerge from the Bunny Linux overlay (`app-admin/bunny-bin`
- A switch with nothing else to do records packages installed outside bunny
  in `bunny.lock`, and `bunny status` says so instead of suggesting a fix
  that didn't apply.
- Preview USBs (the test builds, not releases) record `bunny install`, and
  copy the recording into the new system, so `bunny report` can send it
  after the first start. The welcome says so; nothing is sent from the USB.
- The live USB's clock is set to UTC properly, so `date` there says `UTC`
  instead of `-00`.

## [0.1.0] - 2026-11-17

The first release: version 1 of bunny.

### Reading a system
- `bunny import` writes a `bunny.toml` from the system as it is (world set,
  services, USE flags).
- `bunny check` finds mistakes in the config and says how to fix each.
- `bunny plan` shows what a switch would change, including packages that
  don't exist and differences from the lock.
- `bunny status`: one screen saying whether everything is in order.
- `bunny diff`: config and system side by side, with both ways to fix each
  difference.
- `bunny status` says whether any Gentoo security advisories affect the
  system (needs gentoolkit's `glsa-check`).

### Changing a system
- `bunny switch` makes the system match the config: packages, USE flags,
  services. It takes over `package.use` (nothing is lost; old files are
  backed up).
- `bunny search`, `bunny add` and `bunny remove` (comments in the config are
  kept).
- `bunny update` syncs, updates and records the new versions.
- Quieter emerge: a short install list first, one progress line, the full
  output saved to `/var/log/bunny/`, and package messages summarised. The
  news tip only comes back when the number of unread items changes, and
  emerge's "remove unused packages" reminder isn't repeated.
- `[security]`: sudo (the default) or doas, checked before it's put in place,
  and built so it can't lock you out.

- Install plans come straight from Portage (a small helper script that
  returns JSON) instead of reading emerge's printed text, so they don't break
  when emerge changes its wording. emerge's text is still the fallback.

### The same system everywhere
- `bunny.lock` records every installed version; switches keep to it with
  version pins, and only `bunny update` moves it.

### Undo
- A generation (btrfs snapshot) before every change; `bunny rollback`,
  `bunny rollback list` and `bunny clean`.
- `[boot] undo_entry`: an "undo the last change" entry in the boot menu, for
  when a change stops the system from starting.
- Undoing a change (from bunny or the boot menu) puts `bunny.toml` and
  `bunny.lock` back too, so config and system match right away.
- After an undo, the boot menu's undo entry is removed until the next change,
  so picking it again can't take you further back; picking it twice does
  nothing.

### Errors in plain English
- `bunny explain`, and automatic explanations when emerge stops: USE changes,
  testing and live versions, masks, slot conflicts, blockers, download
  failures, typos, and flag rules emerge can't satisfy.

### Docs and checks
- The Bunny Linux Guide, at https://bunnyos-dev.github.io/bunnyos/.
- Tests on every pull request.
