# Bunny Linux Design

> Status: draft, November 2026. This is the source of truth for what Bunny Linux is
> and what gets built in which order. Change it when a decision changes.

## The name

**Bunny Linux** (decided November 2026; it was called BunnyOS before). It
says what it is, and "BunnyOS" was already used by an unrelated AI and
crypto-token site that ranks first in search results, plus several hobby
projects. The command stays `bunny` and the shell is **Bunny Desktop**.

On GitHub the project moved from `bunnyos-dev/bunnyos` to
`bunny-linux/bunny-linux` (the organisation and the main repository were
renamed; `bunny-overlay` and `bunny-reports` kept their names). GitHub
redirects old repository and git links, so existing installs keep syncing;
`bunny switch` also rewrites the bunny overlay's old sync address in
`repos.conf` to the new one. The Guide moved to
<https://bunnylinux.org/guide/> and its old address does not
redirect.

## The idea

Bunny Linux is a Linux distribution built **on top of Gentoo**, not from scratch.
It keeps what makes Gentoo great (OpenRC, USE flags, compiling for your own
hardware) and adds what Gentoo is missing:

- **NixOS-style reproducibility**: one config file describes the whole machine.
- **A polished experience**: a quiet boot, a fast installer, plain-English errors.

The guiding rule comes from Steve Jobs: start with the experience the user
has, and work backwards to the technology.

## Principles

1. **Experience first.** If something is confusing, slow or ugly for the user,
   that's a bug, even if it's technically correct.
2. **One file is the truth.** `bunny.toml` describes the system. Everything
   bunny does can be reproduced from it on another machine.
3. **Nothing changes silently.** Every change is previewed, recorded in the
   config, and can be rolled back.
4. **Safe by default.** bunny runs as root. Destructive actions always show a
   preview first. The disk your system is on is never repartitioned
   outside of install. A second drive can be set up for backups (planned;
   the maintainer, December 23): a blank one after a preview and a yes, one
   with files on it only if you choose to erase it and type its name. The
   planned drive tool, `bunny disk`, follows the same rules.
5. **Defaults are supported, options are experimental.** Every option
   multiplies the testing work. An option is only "supported" once it's tested.
6. **Explain, don't dump.** Never show raw tool output when a sentence and a
   suggested fix would do.
7. **Don't depend on others for the core.** Things outside our control (game
   anti-cheat trust, Microsoft-signed shim, third-party bootloaders) stay
   optional.
8. **Gentoo stays Gentoo** (the maintainer, December 15, 2026). Bunny's
   default is one tested path, never the only path. Any choice Gentoo
   allows stays possible on Bunny, even before bunny supports it: bunny
   then steps aside and says so, instead of refusing or undoing it. The
   only hard requirement is btrfs for the system disk (undo needs it).
9. **bunny catches, the Guide teaches** (the maintainer, December 15,
   2026). If a mistake could lock you out or lose your data, bunny catches
   it (a safety net: a check, a test, a recovery key). Everything else,
   the Guide teaches, plainly and completely: technical is fine, assuming
   is not. A new bunny command has to earn its place; often a clear Guide
   page with the real Gentoo command is the better answer. The Guide never
   assumes you understand: pages are written for jobs, not tools, layered
   (what it is, the block to paste, the why), and say what doesn't work
   yet (the page rules in CLAUDE.md, December 15).

## Architecture overview

```
bunny.toml  (what you want)
    │
    ▼
bunny plan  ──►  bunny.lock  (exactly what you get: tree commit, versions,
    │                          USE flags, binary hashes)
    ▼
build / download  (your builder → Gentoo binhost → compile locally)
    │
    ▼
bunny switch  ──►  new generation (btrfs snapshot), GRUB entry for rollback
```

- **Base:** Gentoo, Portage, the `::gentoo` tree, plus a `::bunny` overlay.
- **Language:** bunny, the installer and future tools are written in **Rust**.
  bunny talks to Portage through a small Python helper that returns JSON,
  instead of scraping emerge's text output. (Version 1 reads emerge's text
  as a shortcut; the helper is the next item after version 1, with text
  reading kept as a fallback.) **Part 1:** `helper/bunny-portage.py`,
  embedded in bunny and run as `python3 -c`, answers `plan` with the install
  list as JSON, using `_emerge`'s `parse_opts` (with EMERGE_DEFAULT_OPTS),
  `backtrack_depgraph` and the vartree, and FEATURES=getbinpkg handled like
  emerge does. For a rebuild it also says why (USE flags that changed, and
  libraries whose sub-slot changes in the plan); emerge's text gives the
  same from `--verbose`'s marked USE flags and its `r` flag. The quiet install uses it first and falls back to emerge's
  text (which also explains refusals). The weekly canary checks the helper
  agrees with emerge. **Part 3 (error explanations, one kind at a time):**
  when there's no plan, `plan` also lists `problems` from the depgraph's
  own records: `keywords` (`_needed_unstable_keywords`; `~ARCH` if the
  version has that testing keyword, else `**`), `use`
  (`_needed_use_config_changes`, flag → on/off), and `masked`
  (`_needed_p_mask_changes`, and `_unsatisfied_deps_for_display` entries
  where every matching version has a reason from
  `portage.getmaskingstatus`, with `getmaskingreason`'s comment), each with
  the chain of packages that pulled it in. The helper exits 0 for this
  answer. bunny still runs `emerge --pretend` (for the log, and for kinds
  the helper doesn't report yet: slot conflicts, blockers, missing
  packages, fetch failures), then explains each kind the helper reported
  from its data, and the rest from the text. Exception: when emerge's text
  says its USE suggestion breaks a package's REQUIRED_USE rules, the
  text's explanation is kept (the helper doesn't report those rules yet).
  Data and text use the same wording. These depgraph fields are internal
  to Portage, so each is read defensively and an empty list means "use the
  text".
- **Init:** OpenRC. systemd may be added later (see "Init systems").

## The `bunny` tool

### Config and layers

`bunny.toml` is TOML. Layers stack, each overriding the one below:

```
Bunny Linux Baseline   tested defaults, fully prebuilt
  └ your layer     personal tweaks (USE, CFLAGS, extra packages)
     └ host layer  per-machine (hosts/desktop.toml, hosts/laptop.toml)
```

**Current behaviour (host layer):** `hosts/<host name>.toml` next to the
config (host name from `/etc/conf.d/hostname`, then `/etc/hostname`, then the
kernel's) adds `packages`, `services` and `[pkg]` entries (its `[pkg]` wins),
plus a `[machine]` record from `bunny install` that's read but never acted on
(the future `[disk]` section builds on it). `bunny add`/`remove` edit only the
main file. A config with no `hosts/` folder next to it (a copy elsewhere,
for `bunny plan ~/test/bunny.toml`) borrows this computer's file from
`/etc/bunny/hosts/`, and the "looks good" line says so. Chosen over leaving
it out because leaving it out makes GRUB and the kernel look unwanted, and
a switch from the copy would remove them; borrowing can only keep more.
A copy with its own `hosts/` folder but no file for this computer uses
none, and bunny says this computer's file isn't included. Rollback restores the main config, its lock and this computer's
host file. The Baseline layer is still planned.

Modules expand one line into packages + services + config files, for example
`[desktop] wm = "hyprland"` or `[security] encryption = true`.

### Lockfile

- `bunny.lock` is generated, never hand-edited.
- It records: the `::gentoo` commit, overlay commits, and for every package the
  version, USE flags and binary hash.
- `bunny update` is the only command that changes the lock.
- `bunny switch` installs exactly what the lock says, so dependency solving
  only happens during `bunny update`. This is also the main speed win over
  plain emerge.

**Current behaviour (part 1):** `bunny lock` writes `bunny.lock` next to
the config (`bunny.toml` → `bunny.lock`) with each repository's snapshot (git
commit, or the sync timestamp from `metadata/timestamp.chk`) and the exact
installed version of every package from `/var/db/pkg` (keyed `cat/name`, or
`cat/name:slot` when several slots are installed). `bunny plan` shows any
difference between the system and the lock.

**USE flags in the lock** (December 31, 2026; first step of "the lockfile as
an integrity boundary", roadmap 4f.1): a `[use]` table notes, for every
package that has flags, the ones that are on: Portage's `USE` file cut down to
the package's own `IUSE`, so profile and package defaults are in it too.

- **A record, not a pin.** `bunny.toml`, the host file and the profile decide
  the flags; holding them in the lock as well would give one flag two owners.
  `bunny switch` never puts a flag back to the lock's.
- **Compared only at the same version.** A moved version is already shown, and
  often has other flags anyway. `bunny diff` lists every package and exits 1
  (two such computers aren't the same); `bunny plan` shows five; `bunny
  status` keeps its ✓, because the versions are right, and adds a line.
- **A switch with nothing else to do notes changed flags and says so.** It
  writes only the flags, and only for packages at the locked version: another
  version or a moved package tree is never accepted along the way.
- **An older lock** has no `[use]`. That isn't a difference; `bunny diff` says
  the flags weren't compared, and the next switch adds them. An older bunny
  ignores the table, and leaves it out when it writes the lock.
- **Not in it yet: compiled here, or downloaded ready-made.** Portage's
  `BINPKGMD5` looks like the answer but isn't: with `FEATURES=buildpkg` a
  package compiled here gets it too (read in Portage 3.0.84's
  `EbuildBuild.py`). It's also an MD5, not the SHA512 that 4f.1 asks for.

**Part 2:** `bunny switch` pins every locked package with a Portage mask
(`/etc/portage/package.mask/zz-bunny-lock`, one `>cat/pkg-<locked version>`
line each), so a switch never moves past the locked versions, and a package
that drifted newer is put back. After the switch it rewrites the lock from the
system (creating it if there was none) and shows what changed.
`bunny update` is the only way forward: it runs `emerge --sync`, removes the
pins, takes a snapshot, runs the full world update, then writes the new lock
and pins. If the update fails, the old pins are put back.

**When the lock holds back what a switch needs** (December 17, 2026, after
the G16's Firefox picked LLVM 23 while the lock held lld at 22): emerge's
"all ebuilds … have been masked" with bunny's pin file named is recognised
(`lock_hold`), before the resolver runs, and the switch asks: keep the slot
you have (the needing package's `*_slot_*` / `*_single_target_*` flag for
it, written to its `[pkg]` like the resolver's settings), let the package
in for this switch only (pinned to the installed slot only, or not pinned
when the newer version is in the same slot), or stop. Pins stay "nothing
newer" across every slot otherwise: pinning per slot would let `--deep`
pull new slots (Rust, LLVM) into an ordinary switch. With `--yes` it stops
and prints the `[pkg]` lines.

**All of them, then one question** (January 1, 2027, fix 54; the G16's
Firefox needed nspr, nss and libaom, and got a round for each). emerge names
only the first package it can't have, so `apply/held.rs` lifts the pins of
what's found so far, asks again with `--pretend`, and puts the pins back
before the question. It edits the real pin file for that moment, because
emerge reads it from there; Ctrl+C is held until it's back, and after a power
cut the next switch writes the pins from the lock anyway. The resolver's
message lists everything at once ("The following mask changes are
necessary"), so `lock_hold::find` reads that too. A yes to letting them in
goes on without showing the plan again, only while the plan is word for word
the one you agreed to. Letting in doesn't count towards the limit on tries:
each round lets in something new, so it ends.

**`bunny update` keeps going** (decided December 13, 2026; NixOS users'
top complaint is one broken package stopping an update). Only `bunny
update` passes `--keep-going=y` to emerge; `switch`, `add` and `remove`
install what you asked for and stop at the first failure. When emerge
fails but installed something and printed its "failed to build, install,
or execute postinst" list, the update goes on with the rest of the switch
(services, boot menu, the lock from what's installed) and says which were
held back and why (`keep_going`: the failed step from emerge's `ERROR: …
failed (<phase> phase)` line, or "needs <atom>" from its "dropped because
it requires" line). Exit status 0. Nothing installed, or no list: a failed
update, as before.

**Sync at most once a day.** Gentoo's mirrors ask for at most one sync a day
and can ban a computer for a while. `bunny update` skips `emerge --sync`
when the last sync was less than 24 hours ago (`sync::ONCE_A_DAY`), says
"The package tree was synced at 2:52 PM, so bunny uses that." (local time
via `rollback`'s time helpers; the date too when it was another day) and
points to `bunny update --sync`, which syncs anyway. 24 hours because it is
the mirrors' own rule and Gentoo makes its snapshots daily, so an earlier
sync rarely brings anything; a shorter limit would allow several syncs a
day. "Last sync" is the newest of the tree files a sync touches (the same
ones `bunny status` reads: `metadata/timestamp.chk`, `.git/FETCH_HEAD`,
`.git/HEAD`) and `/var/lib/bunny/last-sync`, which bunny touches after
each successful sync. The tree files alone aren't enough: rsync and
emerge-webrsync keep the mirror's time on `timestamp.chk` (up to a day old
for webrsync), and a sync that finds nothing new changes no file, so only
bunny's own note says when this computer really contacted the mirror. The
tree files still count, so a sync by the installer or a hand-run
`emerge --sync` is respected. A time more than 10 minutes in the future
(wrong clock) isn't trusted: bunny syncs. The skip covers the whole
`emerge --sync` step, overlays included (GURU and the bunny overlay are git
and not under the mirrors' rule, but syncing them separately would add a
second path for little gain; `--sync` gets a new bunny release the same
day). `bunny status` keeps showing the package list's age, not this. Limit: a locked
version that Gentoo has since removed from its tree can't be reinstalled on a
new machine; `bunny update` moves past it.

**Reproducibility is "same recipe", not bit-for-bit.** Same lock means same
versions, flags and settings. Locally compiled binaries can still differ
(timestamps, CPU flags). This is a deliberate difference from NixOS.

### Builds and binaries

```toml
[build]
mode = "hybrid"        # "cache" | "local" | "hybrid"
sources = ["http://desktop.tailnet:8080", "gentoo"]
fallback = "local"
isolated = false       # compile inside a clean container
```

(Planned, except `makeopts` and `cflags`: see "Compiling" below.)

- Binaries are looked up by a hash of their recipe (ebuild, USE, CFLAGS, deps).
  Changing a flag changes the hash, so that package is built locally while
  everything else still downloads.
- `bunny serve` shares one machine's builds with others (e.g. over Tailscale).
- Each host declares its CPU so a builder can compile for another machine's
  CPU, not just its own.

### Generations and rollback

- Every `bunny switch` creates a generation: a btrfs snapshot of `/`, labelled
  with the lock hash.
- GRUB shows a "Previous versions" submenu.
- `/home`, logs, caches and build scratch space live on separate subvolumes and
  are never rolled back.

### Rollback (current behaviour)

- `bunny generations` lists the snapshots in `/.snapshots/bunny-*`.
- **Times are local:** everything bunny shows a person (`status`,
  `generations`, `rollback`, `clean`, the boot menu) says when in this
  computer's time zone, like `Nov 18, 7:03 PM` (the year added when it
  isn't this year), from one function, `rollback::local_time`. Snapshot
  and backup names stay UTC (they sort and don't jump when the clock
  changes). Report headers stay UTC too, marked as such: they're read on
  GitHub, often from another time zone, next to other reports.
- `bunny rollback [name]` (default: the latest switch) mounts the btrfs top
  level, snapshots the current `@` as `bunny-<time>-before-rollback` (so the
  rollback can be undone), makes a writable copy of the chosen snapshot as
  `@restoring-<time>`, swaps it with `@` in one step (`mv --exchange`,
  `renameat2(RENAME_EXCHANGE)`, coreutils 9.5+), then renames the old one to
  `@replaced-<time>`, and runs `btrfs filesystem sync` before saying
  "restart". It takes effect on reboot. **There's never a moment with no
  `@`** (fix 28, December 21, from a review of `rollback.rs`). With an older
  `mv` it falls back to the two renames (`@` aside, copy in); if restoring
  fails then, the current system is moved back unchanged, and a power cut
  between the two is mended by the startup image's step at the next start
  (`bunny_mend` in `boot/bunny-rollback.sh`: no `@` → the newest
  `@replaced-*` goes back to `@`; only on a start whose kernel line has
  `rootflags=subvol=@`, so a system that lives elsewhere isn't warned about
  at every start). Putting the old system back, not finishing
  the rollback, is on purpose: at that point no notes, config or boot menu
  had changed yet, so the old system is the one that matches them.
- `/boot` lives inside `@`, so the kernel rolls back together with the system.
- **When `/boot` is its own filesystem** (encrypted installs, where it's the
  EFI partition): right after each generation's snapshot, bunny copies
  `/boot`'s kernel files into `/boot/bunny/files/` (identical files stored
  once; a rebuilt one with the same name becomes `<name>~2`) and lists the
  generation's set in `/boot/bunny/generations/<gen>`. Skipped with a note if
  it wouldn't leave 64 MB free. `bunny rollback` saves the current set first
  (refusing to change anything if it can't), then after the swap makes
  `/boot`'s kernel files exactly that generation's set (copy in, then remove)
  and runs `grub-mkconfig`. The undo entry boots the copies from `/boot`
  (`search --fs-uuid` on that partition). The boot-time undo can't touch
  `/boot`, so it writes the generation's name to `/var/lib/bunny/boot-undo`
  in the restored `@`. The `bunny-finish-undo` OpenRC service (boot
  runlevel, `need localmount`; installed with the dracut module, through
  `InitSystem::add_boot_service`) runs `bunny finish-undo` when that note
  exists: only if `bunny-state.toml` still says the last action was a
  rollback to that generation (otherwise the note is stale and dropped), it
  first saves `/boot`'s kernel files for the version that was undone
  (`bunny-<at>-before-rollback`, `at` from the state file), so it can be gone
  forward to again. That happens only on the first try: later, `/boot` may
  already have the older files. If it can't be done (no room), the undo still
  finishes, because the running system needs its own kernel, and `bunny
  status` says the newer files weren't kept (`bunny rollback` refuses
  instead: there, nothing has changed yet). Then it
  restores `/boot`'s set like `bunny rollback`, runs `grub-mkconfig`, drops
  the undo entry from `/boot/grub/custom.cfg`, clears the note and writes
  `/var/lib/bunny/boot-undo-done.toml` (generation, kernels before and after,
  any problem). `bunny status` shows that as a ✓ Kernel line while the undo
  is the last action, or a ⚠ with the reason (the note is then kept, so the
  next start tries again). That record is written as unfinished before
  anything changes, so a try that failed or was cut short is finished later.
  The menu is always rebuilt, even if the kernel files already match: it's
  on `/boot`, so it's still the undone change's, while `/etc/default/grub`
  went back. When only the menu was rebuilt, the record is removed (no
  kernel was put back, so `bunny status` has nothing to say). Files are compared by contents, so a
  startup image rebuilt for the same kernel version goes back too. `bunny status` still warns about kernels in
  `/boot` with no `/lib/modules` in the running system (older generations);
  when `/boot` can only be read as root and status runs as a user, it says
  the kernel wasn't checked and to run it with sudo or doas.
  `clean` drops lists of deleted generations and unused copies.
- **Nested subvolumes** (subvolumes inside `@`, e.g. `/srv` when tmpfiles
  creates it as a subvolume on btrfs) aren't part of snapshots. Rollback moves
  them over to the restored system, like `/home`, and `clean` deletes them
  inside-out. The installer creates `/srv` as a plain folder to avoid this.
  If `btrfs subvolume list` fails, that's never taken as "none": rollback
  and `clean` stop before changing anything and say so. A failed unmount
  of the temporary top-level mount (`/run/bunny/top`) is said as a note.
- `clean` never removes the generation you're running a copy of.
- **The config goes back too:** after every successful switch or update (and
  a switch with nothing to do), bunny copies the config, its lock and the
  config's path to `/var/lib/bunny/applied/`, plus this computer's host file
  (`host.toml`, with its path in `host-path`; dropped when there's none). That's inside `@`, so each later
  snapshot carries the config that matches it. Rollback (and the boot-menu
  hook) copies it back over the config in the restored `@`, only for a config
  under `/etc` (one in `/home` is on its own subvolume and isn't rolled
  back). The host file goes back under the same rule; other computers' host
  files aren't touched, and older generations without a copy leave it as is.
- Each snapshot gets a note in `/.snapshots/<name>.toml` saying what came
  right after it (a switch with a short summary, or a rollback and its
  target), and `/.snapshots/bunny-state.toml` remembers the last action, so
  `bunny generations` can say what each one is and which one is running.
  `/.snapshots` is its own subvolume, so notes survive rollbacks.
  A switch made by `bunny update` carries `update = true` in both files
  (December 18), so status and the list say "an update". It's a field
  next to `kind = "switch"`, not a kind of its own: notes from before it
  read as a switch, and an older bunny (after rolling back to one) skips
  the field instead of refusing the whole note.
- **A switch that didn't finish** (decided December 18, the fixes-only
  week): right after its snapshot, a switch or update writes
  `/var/lib/bunny/unfinished.toml` (what, when, the plan's summary, the
  snapshot) and removes it as its very last step. If it stops part-way, the
  note stays, marked with how it stopped when bunny saw it (`ctrl-c`, or
  `error` for emerge or another step failing); no mark means bunny itself was
  stopped (killed, closed, the power). A switch that changes nothing, or puts
  everything back, leaves an earlier note as it was. The note is in the
  system, not `/.snapshots`, on purpose: it's written after the snapshot, so
  rolling back to it takes the note away, and a later snapshot of a
  half-changed system keeps it. The note and everything a switch writes
  outside the snapshot (the boot menu, startup images, undo copies of
  kernels on the EFI partition) are flushed to the disk before bunny goes
  on, so a power cut leaves each one whole, old or new (fix 15, December 24;
  `tests/vm/power-cut-switch.sh` cuts the power in a VM to show it).
  `bunny status` shows it as **Unfinished**
  (`⚠`, or `·` "is running right now" while another bunny holds
  `/run/bunny.lock`), with what it was doing and both ways on: the same
  command again, or `bunny rollback`. Hidden while a rollback waits for a
  restart. A switch's note makes the plan non-empty (fix 44, December 26),
  so "the same command again" always runs: a switch writes the world file
  (step 3) before it removes anything (step 6), and after a cut in between
  the usual world-file-minus-config comparison found nothing, so the
  switch said "nothing to do" and the note never went. The plan now also
  removes what the world file in the switch's backup folder listed and
  neither the config nor today's world file does, if it's still installed
  (`unfinished::removals_left`); with no backup, emerge's cleanup runs and
  asks first. It also asks emerge again what to install, even when nothing
  differs from the config (January 1): a cut during the install can come
  after the package you asked for and before others, and a changed USE flag
  is written down before its package is rebuilt. An update's note is left to `bunny update`, which always
  runs everything. `bunny.toml` and `bunny.lock` are untouched by a stopped switch
  (the lock is only refreshed after one finishes).
- `bunny clean [--keep N]` removes old generations (keeps the newest 5 by
  default) and `@replaced-*` and `@restoring-*` leftovers (the latter from a
  rollback cut off half-way), never the subvolume `/` is running
  from. It shows the list first and defaults to No, because it can't be undone.
- **Tidying after each switch** (decided December 15): after a switch that
  worked on the real system, generations older than the newest
  `[generations] keep` (default 10; 0 = off) are removed without asking, with
  one line saying how many. Only generations: rollback leftovers wait for
  `bunny clean`, since you may want to look through them. A failure is a note,
  never a failed switch. Then, and in `bunny status`, a warning when the disk
  is ≥90% full or has <5 GB free (`statvfs` on `/`), pointing to
  `bunny clean --keep 3` and the Guide. `bunny apply` is another name for
  `bunny switch` (NixOS users look for it; the wording stays "switch" for now).
- **A full disk stops a switch before it starts** (the fixes-only week,
  December 18): with under 1 GB free on `/` or `/var/tmp` (Portage's build
  folder), `bunny apply` and `bunny update` stop before the question, with no
  snapshot and nothing changed, and say what to free (`space::stop_check`). A
  plan that only takes things away (`Plan::needs_room` is false) still goes
  ahead, since that frees room. If the disk fills up during emerge anyway,
  `bunny explain` recognises "No space left on device" and points to the
  snapshot and to freeing room.
- **Undo from the boot menu (current behaviour, opt-in with `[boot]
  undo_entry = true`):** a dracut module (`90bunny-rollback`, pre-mount hook)
  does the same swap in the initramfs when the kernel command line has
  `bunny.rollback=<generation>`, and nothing otherwise. bunny installs it and
  rebuilds `/boot/initramfs-<ver>.img` once (staged as `.bunny-new`, old image
  backed up), *before* the switch's snapshot so that generation already has
  it. An image counts as having the step when it's newer than the module's
  `bunny-rollback.sh`, the same test the switch uses on the generation's
  saved copy; the plan applies it to `/boot`'s images too, so an older one
  (put back from a backup) is rebuilt on its own, leaving the module
  untouched. After each switch it writes `/boot/grub/bunny.cfg` (read via bunny's
  `/etc/grub.d/11_bunny`, right after `10_linux`'s entries; installed once
  with one `grub-mkconfig`, then read at boot so later changes need none):
  "Undo the last change" (summary and local time) plus an "Earlier versions"
  submenu (newest 10 bootable generations, each labelled "<time> · before
  <what came after it, in words>", like "before removing tree" or "before
  adding tmux and cronie" (`notes::before_words`, also used by `bunny
  generations`), with "Go back to this version" and its summary as
  do-nothing lines), in separate markers so the
  hook only drops the undo entry. That undo block that boots the kernel and
  initramfs **from the generation's snapshot** (`/@snapshots/<gen>/boot/…`)
  with the running system's command line plus `bunny.rollback=<gen>`, so
  kernel modules match after the swap. Only added when the generation's
  initramfs is newer than its copy of the module. Limits: nested subvolumes
  aren't carried over by the boot-time swap; needs GRUB, dracut and
  `root=UUID=`. Off by default until it's had more testing; the installer
  turns it on.
- **The new system has its own `/run` during an install** (December 30,
  2026): an empty tmpfs, with only udev's folder shared. With this system's
  `/run` in it, a package's install script took the services running here
  for its own (OpenSSH's restarts sshd). `bunny switch` starts no services
  where `/run/openrc` is missing; they start with the computer.
- **A tidy boot menu (current behaviour):** the menu is Bunny Linux ·
  Advanced options · Undo the last change · Earlier versions · (other
  systems) · UEFI Firmware Settings. A switch with `undo_entry` on, and
  `bunny install` itself (right after the chroot step, whatever the config
  says), tidy Gentoo's leftovers, each shown in the plan and backed up first:
  `GRUB_THEME` in `/etc/default/grub` is commented out; `31_efi_bootnext` is
  made non-executable; and the main entry loses " GNU/Linux". That last one
  is `/etc/grub.d/10_bunny`, which runs GRUB's own `10_linux` (made
  non-executable) and rewrites only the `menuentry`/`submenu` titles with
  sed. Chosen over writing the entries from scratch because `10_linux`'s
  kernel discovery, microcode, recovery entries and settings keep working
  and keep up with GRUB; and over editing `10_linux` or `grub.cfg` because
  GRUB updates and every kernel update's `grub-mkconfig` would undo it.
  Reinstalling GRUB puts Gentoo's files back as they were (Portage replaces
  an unedited config file, mode included), so bunny tells Portage to keep
  the tidy-up, for `sys-boot/grub` only: `INSTALL_MASK` for
  `31_efi_bootnext` (in `/etc/portage/env/bunny-grub.conf`, given to GRUB
  by `/etc/portage/package.env/bunny-grub`; portage(5), "package.env":
  INSTALL_MASK doesn't work from a bashrc), and a package bashrc
  (`/etc/portage/env/sys-boot/grub:2`; portage(5), "/etc/portage/env/")
  that makes `10_linux` non-executable in the `preinst` phase, before the
  files are merged (so binary packages are covered too). `10_linux` can't
  be masked: `10_bunny` runs it. A bashrc already there that bunny didn't
  write is left alone. As a backstop the end of every switch checks the
  tidy-up again (not only the plan made before emerge) and redoes it, with
  one `grub-mkconfig`, if the switch's emerge undid it. If `10_linux` is
  executable anyway, `10_bunny` prints nothing, so nothing is listed twice.
  Everything changed is in `/etc`, so undo puts it back.
- **GRUB's boot code after a GRUB update (current behaviour, decided
  December 13, 2026):** emerge only installs GRUB under `/usr`; the code
  the computer starts (`grubx64.efi` on the EFI partition, the modules in
  `/boot/grub/x86_64-efi`) is only written by `grub-install`. When a switch
  or update's emerge finished installing `sys-boot/grub` (its `>>> Completed`
  lines, `emerge::completed`; also when emerge stopped later, since running
  again wouldn't install GRUB again), `apply::boot_code` runs grub-install
  with `inside.sh`'s options, once per copy that's there:
  `--bootloader-id="Bunny Linux"` (or `GRUB_DISTRIBUTOR`'s name) and
  `--removable` (`EFI/BOOT/BOOTX64.EFI`, only if it's GRUB and not shim's
  fallback set), then the menu is rebuilt. Only copies that exist, so a
  system set up another way stays that way; no copies and no `/boot/grub`
  means another boot loader, left alone. The EFI partition is the vfat
  mount at `/boot/efi`, `/efi` or `/boot` in mountinfo; unmounted, a note
  says so (naming fstab's place) instead of guessing. The boot code and
  modules are backed up to `<backup>/grub-boot-code/` first; a failed
  grub-install (which can leave a half-written file) puts them back (copy
  under a temporary name, then rename), and the menu isn't rebuilt, so the
  computer starts with the old GRUB. bunny doesn't sign for Secure Boot
  yet: with `sbctl` installed, a note gives the `sbctl sign -s` commands.
  Through the `Runner`, so `--root` prints the commands (with
  `--boot-directory` inside the root).

### Earlier versions of your files (current behaviour, part 1 of "Your files, back in time")

Going back never mixes the system and your files: a rollback swaps `@`
and never touches `@home`; bringing back a file never touches the system.

- `[backup] earlier_versions = true` (off by default) sets up the
  `bunny-earlier-versions` OpenRC service (`supervise-daemon`, default
  runlevel; module `earlier`). It runs `bunny rewind --keep-taking`: a
  read-only snapshot of `/home` into `/home/.earlier-versions/<YYYYMMDD-
  HHMMSS>` (UTC) when the newest is an hour old, looking at the clock
  every minute (a plain hour-long wait doesn't count time asleep). A
  failed try waits an hour too. It writes only problems, to
  `/var/log/bunny/earlier-versions.log`.
- `.earlier-versions` is a subvolume of its own (made on the first turn),
  so a snapshot of `/home` doesn't hold the ones before it.
- Kept: every one from the last day (hourly, plus any taken by hand),
  then the newest in each UTC day for 30 days, then in each epoch week
  (`earlier::keep`). Below 2 GB or 5% free on
  `/home`'s drive none is taken and the oldest goes, one per turn; the
  newest always stays.
- It needs `/home` to be the top of a btrfs subvolume (inode 256 on a
  btrfs `statfs`). Otherwise the plan shows ✗ with why, `bunny diff` lists
  it, and `bunny switch` stops before changing anything.
- They're called "earlier versions", never backups: the same drive.
- `bunny rewind <path>` (no root: snapshots keep owners and permissions)
  lists a path's distinct versions newest first, a file by its
  modification time and size (the same size and time in consecutive
  snapshots is one version), a folder by snapshot time. `--restore <n>`
  copies one back next to it, `cp -a --reflink=auto`, as `<name> (from
  YYYY-MM-DD HH.MM).<ext>` in local time (` 2`… when taken), never over the
  file there; a path that's gone comes back under its own name. `bunny
  rewind` alone counts them; `doas bunny rewind --now` takes one.
- When a path has none, `earlier::same_name` looks for its name in the
  newest snapshot of the person's own home folder (`$HOME`, only when it's
  inside `/home`): folders nearest the top first, hidden ones last, links
  not followed, at most five, for at most a second. It lists them as
  commands to paste and never picks one.
- Turning it off stops and removes the service; the versions stay.
- `bunny status`: `File versions`, ⚠ when the newest is over two hours
  and ten minutes old or there's none.
- **On another drive** (`bunny backup <folder>`, module `backup`):
  `/home` to `<folder>/Bunny backups/<computer>/<stamp>/home`,
  next to what's on the drive. Your bunny config goes along, at
  `<stamp>/etc/bunny` (host files, `[files]` sources, lock, git history), so
  the drive alone brings back your files and your system (`bunny install
  --config <that>/bunny.toml`). Always `/etc/bunny`, not the folder of
  `--config`, which could be any folder; the rest of `/etc` comes back from
  the config. rsync with `--link-dest`, not `btrbk` or
  btrfs send: it works on ext4 as well as btrfs, each backup is a plain
  folder any computer opens, one cut short can be gone on from, and it needs
  no config of its own. The first one shows a percentage: how much fuller the
  drive got, out of what `du` measured. Not rsync's own, which counts a file
  with two names (hard links: Flatpak, git) twice and so can end at 50%.
  What it costs: a big file that changes a little is
  copied whole. It's `<stamp>.unfinished` until `syncfs` says it's on the
  drive. When there's an unfinished one, the next backup compares contents
  (`--checksum`), not size and date: a pulled drive can leave a file with
  the right size and date and nothing in it. Refused: the disk `/` or
  `/home` is on, network folders, other formats (no owners or hard links on
  FAT and exFAT).
- Old backups are thinned out after each new one (`backup::thin`), by the
  earlier versions' rule (`earlier::keep`). Only then: a backup that fails
  removes nothing. Each is renamed to `<stamp>.removing` before `rm` starts, so
  a drive pulled out halfway never leaves a part of one that looks whole, and
  the next backup goes on with it. Only names that are bunny's, in this
  computer's own folder: rename a backup to keep it for good. On a full drive
  nothing extra goes: bunny names the oldest and you decide (until the space
  limit is there).
- Whose a `<computer>` folder is: `which-home.txt` in it holds the UUID of
  the file system `/home` is on. The folder with yours is used whatever it's
  called; otherwise it's the computer's name, or `<computer> 2` when another
  `/home` has that one. Two computers with one name would otherwise mix
  their files, and each would remove what the other left unfinished. Not
  `/etc/machine-id`: that's on `@`, and the files are what the backups are
  of. A reinstall makes a new `/home`, so it starts a new folder and the old
  backups stay whole. A folder without the file is taken over.
- `[backup] drive = "<UUID>"` names the drive, and `bunny backup` without a
  folder uses it. bunny mounts it for the length of one backup in a folder of
  its own (`/run/bunny-backup/drive`, root only), also when a file manager has
  it open: so the backups are always at the top of the drive, and bunny never
  unmounts what it didn't mount. It's checked before it's mounted, so the
  system's own drive or a wrong format never gets that far. A UUID, not a
  label or `sdb1`: those can be another drive tomorrow. `plan`, `diff` and
  `switch` have nothing to do for it.
- `[backup] every = "hour"` (or `"day"`; off by default) sets up the
  `bunny-backup` service (`backup::by_itself`; `supervise-daemon`, default
  runlevel, nice 19), which runs `bunny backup --keep-going`
  (`commands/backup_service.rs`). Once a minute: is the last finished backup
  that old, and is the drive there? Then the same code as by hand. A failed try
  waits as long again, unless the drive was unplugged in between.
  - **Never the first backup to a drive:** that one asks, and no one is there to
    answer. So a wrong UUID in the config can't fill somebody's drive.
  - It reads the config at the path the last switch wrote down
    (`applied::config_path`), each time: `drive`, `leave_out` and the hour or
    day count without a switch, as they do by hand.
  - Stopped (SIGTERM, a shutdown), it stops rsync as Ctrl+C would and unmounts
    the drive. OpenRC gives it 60 seconds for that.
  - Problems go to `/var/log/bunny/backup.log`, and `bunny status` warns from
    the first failure (`last-backup-failed`), not after 7 days: nobody reads a
    log by themselves. An unplugged drive isn't a failure.
- `[backup] leave_out` names folders and files that aren't copied
  (`backup::leave_out`): `~/<path>` in everybody's home folder, since a backup
  runs as root and has no one person's `~`, or a full path in `/home`. Exact
  paths, no patterns: a pattern that matches too much is only noticed when a file
  is missing. bunny looks the paths up itself, because du's patterns and
  rsync's don't mean the same. What's left out is said at every backup; an entry
  that isn't there is a warning (a config can be shared by several
  computers), a mistake stops the backup.
- `bunny status`: `Backup`, from `/var/log/bunny/last-backup` (the newest
  finished backup's name), because the drive is usually unplugged. In
  `/var/log` (`@log`), not `/var/lib/bunny`: an undo must not bring back an
  older answer. ⚠ after 7 days or when there's none, but only when a drive is
  named; a backup made by hand once shouldn't warn forever.
- Next steps (roadmap item 19, in order): other formats,
  a blank drive, a NAS, the space limit; the other schedules and "only the
  folders I pick" from the maintainer's choices come with them.

**Bringing a whole backup back** (`bunny backup --restore`, modules
`backup/restore.rs` and `commands/restore.rs`), for a computer that's in use:

- Everything goes into one new folder in the home folder of whoever runs it,
  never over or into one that's there. Its name is `<computer> <YYYY-MM-DD>`,
  year first so that it can't be misread and sorts by date; you can type
  another, and a taken one gets a number.
- It asks whose files without an answer for Enter, and `--yes` refuses to
  guess: the computer you want is often not the one you're sitting at.
- `<name> (not complete)` until rsync ends without any error and `syncfs`
  worked. What a failing drive did give is kept, because it may not be
  readable a second time. Only a full disk makes bunny remove it, or the
  system would be short of room too. It never goes on in such a folder: the
  next try starts over.
- The drive may be someone else's. So no device files, no setuid or setgid on
  files, no `home` that's a link, and no computer's name with anything but
  letters, digits, spaces and dashes in it.
- Not yet: putting the files back where they were, on a new install with
  nothing in `/home` (the Guide's `rsync` line does that by hand).

### Seeing your drives (current behaviour, the first step of `bunny disk`)

`bunny disk` only looks. It starts from the drive, not the partition: each
one is a bar with plain names, and device names only with `--devices`.

- `disks.rs` reads `lsblk` for both `bunny disk` and `bunny install`, so
  there's one place that knows what a drive holds and whether it's in use.
  The installer asks lsblk for exactly what it did before.
- One btrfs can be on several drives, and `lsblk` and `findmnt` show it as
  mounted on only one. So `joined_drives.rs` reads the kernel's own list
  (`/sys/fs/btrfs/<uuid>/devices/`, which needs no root): the installer
  leaves all of those drives out, and `bunny backup` refuses a drive that
  holds any part of your files or the system.
- `disk_view.rs` turns that into words. A partition and what's opened on it
  (encryption, LVM, RAID) are one piece.
- A drive's name: "This computer" for the one the system runs from, else
  the label of the biggest piece, else the model. Labels are cleaned of
  control characters: anyone can name a USB stick.
- Gentoo can build lsblk without udev; it then knows formats and names only
  when root runs it. Where lsblk leaves them blank, bunny asks udev as your
  user (`udevadm info`), or the drive itself as root (`blkid -p`). Both only
  read (`disks::look_closer`). What's still unknown to your user gets a
  line saying `doas bunny disk` can look closer.
- It never says a drive is empty. lsblk showing nothing means "Nothing on
  it that Linux recognises. It may be new." The step that formats a drive
  must look at the drive itself first, not trust lsblk's blank.

**Using a drive as it is** (`bunny disk --use`, `disk_use.rs`), the first of
its jobs. `bunny disk` alone still only looks. With one job there's nothing to
ask but "which drive?"; "what would you like to do?" comes with the second.

- Every part of every drive is a candidate with, if it can't be opened, the
  reason in plain words. The list and the refusals come from the same place.
  Never: the drive the system runs from (also when Windows is on it), anything
  in use, locked or in a set, start-up files.
- The folder is `/mnt/<the drive's name>`. The name comes from the drive, so
  only letters, digits and dashes of it are used. A folder with something in
  it, a link, or one fstab gives to another drive is never taken.
- It's mounted by UUID, as fstab will do, not by `/dev/sdb1`. Two drives with
  the same number (a copy, a btrfs over two drives) are refused: Linux could
  open either.
- `nosuid,nodev` always. exFAT, FAT and NTFS have no owners: the person who
  ran bunny gets the files. Linux formats keep theirs, and when the top folder
  isn't yours bunny shows the `chown` line instead of running it.
- **bunny shows the fstab line, it doesn't write it.** A wrong fstab can keep
  a computer from starting, and the place for this is `bunny.toml`
  (`[mounts]`, 0.3). The line has `nofail` and no check at the start (`0 0`),
  because OpenRC stops the start when a check finds damage it can't repair: an
  extra drive must never do that.

### Explaining and fixing errors

- bunny recognises the common emerge failures (slot conflicts, blockers, masked
  or keyworded packages, required USE changes, circular dependencies, fetch
  failures) and explains each in plain English with a suggested fix.
- Only problems and warnings count as why emerge stopped. Notes (a skipped
  update, news, the cleanup reminder) are listed apart, as "not why it
  stopped". A skipped update is a note: emerge carries on without it, and
  bunny never suggests compiling something to get it.
- Mistakes emerge stays quiet about are caught before it runs: package names
  no repository has (`bunny check` fails), and `[pkg] use` flags the package
  doesn't have (a warning in `check` and the plan; flags come from each
  repository's metadata cache, so repositories without one aren't checked).
  Flags the profile masks or forces get the same warning; Portage says which
  they are, because the profile's rules depend on the version.
- Build logs are hidden behind a progress bar; on failure bunny shows only the
  lines that matter.
- `bunny explain` translates any pasted emerge message.
- When a package fails, emerge's quiet output only names its log, so bunny
  reads the end of each failed package's log (the last 200 lines) to explain
  it: a failed download (and a 404), or the step that broke.
- bunny's own messages fit an 80-column console (the Linux console, where a
  long line breaks mid-word): notes go through `progress::note`, and other
  long messages, errors included, through `progress::say`, which wraps only
  the lines that are too wide, at word breaks, lined up under their indent
  and mark (`✓`, `⚠`, `Note:`). Lines indented four spaces or more (quoted
  output, commands to copy) are never wrapped, so a command to copy goes on
  a line of its own.
- `bunny status` follows the same rule line by line (December 18): a
  sentence wraps under its label, and every command to copy is on a line of
  its own, two columns in from the text above it (`status::command_lines`).
  A command still wider than the window goes on over more lines, breaking
  only between words (never inside quotes), each line but the last ending
  in ` \`, so it pastes as one command. Restart reminders that share a
  command show it once. A unit test renders every line `status` can show
  at once, with long names, and checks each fits 80 columns.
- Auto-fix levels:

```toml
[fix]
mode = "auto-safe"     # "ask" | "auto-safe" | "off"
```

  - Automatic: required USE changes, mirror retries, preserved-library
    rebuilds, merging config updates for managed files.
  - Asks first: testing (`~amd64`) versions, licence acceptance, removing or
    downgrading packages, leaving the Baseline.
  - Can't fix (but helps): upstream compile errors.
- **Every fix is written into `bunny.toml` with a comment explaining why**,
  never hidden in `/etc/portage`.
- **Current behaviour (part 1):** `bunny explain [file]` (or pasted text)
  recognises required USE changes (both message forms), keyword changes
  (testing versions, and live `9999` / `**` versions flagged as risky with a
  "don't accept" warning), masked packages (with Gentoo's reason), slot
  conflicts, blockers, fetch failures, waiting config-file updates, unread
  news and the depclean reminder. Unknown messages are reported honestly.
  Real outputs live in `crates/bunny/tests/fixtures/` as test cases.
- **Part 2:** `switch` and `update` run emerge with its output passed
  through live (byte by byte, so `[Yes/No]` questions still show and answers
  still reach it) while keeping a copy (`--color=y` on terminals, color codes
  stripped before explaining). If emerge fails, bunny prints its explanation
  and where the old system is saved. If it succeeds, notices (news,
  reminders) are shown as short tips after the summary. Also recognises
  misspelled or removed package names.

- **Part 3 (quieter output):** by default `switch`/`update` run
  `emerge --pretend` first (output captured, nothing changes), show the
  merge list as a short table (prebuilt vs compile, what's a dependency), and
  ask again only if emerge wants more than bunny's plan showed. If emerge
  refuses at that stage, bunny restores the world file and package.use from
  a full copy taken before the takeover, so the system is untouched. The real
  run has no `--ask`; one progress line is drawn from `>>> Emerging (n of m)`
  lines, and the full output is saved to `/var/log/bunny/<time>-emerge.log`.
  Package messages (elog) are shown at the end, a few lines each, without
  what only says to enable a service the same switch just enabled (a
  sentence with `rc-update add <service>`, one naming the service and
  "runlevel", and a lead-in ending in `:` before one of those; never a
  paragraph that also says `rc-update del`); the log keeps them. Removal
  asks the Portage helper what depclean would remove (or reads `emerge
  --depclean --pretend`'s "All selected packages" line, falling back to
  emerge's own `--ask` if the count doesn't match), and asks. Exception,
  so a plain `bunny remove` asks once: when the user answered yes to the
  plan (not `--yes`) and the list is exactly the plan's "would be removed"
  packages (names compared, slots ignored), it removes without asking
  again; more than the plan showed (dependencies, leftovers after USE
  changes) still asks. Cleanup also runs after USE changes and
  updates, since both can orphan dependencies. `--verbose` restores the old
  live, emerge-asks behaviour.
- **Ctrl+C:** stops bunny at once, except at a question during a switch
  (it counts as "no", so the usual clean-up puts the config, world file and
  package.use back) and while emerge installs (emerge stops; bunny says how
  many packages finished, which one didn't, and offers `bunny rollback` or
  `bunny switch`). A parent bunny waiting on sudo, doas or the developer-mode
  recorder ignores it, so the child can finish explaining.
- **Bunny Linux default USE flags:** packages bunny installs itself can get
  default flags (applied unless the config has its own `[pkg]` entry):
  sudo is built with `-sendmail`, so it doesn't pull in a mail server.

### The resolver: settings worked out in one go (current behaviour)

Decided November 28, 2026, after the first real-hardware desktop install
took eight rounds of hand-written USE flags. **Anything that works on plain
Gentoo must work on Bunny, from a minimal profile too**, without hand edits.

What the lab on the test machine showed (real Portage, Gentoo's binhost):

- Gentoo's binhost has **several prebuilt flavours of most big packages**
  (built for the base, desktop, plasma and gnome profiles): qtbase,
  qtdeclarative, gtk, mesa each exist with and without
  `wayland opengl vulkan X`. Portage takes the flavour whose flags match.
- The G16 "flip-flop" (qtbase opengl on, then off, then on) came from
  setting flags on one package but not on the packages tied to it:
  prebuilt qtdeclarative (plain flavour) pins `qtbase[opengl=]` off. Giving
  qtdeclarative the same flags makes Portage take its desktop flavour:
  nothing compiles.
- From a minimal profile, emerge's own fix-up never gets past "any-of (
  wayland X )" or "One of the following … (Change USE: …)": it doesn't
  choose. The desktop profile hits fewer of those, but can still hit
  prebuilt packages built at different times (slot conflicts).

So when emerge refuses (or quietly leaves a package out), bunny runs the
helper's `resolve`: on a scratch copy of `/etc/portage`, it asks emerge
(`--pretend --autounmask`) round after round and applies what stops it:
needed USE changes; testing keywords; licences emerge says aren't accepted
(listed like the rest and always asked about, never accepted silently); a
single flag a package's REQUIRED_USE needs; a choice for any-of,
exactly-one-of and either/or
(Wayland first, then turning on rather than off); and **never flipping a
flag already chosen** (by the config or an earlier round): the package
that pins it the other way gets the same flag, and only if that's already
been tried is it compiled (`prebuilt = false`, emerge's
`--usepkg-exclude`). Up to 30 rounds. The minimal-profile desktop test
(elogind, dbus, Mango, Quickshell, kitty, Thunar) resolves in 11 rounds:
197 prebuilt, 25 compiled (mostly GURU packages, which have no prebuilt
copies).

bunny shows the whole list once, grouped, with a reason per package, and
then the lines as they're written in bunny.toml (`lines_to_write.rs`), and
asks whether it should write them. No shows every line again, with the file,
and stops; `[system] needed_settings = "show"` does that without asking (the
maintainer, December 29, 2026; no value writes them unasked). Yes writes them
into the config (merged into existing `[pkg]` sections, never a second table) and
runs the switch again, keeping the packages being added. At most two
rounds of that; if emerge still can't plan, bunny shows the end of its
message and changes nothing. Profiles (`minimal` / `desktop`) are a
separate, later choice that makes the list shorter; the resolver is what
makes either one work.

### Commands (planned)

| Command | Does |
|---|---|
| `bunny import` | Write a `bunny.toml` from the current system (world set, services, package.use) |
| `bunny check` | Validate `bunny.toml` and explain any problems, each with the file and line it's on (the main config or the host file; found again in each file's own text with TOML's spans, since the two are merged before checking) |
| `bunny plan` | Show what would change, how long it takes, what loses prebuilt binaries |
| `bunny lock` | Record exactly what's installed in `bunny.lock` |
| `bunny update` | Sync the tree and refresh `bunny.lock` |
| `bunny switch` | Apply the lock as a new generation |
| `bunny generations` | List saved generations |
| `bunny rollback [number or name]` | Restore a generation (takes effect on reboot); `bunny rollback list` lists them |
| `bunny clean [--keep N]` | Remove old generations and rollback leftovers |
| `bunny try` | Build and boot a generation without making it permanent |
| `bunny status` | One screen: config applied?, versions vs lock, last change, undo, last sync |
| `bunny diff [--baseline]` | Config vs system side by side, with both ways to fix each difference (`--baseline`: later) |
| `bunny why <pkg>` | Explain why a package or flag is set |
| `bunny flags <pkg>` | Explain a package's USE flags in plain English |
| `bunny pin <pkg> <ver>` | Pin a package (keeps a copy of its ebuild and binary) |
| `bunny search <term>` | Fast search from a prebuilt index |
| `bunny add <name>` / `bunny remove <name>` | Edit `bunny.toml` for you (keeps comments), then switch |
| `bunny explain [file]` | Explain an emerge message in plain English |
| `bunny completions <shell>` | The script that makes Tab finish bunny's commands (bash, zsh, fish), made by `clap_complete` from bunny's own command list without the hidden options; turned on by a line in the shell's start-up file that runs it each time, so it never goes stale. Package names (`add`, `remove`) and generations (`rollback`) come from the hidden `bunny tab-names`, which the script runs with the words typed so far when Tab is pressed; it only reads, without admin rights, and one Rust module decides for all three shells. The ebuilds install the files from the first release that has it |
| `bunny news` | Gentoo news items, translated, marked if they affect you |
| `bunny adopt <file>` | Bring a hand-edited config file under bunny's management |
| `bunny doctor [topic]` | Checklists (e.g. `secureboot`, `gaming`) |
| `bunny shell <pkg>` | Run a program in a throwaway sandbox without installing it |
| `bunny dev` | Enter a project's dev environment from `bunny.dev.toml` |
| `bunny serve` | Share this machine's builds |
| `bunny boot list/preview` | Inspect boot entries; preview the theme in a VM |
| `bunny reboot windows` | Reboot into another OS once |
| `bunny disk` | Show the drives: what's on each, how full (changes nothing). `--use` opens one. Setting up and erasing them come later (roadmap, after-alpha item 20) |
| `bunny disk backup-header` | Back up the LUKS header |

Read-only commands never need root. (`bunny plan` as yourself can't read a
`/boot` that only root may read, like an EFI partition; it then says the
boot menu wasn't checked and to run it with sudo or doas, rather than
reporting problems it couldn't see.) Commands that change the system ask for
elevation themselves through the configured tool (see `[security]`; sudo
when nothing is set and both are installed).

### `bunny switch` (current behaviour)

1. Shows the plan and asks before changing anything (`--yes` skips this).
   Re-runs itself through sudo or doas (see `[security]`) when not root.
   If sudo or doas refuses (exit code 1, or doas stopped by Ctrl+C; bunny
   run as root never uses 1 and handles Ctrl+C itself),
   bunny says nothing was changed and to run the command again.
2. Takes a read-only btrfs snapshot of `/` in `/.snapshots/bunny-<time>`. If
   that fails, nothing is changed.
3. Backs up the world file, package.use, package.accept_keywords and
   package.license to `/var/lib/bunny/backups/<time>/`, all before any of
   them is written. If a write in steps 3–5 fails (a full or read-only
   disk), everything the switch changed so far (make.conf, the profile,
   these files) is put back from there and the snapshot is deleted, like a
   cancelled switch, and the error counts as "nothing changed"
   (`apply::put_back_after`). If putting back fails too, the error says
   where the copies are and to use `bunny rollback`.
4. **Takes over package.use:** the user's files move to the backup, and
   bunny writes `zz-bunny` (generated from the config, read last so it wins)
   plus `00-bunny-kept` (lines bunny can't manage yet, word for word).
5. Writes the world file from `packages`.
6. Runs `emerge --update --deep --newuse @world` (with `--ask` unless `--yes`).
7. Runs `emerge --depclean` if packages were removed. **Asks**, unless you
   said yes to a plan that showed exactly those packages.
   Services not in the config whose start script came from a package
   (`/var/db/pkg/*/*/CONTENTS`) are noted before, and checked again after:
   if the package is gone, `rc-update del` takes them out of every runlevel
   (`apply::stop_removed_services`; the plan predicts it for packages taken
   out of the world set). Hand-written scripts are never touched.
8. Enables services with `rc-update` and starts them, checking again after install.
   Exception: NetworkManager taking over from another network service
   (iwd, dhcpcd, …; `plan::is_network_service`) is only enabled, and starts
   at the next restart, so the connection running the switch isn't cut.
   While `NetworkManager` is in `services`, the other network services
   at boot that aren't (`plan::Plan::network_stops`) are taken out of
   every runlevel after it's enabled (`apply::stop_network_services`), not
   stopped: two network managers fight over the card, and stopping one now
   would cut the connection. Only when NetworkManager is installed (or
   comes in this switch) and is at boot after step 8; otherwise they stay,
   with a note, so a restart never leaves the computer with no network.
   This is the one case where a service the config doesn't list isn't left
   alone: it isn't about the package (that can stay installed as a
   dependency, or the move can be done in two switches).
   OpenRC's own output (`rc-update`, `rc-service`, also for the console
   font) goes to `/var/log/bunny/<time>-services.log` instead of the screen
   (`apply::services`); bunny prints `✓ Started <name>; it starts at every
   boot too.`, and a failure's note points to the log. `--verbose` shows it
   live.

With `--root` pointing anywhere but `/`, files are written to that root and
commands are only printed.

### Everyday commands (current behaviour)

- `bunny search <words>` searches package names and descriptions from each
  repository's metadata cache (`metadata/md5-cache`; folder names when a
  repository has no cache), best matches first, marking installed ones.
- `bunny add <names>` accepts short names when they're unambiguous
  (`tmux` → `app-misc/tmux`), suggests similar names for typos, and asks you
  to pick when several categories share a name. It edits `bunny.toml` with
  `toml_edit`, keeping comments, order and layout (new entries go in
  alphabetical position; comments stay with their own lines), then runs the
  switch. If nothing gets applied (cancelled, or problems found), the config
  is put back as it was.
- `bunny remove <names>` takes full or short names and works the same way;
  removing from the system goes through `emerge --depclean --ask`.
- `plan`'s "doesn't exist" check uses the same package index.
- `bunny diff` is read-only. It shows packages, USE flags (only the flags
  that differ, as "x on"/"x off"), services and lock versions, each marked
  "config only" or "system only", then both ways to resolve them:
  `bunny switch`, or the config edits (and `bunny lock`) that keep the system
  as it is. It suggests edits rather than `bunny add`/`remove`, because those
  switch and would apply the other differences too. Exit status: 0 when
  there are no differences, 1 when there are. Every change a switch counts
  (`Plan::is_empty`) has a line in `diff`: settings outside Portage under
  "Other settings", and what every Bunny system gets whatever the config
  says (console font, waiting for udev, microcode, boot menu tidying) under
  "Still to set up by bunny". A unit test builds a plan with each kind of
  change on its own and checks that diff lists it (fix 47, December 27).
- `bunny status` is read-only and needs no root. One line each, marked
  ✓/⚠/✗ with what to do underneath:
  - **Config:** applied or not (anything added outside bunny, like `emerge
    foo` or a hand-edited package.use file, shows as a change not applied),
    plus services started at boot that aren't in the config.
  - **Versions:** installed versions vs `bunny.lock`.
  - **Last change:** from `bunny-state.toml`, and whether a rollback is
    waiting for a restart.
  - **Unfinished:** a switch or update that stopped part-way (see "A switch
    that didn't finish").
  - **Undo:** whether `/.snapshots` exists, and how many generations.
  - **Security:** Gentoo security advisories affecting the system, from
    `glsa-check --nocolor --list affected` (gentoolkit), lines like
    `202501-03 [N] Title ( cat/pkg )`; `[A]`/`[U]` are skipped. Not
    installed: a neutral suggestion to add gentoolkit. Only on the real
    system.
  - **Updates:** how old the Gentoo tree is (newest of
    `metadata/timestamp.chk` and `.git/FETCH_HEAD`), shown as "package list
    from 18 hours ago"; older than 7 days is a ⚠. Worded as the list's age,
    not "last checked": emerge-webrsync keeps the snapshot's date on
    `timestamp.chk`, so a brand-new install's list is already hours old, and
    that age (not the download time) is what matters for security fixes.
    It doesn't run emerge to count pending updates, to stay instant.

### Config files (`/etc`)

- Managed files are stored as **overrides on top of the package default**:

```toml
[files."/etc/ssh/sshd_config"]
set = { PasswordAuthentication = "no" }
```

- When an update ships a new default, bunny reapplies the overrides. It only
  asks when the same line changed on both sides.
- Untouched files take the new version silently. Hand-edited unmanaged files
  are flagged and can be adopted.
- No `._cfg0000_` files are left behind.

### Keeping explanations current

- bunny explains its own actions, so the explanation can't drift from the code.
- Package details come from Gentoo's own metadata (USE descriptions, mask
  reasons, news items), pinned by the lock.
- Docs link to the Handbook and wiki instead of copying them.
- **Keeping the Guide current** (decided December 15, 2026; the link check
  is built: `.github/workflows/links.yml`, on PRs and every Monday; the
  other checks below are planned, not built):
  - Every PR: a command change updates its Guide page (CLAUDE.md). CI checks
    that every `bunny` command and option the Guide mentions exists
    (against `bunny --help` and each subcommand's help), and that links work.
  - Weekly: a scheduled job watches the Gentoo Handbook and wiki pages the
    Guide links to and opens an issue when one changes.
  - Every two weeks, from alpha (week 2 of the release cycle, fixes only):
    one Guide section is reviewed in full, in rotation (Start here →
    Desktops → Everyday tasks → Going further), so the whole Guide is read
    about every two months. The test machine runs a fresh VM install by the
    install page's own commands.
  - Every release: every new feature has its page; planned things are still
    marked planned (docs/RELEASING.md).
  - Every bigger version (0.2, 0.3…): the maintainer reads the Guide as a
    newcomer, and a separate agent that hasn't seen the code reviews it.
  - Each page ends with "Last checked: <version>", updated by the review.

## System options

```toml
[system]
init = "openrc"        # systemd: later
libc = "glibc"         # musl: experimental
userland = "gnu"       # busybox: experimental, cache mode only
multilib = true        # decided at install, can't change later

[gaming]
steam = true           # ensures glibc + multilib, or offers Flatpak Steam

[security]
privilege = "sudo"     # "sudo" (default) | "doas"; "sudo-rs" later
persist = true
admins = ["you"]
```

- Steam's Linux client went 64-bit in October 2026, but Valve still requires
  32-bit libraries. bunny enables 32-bit only for the packages Steam needs.
- USE defaults (`Privilege::default_use`, unless the config has its own
  `[pkg]` entry): sudo gets `-sendmail`, also when it's kept in `packages`
  next to doas; doas gets `persist` when `[security] persist` is on, since
  `permit persist` does nothing without it (the prebuilt doas lacks it).
- **sudo is the default** (decided November 2026): most scripts, guides and
  answers online assume it, so it's the least surprising for new users. doas
  is a one-word choice. sudo-rs is planned once Gentoo marks it stable (it's
  `~amd64` only today, and bunny doesn't manage testing versions yet).
- **Current behaviour:** `[security]` is optional; without it bunny doesn't
  touch admin rights. With it, a switch installs the tool (added to the world
  set), writes `/etc/sudoers.d/bunny` (mode 0440) or `/etc/doas.conf` (0600)
  granting `wheel`, checked first with `visudo -cf` / `doas -C` from a staged
  `.bunny-new` file, then adds `admins` to `wheel` with `gpasswd`. This
  happens after emerge and before depclean, so a failed check stops the
  switch while the old tool still exists. bunny never removes users from
  `wheel`, and refuses to switch if `wheel` would be empty or an admin isn't a
  user. `bunny import` writes the section commented out, with the installed
  tool and wheel members. bunny's own elevation and every command it suggests
  use the configured tool if installed, otherwise whichever of sudo/doas is.
- On doas systems an optional `sudo` shim covers scripts that hardcode `sudo`.
- GUI permission prompts use polkit with a Bunny Linux-styled agent.

### The firewall (planned, December 30, 2026)

The firewall itself is part of Linux and does the blocking. ufw, nftables and
firewalld are ways to tell it what to block. `bunny.toml` says what you want,
and bunny tells the one you picked. Firewalls that exist already come first,
one at a time: ufw, then nftables, then firewalld.

```toml
[firewall]
use = "ufw"
allow = ["ssh", "kdeconnect", "25565/tcp"]
```

**What it means, whichever one you use:**

- Nothing comes in unless it's in `allow`. Everything can go out, and answers
  to what you started come back in by themselves.
- `allow` takes names and ports. A name (`ssh`, `kdeconnect`) stands for the
  ports that program needs, from a short list in bunny. A port is
  `<number>/tcp`, `<number>/udp` or a range, `1714-1764/udp`. A name bunny
  doesn't know is an error with the nearest names, before anything changes.
- `hosts/<name>.toml` adds to the shared list. It can't take one away: put a
  port that only some computers need in their own files.
- No `[firewall]` section: bunny does what it does today, nothing more.
- Nothing in here may only make sense for ufw, so another one can take over
  with the same lines.

**With ufw:**

- bunny brings `net-firewall/ufw` and its service. You don't list them.
- Each rule is added with a comment that starts `bunny:`
  (`ufw allow 22/tcp comment 'bunny: ssh'`). A rule without it was made by
  hand: bunny shows it in `bunny status` as "added outside the config" and
  never touches it. Taking a line out of `allow` removes only bunny's rule.
- **Order:** the rules first, then `ufw --force enable`, then the service.
  ufw can save a rule and still say "ERROR: problem running" before its
  service has started, so bunny reads the saved rules, not only the exit
  status (as `firewall.rs` does now).
- **Not locking anyone out:** when sshd starts here and `ssh` isn't in
  `allow`, bunny says so before turning the firewall on and offers to add it.
  With `--yes` it allows SSH and says that it did.
  - `ssh` means the port sshd really listens on (`Port` and `ListenAddress` in
    `sshd_config` and the files it includes), not always 22.
  - A rule made by hand can still block it: ufw goes by the first rule that
    fits. When one of yours denies the SSH port, bunny says so first.
  - When you're connected over SSH, bunny asks after the change whether you
    can still reach the computer, and puts the old rules back by itself if
    nobody answers within a minute.
- `/etc/ufw` is saved before a change. Undo puts the files back **and** loads
  them into the running firewall, then the same check runs again.
- **Moving over from today's way** (`ufw` in `packages` and `services`): it
  keeps working. `bunny import` writes a `[firewall]` section from the rules
  that are there.

**`bunny status`** says one thing: is what's in the config really in force?
`✓ Firewall  on (ufw), 3 things allowed in`, or what differs. It asks the
running firewall, never only the files. "Not in the config" and "closed"
aren't the same: a port that one of your own rules opens is shown as open, for
IPv4 and IPv6. When bunny can't tell (not run as root), it says that instead of
guessing.

**Only one at a time.** When another one starts at boot already, bunny stops
and names it. Programs that write rules of their own (Docker, virtual
machines) aren't held back by ufw: the Guide says so plainly.

**The next ones, what's known so far:**

- **nftables:** Gentoo's service loads one saved file and writes it again when
  it stops (`SAVE_ON_STOP`), so rules put in by hand and bunny's would mix.
  bunny has to keep its rules in a table of its own. To work out first.
- **firewalld:** it thinks in zones (home, public), so the same `allow` has to
  say which zone it goes in. It has a tool for changing rules while it isn't
  running.

**Built in small steps,** each with its own tests: (1) the section is read and
checked, and `bunny plan` shows it; (2) turning ufw on and adding rules;
(3) taking rules away, undo and `bunny status`; (4) `bunny import` and the
Guide. Step 2 and later are a risky part (`tools/root-paths.list`), tested by
connecting from outside the VM.

**Later, not planned yet:** outgoing rules, rules per program, and bunny
writing the rules itself.

### Hardware: graphics cards and CPU features (current behaviour)

```toml
# hosts/laptop.toml
[hardware]
video_cards = ["intel", "nvidia"]   # Gentoo's VIDEO_CARDS
cpu_flags = ["aes", "avx", "avx2"]  # Gentoo's CPU_FLAGS_X86
```

- Decided November 2026 (for the G16): a small slice of "make.conf in
  bunny.toml", pulled forward. bunny doesn't use make.conf for these; it writes
  `*/* VIDEO_CARDS: -* …` and `*/* CPU_FLAGS_X86: …` lines (Gentoo's
  package.use USE_EXPAND syntax) at the top of its own `zz-bunny`, so a
  package's own `[pkg]` flags still win.
- `video_cards` is the whole list (`-*` first, like Gentoo's NVIDIA guide);
  `cpu_flags` adds to the profile's defaults, like `cpuid2cpuflags` output.
  Either one left out isn't managed. It belongs in the host file (it differs
  per computer); the host file's value wins per setting.
- The plan compares with what every package.use file's `*/*` lines add up
  to; a change is a "hardware change" (shown, counted by `status` and
  `diff`, and it makes the switch run emerge with `--newuse` and depclean).
  Lines of the user's own stay in `00-bunny-kept` unless `[hardware]` sets
  everything they set. The resolver ignores `*/*` lines (they aren't one
  package's flags).
- `bunny hardware` (read only) suggests values: graphics from `lspci -nn`
  (falling back to `/sys/class/drm/card*/device/`), CPU features from
  `cpuid2cpuflags` if installed. `bunny import` reads the package.use lines
  into `[hardware]` and suggests make.conf's as comments.
  An NVIDIA card's PCI id also says which driver still works with it (580
  is the last for cards from before the GTX 16 series); the Guide has the
  steps, because bunny.toml has no setting to hold back a version yet.
- Cost, said in the plan and the Guide: these are USE flags, so values that
  differ from what Gentoo's binary packages were built with make those
  packages compile.
- Later: `cpu_flags = "auto"`, and recording effective USE flags in the lock.

### Compiling: make.conf in bunny.toml, parts 1 to 3 (current behaviour)

```toml
# hosts/laptop.toml
[build]
makeopts = "-j8"                     # MAKEOPTS
cflags = "-march=native -O2 -pipe"   # CFLAGS, CXXFLAGS, FCFLAGS, FFLAGS
use = ["wayland", "-X"]              # USE (usually in the main config)
```

- **A block, not the whole file.** make.conf holds lines bunny doesn't
  manage (and the ones `bunny install` adds), so bunny writes only its own
  marked block at the end, like `[boot] kernel_options` in
  `/etc/default/grub`; the last assignment wins in Portage. When make.conf is
  a folder, the block is `zz-bunny` in it. Chosen over generating the whole
  file (it would lose comments and settings bunny doesn't know) and over a
  `source`d file (one more place to look).
- **Compared by value, not by who wrote it** (`make_conf.rs` reads
  assignments, quotes and `${VAR}` the way Portage's `getconfig` does;
  `source` isn't followed). make.conf already saying the same is no change,
  so a fresh `bunny import` plans nothing. A hand edit that changes the value
  shows in the plan.
- Written after the snapshot and before emerge, so the same switch compiles
  with it; a cancelled or refused switch puts the file back. A make.conf
  that isn't UTF-8 stops the switch, untouched.
- **Nothing is rebuilt, and prebuilt packages are still used.** Portage
  neither rebuilds for `CFLAGS` nor compares them when choosing a binary
  package, so a `[build]` change alone doesn't run emerge. `prebuilt = false`
  is the per-package way to compile with your own options. (The recipe hash
  planned under "Builds and binaries" would change that.)
- Strings, not lists: they're copied from guides and passed on as they are.
  Quotes, `$`, backquotes and backslashes are refused, since the value sits
  in double quotes in a file Portage (and shells) read.
- **Global USE flags (part 2) do rebuild.** `use` is the whole list, like
  make.conf's `USE=` (written after the user's own line, so it replaces
  it; the profile's flags still come first and `[pkg] use` still wins). A
  list, unlike the strings above, to match `[pkg] use`. Compared as a set
  (order and repeats don't count). A change makes the switch run emerge
  with `--newuse` and depclean, like a `[hardware]` change.
- **The plan says how much** (`make_conf::rebuilds`): installed packages
  whose `IUSE` has a flag whose state changes and whose recorded `USE`
  says the other way; a flag taken out of the list goes back to the
  package's `IUSE` default. An estimate (the profile and `[pkg] use` can
  decide otherwise), shown as "About N installed packages will be rebuilt
  to match", with up to six names, and the cost: Gentoo's binary packages
  are built with its defaults, so these compile here, now and at every
  update. Asking Portage (the helper's `--pretend`) would be exact but
  slow; the plan stays quick and read-only.
- Refused in `use`: `-*` (it turns off every profile flag; import leaves
  such a line in make.conf and says so), anything that isn't a flag name,
  a flag both on and off, and `video_cards_*` / `cpu_flags_*`, which belong
  in `[hardware]`.
- **Part 3a: `languages` (`L10N`) and `rustflags` (`RUSTFLAGS`).**
  Languages are a list compared as a set and rebuild the packages that have
  a language that changes (`l10n_*` flags, estimated like global USE);
  `RUSTFLAGS` is a string like `CFLAGS` and rebuilds nothing.
- **Part 3b: `features` (`FEATURES`).** A list like `use`: on or off
  (`"-news"`), the whole list (bunny's line comes last, so it replaces the
  user's line; Portage's own defaults from make.globals still come first),
  compared as a set. `-*` (it would turn off the sandbox), names that aren't
  lower-case feature names, and a feature both on and off are refused.
  Nothing is rebuilt and emerge doesn't run for it alone. Chosen over
  "bunny keeps `getbinpkg` unless asked", which would make the list mean
  something other than what make.conf says: instead **the plan says so
  loudly** when `getbinpkg` goes ("Prebuilt packages: OFF", with the fix),
  quietly when it's turned off with `"-getbinpkg"`, and also when prebuilt
  packages start or stop being checked for Gentoo's signature
  (`binpkg-request-signature`). `bunny import` leaves out exactly what `bunny
  install` writes (`getbinpkg binpkg-request-signature`), like Gentoo's
  `-O2 -pipe`.

### Profiles (current behaviour)

`[system] profile = "minimal" | "desktop"` (decided November 26–28, 2026):
Gentoo's plain profile (`default/linux/<arch>/<release>`) or its desktop
profile (`…/desktop`), switched by pointing `/etc/portage/make.profile` at
the other one, keeping the architecture, release and the link's style.
Gentoo's binhost prebuilds for both. The switch changes the link after the
snapshot and before the package files (so emerge plans with the new
defaults), keeps the old target in the backup folder, and a cancelled
switch puts it back. Not set: the profile is left as it is. Any other
profile (hardened, plasma, systemd, no-multilib, …) is left alone with a
note: bunny only switches between these two, for now. New installs write
`profile = "minimal"`; `bunny import` records the current one when it's
one of the two. A desktop works from either (the resolver); "desktop"
just needs fewer settings. Bunny's own profiles are fork step 3.

**Install-time and switchable profiles** (decided December 15, 2026, from
Gentoo's list of stage archives). Some choices can change on an installed
system, some can't, and bunny treats the second kind like disk encryption:
chosen at install, and `bunny check` refuses a later change with the reason.

| Gentoo stage / profile | Bunny | Change later? |
|---|---|---|
| plain, desktop | `minimal`, `desktop` today | Yes |
| systemd variants | When systemd arrives | No |
| no-multilib | Planned (no Steam; the plan says so) | No (Gentoo doesn't support it either way) |
| hardened | Planned | Yes, with a big rebuild |
| hardened/SELinux | Planned, permissive first | Yes, relabels the whole disk |
| musl, hardened musl | Planned, supported by contributors (few prebuilt packages) | No |
| LLVM, musl + LLVM | Not offered: Gentoo calls them experimental, and libc++ doesn't mix with other stages. Clang as the compiler is a separate `[build]` setting | No |
| x32 | Not offered (rarely needed) | No |
| split-usr | Not offered (the old layout; Bunny uses merged /usr) | No |

"Not offered" means the installer doesn't make it and bunny doesn't test
it. The Guide's "Choosing your base" page still explains every one of them
and why (principle 8: people who want one can still build it by hand).

### Init systems

- **OpenRC is the default and the only init system in v1.**
- Services are listed by plain name and translated by bunny.
- Rust code talks to the init system through one interface (enable, disable,
  start, stop, status) so systemd can be added later as a second implementation.
- The init system is chosen at install time, never switched later.
- **After 0.1 (decided November 22, 2026):** OpenRC stays the only one the
  maintainer works on. systemd is the likely second, only if it turns out
  easy to add (Gentoo supports it officially). Others (dinit, runit, s6) are
  left to contributors, who add them as a new `InitSystem` implementation.

**Software that needs systemd is skipped on OpenRC (decided December 16,
2026; the explanation and the resolver's part are built, the mask and
installing the rest of the request are planned).** On an OpenRC system bunny never installs systemd to make a
package work. A package that only works with systemd is left out, said
plainly, and everything else still installs. The rule follows the init
system, not a blanket ban, so a future systemd install isn't touched by it.

- **Why it's needed:** on OpenRC, udev and tmpfiles come from
  `sys-apps/systemd-utils`, which can't sit next to `sys-apps/systemd`. A
  package that hard-depends on systemd already fails today, but as a
  "blocked packages" wall from emerge that doesn't say why.
- **The mask:** while `init = "openrc"`, bunny writes `sys-apps/systemd` to
  `package.mask/zz-bunny` (shown in `plan` like its other files). Nothing
  can pull it in, and when something tries, bunny's explanation says so:
  "cosmic-session needs systemd, which this system doesn't use (it runs
  OpenRC), so it was left out. Everything else was installed." A failed
  `bunny add` for that package keeps the rest of the request, as `--keep-going`
  already does.
- **The resolver never turns `systemd` on.** Many packages have an optional
  `systemd` USE flag (off on OpenRC profiles). When the resolver settles
  flags in one go it keeps `systemd` off and picks the `elogind` side of any
  either-or, without asking. elogind answers the "logind" D-Bus calls most
  desktop apps make, so for them nothing is missing.
- **When the ebuild is wrong, not the app:** sometimes an overlay's ebuild
  lists systemd as required when the program runs fine without it. Then the
  fix is an OpenRC-friendly copy of that one ebuild in `::bunny` (with a
  comment linking the upstream report), never lifting the mask.
- **Guide:** a short "Software that needs systemd" box on the "Install a
  program" page: what the message means, how to check a package
  (`equery depgraph`, or the ebuild's dependencies on packages.gentoo.org),
  and that GNOME is the big example (see "Desktop").

## Packages and apps

1. **Portage + binhost** for the base system.
2. **`::bunny` overlay** (separate repo, ebuilds licensed GPL-2) for Quickshell,
   MangoWM, themes and bunny itself. Live (`-9999`) ebuilds cover "install
   straight from git", instead of pkgit, which installs files Portage can't
   track.
3. **Flatpak** for large GUI apps.

**Flatpak in bunny.toml (designed December 15, 2026; `apps` and `remotes` built
December 16: plan, check and switch; updates, the lock, import and the portal
warning still to come).**

```toml
[flatpak]
apps = ["org.videolan.VLC", "com.valvesoftware.Steam"]
# remotes = { flathub = "https://dl.flathub.org/repo/flathub.flatpakrepo" }   (the default)
```

- **System-wide, convergent.** bunny runs as root and installs to
  `/var/lib/flatpak` (`flatpak install --system --noninteractive`). It only
  installs and removes the apps it lists (removing asks, like packages);
  apps you install yourself, and every `--user` app in your home folder, are
  left alone. A non-empty `apps` adds `sys-apps/flatpak` (stable 1.18.x on
  amd64; Polkit isn't needed, since bunny installs as root) and the Flathub
  remote (`remote-add --if-not-exists`).
  - **As built (December 16):** "installed" means `/var/lib/flatpak/app/<ID>/current`
    exists and remotes are read from `/var/lib/flatpak/repo/config`, so the
    plan works on a fake root and without root. bunny records the apps it
    installed in `/var/lib/bunny/flatpak-apps` (inside `@`, so it rolls back
    with the apps) and removes only those; an app you installed yourself
    stays yours even after you list it. The switch runs Flatpak after the
    packages are installed and before the cleanup (which takes Flatpak away
    when `apps` empties; the plan warns when your own apps still need it).
    Failures are notes, never a stop. Setting `remotes` replaces Flathub;
    apps come from `flathub` when it's listed, otherwise the first remote by
    name (a remote per app can come with the outside-the-config item). A
    remote that leaves the list stays on the system. On a test root the
    commands are printed with `FLATPAK_SYSTEM_DIR` pointing inside it.
- **Undo includes them.** `/var/lib/flatpak` is inside `@` (it isn't one of
  the layout's own subvolumes), so a generation holds the Flatpak apps as
  they were and a rollback puts them back with everything else, as "every
  change is undoable as a whole" promises. The cost is space: an old
  generation keeps old runtimes alive until it's cleaned, which auto clean
  (`[generations] keep`) bounds. Said plainly in the Guide.
- **Updates only with `bunny update`.** Flatpak's own update timer is
  systemd-only; on Bunny nothing changes behind your back, so `bunny update`
  runs `flatpak update --system --noninteractive` after Portage, and
  `bunny.lock` records each app's commit (`flatpak list --system --app
  --columns=application,active`). `bunny status`/`diff` show drift. A switch
  doesn't downgrade an app to the locked commit by itself: Flathub doesn't
  keep every old build, so the lock records, and says so, rather than
  promising a pin. (Pinning, `flatpak update --commit`, can come later.)
- **What a desktop needs.** Flatpak pulls in `xdg-desktop-portal`; apps'
  file pickers and screen sharing also need a backend (gtk, kde or
  hyprland), which the desktop recipes add. `bunny plan` warns when a
  `[flatpak]` list exists and no backend is installed. `[desktop] wayland`
  already turns on D-Bus and elogind.
- **Apps installed outside the config** (decided December 15, 2026: "a
  serious thing"; some developers offer their own Flatpak file or
  repository on their website instead of Flathub). Never removed for not
  being in `apps` (principle 8: bunny steps aside and says so). bunny looks
  at where each one came from (`flatpak list --system --app
  --columns=application,origin` and the remote's address) and tells them
  apart:
  - **From a remote in the config** (Flathub by default): managed as above.
  - **From the developer's own repository** (a `.flatpakref` or
    `.flatpakrepo` file adds a remote with a real address): `bunny status`
    lists it as installed outside the config and offers to add the remote
    to `[flatpak] remotes` and the app to `apps`, with the same trust
    warning as adding a Gentoo repository. Then it updates with `bunny
    update` and comes back on a reinstall or another computer.
  - **From a bundle file** (`flatpak install something.flatpak`): it can't
    be reproduced from the config, since the file is just sitting in your
    Downloads, and often nothing updates it. bunny can't fix that, so it
    says so plainly, in `bunny status` and when importing: "This app was
    installed from a file. It won't update unless its maker set up a
    repository, and installing from your config won't bring it back. Keep
    the file, or ask the maker whether they have a repository." `bunny
    import` lists these in a comment instead of `apps` (they'd fail to
    install anywhere else). If the bundle's remote does have an address,
    it's treated like the developer's-own-repository case.
  - **As built (December 17, first part):** `bunny status` shows a `·
    Flatpak` line (information, never a problem) listing the system-wide
    apps that aren't in `apps` and that bunny didn't install. The origin
    is read from files, so it works on a fake root and without root: the
    first field of the deployment's `deploy` file (`app/<ID>/current/
    active/deploy`, a GVariant whose first string is the remote's name),
    or else the one remote whose `repo/refs/remotes/<remote>/app/<ID>`
    exists; the address is `url=` in that remote's `repo/config` section.
    A bundle's remote (Flatpak names it `<file>-origin`) has an empty
    `url=`. Apps from the config's source remote get one command, `bunny
    add --flatpak <IDs>` (new: adds IDs to `[flatpak] apps`, making the
    section, then switches; an installed app isn't downloaded and stays
    the user's, so it's never removed). The others get a plain sentence:
    a bundle (can't be kept, as above), a `file://` folder, a maker's
    repository (can't be kept *yet*: one remote per config for now, so
    adopting needs a remote per app, still to do; also, a remote's
    `repo/config` keeps the repository's address but not the
    `.flatpakrepo` file that carries its signing key (checked with Flatpak
    1.14), so adopting must ask
    for that file's address), or unknown. `bunny add --flatpak` refuses
    those with the same sentence. Still to do: the `import` comment.
  - Undo still covers all of them, since system-wide Flatpaks live in `@`.
    `--user` installs in your home folder are outside bunny entirely, and
    the Guide says so.
  - **AppImages have the same problem** (a file, updated only if the app
    updates itself): the Guide's "Software that isn't in Gentoo" page says
    so, and suggests keeping them in one folder you back up.
- **Later:** permission overrides (`[flatpak.overrides."org.x.Y"]`, written
  with `flatpak override --system`), per-user apps with the planned
  `[users]`.

**Current behaviour (repositories and testing versions, November 2026):**
`repositories = ["guru"]` in `bunny.toml` names repositories from Gentoo's
list (`api.gentoo.org/overlays/repositories.xml`). A switch writes
`repos.conf/bunny-<name>.conf` (git, auto-sync) and runs `emaint sync` right
after the snapshot, then checks packages; repositories set up outside bunny
are reported, not touched. `"bunny"` (Bunny Linux's own overlay,
`bunny-overlay`) is built in: bunny knows its git address, so it needs no
lookup and gets no trust warning. The starter config from `bunny install`
lists it and `sys-apps/bunny-release` (Bunny Linux's `/etc/os-release` and
fastfetch logo); the first switch inside the new system installs it, since
the install script's own emerge only sees Gentoo's tree. `[pkg] keywords` go in
`package.accept_keywords/zz-bunny`. `[pkg] license` and `[system] licenses`
go in `package.license/zz-bunny` (the system-wide list as a `*/* -* …` line,
so make.conf, where `bunny install` writes the install's answer, is never
changed).

**Two software questions at install (decided December 13, 2026: a must in
every way of installing; current behaviour from December 15).** The terminal
installer asks, after the keyboard layout, which licences may be installed
(1 free software only, 2 free software and firmware (recommended), 3
everything) and how programs are installed (1 Gentoo's ready-made packages,
recommended, minutes; 2 compile everything on this computer, tuned to its
CPU, hours). `--licenses free|firmware|all` and `--compile-all` answer them;
`--yes` takes the recommended answers; `--recommended` (about the disk) still
asks them. They're asked only for the starter config: your own `--config`
already says both. Both apply from the very first package: make.conf gets
`ACCEPT_LICENSE` from the answer, and for compiling `CFLAGS` (and C++,
Fortran) `-march=native -O2 -pipe` and `FEATURES="-getbinpkg"`; the kernel is
then `gentoo-kernel` instead of `gentoo-kernel-bin`. "Free software only"
leaves `linux-firmware` out of the host file. In the config: `[system]
licenses` in `bunny.toml` (always written, with a comment listing the three
values), and for compiling a `[build]` section in the host file (`cflags`,
and `features` without `getbinpkg`, which is what keeps bunny compiling; the
plan says so if it changes). The graphical installer gets the same two
choices on its Advanced panel (0.3); until then it installs with the
recommended answers.

**Config first, then install (decided December 12, current behaviour from
December 15).** `bunny install --new-config FILE` asks the starter questions
(user, computer name, the two software questions), writes FILE (with
`[build]` in it when compiling everything, since there's no host file yet),
opens it (`--editor nano|vim`, else `$EDITOR`, else nano) and checks it on
close; no disk, no root, never over an existing file. `bunny install --config
FILE` (or a repository) is followed from the very first package:
`install::software::from_config` reads `[system] licenses`, `[build]`
(compiling when `features` leaves out `getbinpkg`; `cflags`) and which dist
kernel it lists, and the install's make.conf and boot packages use that
instead of the answers. `--edit` with the starter config now opens it right
after the questions, before anything is installed (written to a temporary
file and installed as if given with `--config`); with your own `--config` it
still opens after the base system, before the first switch. A mistake left
after editing asks "Edit it again?", and no does what the question says
(December 21, roadmap fix 34): before the install (`--new-config`, the
early `--edit`) it stops with the file as you saved it and nothing erased;
inside the new system it puts back the config as it was before the edit
(checked then), saves the edits as `bunny.toml.edited`, and the install
goes on with the first switch. Ctrl+C or no input at that question counts
as no. Still to do: the
hardware filled in (graphics card, CPU flags) and the disk settings from the
config (that's `[disk]`, phase 7). `bunny add` never adds a
repository on its own guess (decided December 13, 2026: it used to offer
GURU for Mango and hyproverlay for Hyprland); adding one is the user's
choice in `repositories`, guided by the Guide's "Add a repository". When a
package isn't found, bunny points there. A search across Gentoo's
repository list that asks first is planned. Custom repository
addresses (not in Gentoo's list) are later work.

### Relationship to Gentoo (towards a fork, one step at a time)

Decided November 2026. Today Bunny Linux is a **Gentoo-based distribution**:
it uses Portage and the `::gentoo` tree as they are, and adds the `::bunny`
overlay, defaults and the `bunny` tool. The maintainer wants it to become a
**real fork** over time, slowly. A fork here means Bunny Linux publishes its
own package tree, and users sync from that tree instead of from Gentoo's.

The model is **ChromeOS**, which is a working Portage-based fork. It keeps two
kinds of packages apart: unchanged copies of Gentoo ebuilds (its
`portage-stable`) and the ones it has changed (its `chromiumos-overlay`).
Gentoo stays the upstream, and changes come in on purpose, not by accident.
The opposite example is **Funtoo**, which carried its own changes to much of
the tree and has since wound down, largely because a small team couldn't keep
up with it.

**What Bunny Linux would own, step by step:**

1. **An overrides list.** Every ebuild in `::bunny` that has the same name as
   one in `::gentoo` gets a line in the overlay's `OVERRIDES.md` explaining
   why, with a check that fails when one is missing. This is how
   drifting into a fork stays visible.
2. **The Bunny tree.** The tested weekly baseline (phase 6) publishes its tree
   snapshot as a git repository (`bunny-tree`): `::gentoo` at the tested
   commit, plus an archive of every ebuild that a published lock still uses.
   This also fixes the lockfile's known limit (a locked version that Gentoo
   removed can't be reinstalled). Users can still switch back to plain
   `::gentoo` at any time.
3. **Bunny profiles.** `bunny:default/linux/amd64/…/desktop` and friends,
   inheriting Gentoo's profiles, so Bunny Linux's defaults (USE flags,
   OpenRC, the look) come from the profile instead of each machine's config.
4. **A patch queue.** Changes to Gentoo packages that Bunny Linux needs (for
   example a quiet boot in OpenRC) live as small patches applied on top of
   each weekly snapshot, and are re-applied by a bot. Anything that isn't
   Bunny-specific is sent to Gentoo first ("upstream first").
5. **The Bunny tree is the only tree.** Users' systems sync only from
   `bunny-tree`; a bot merges from Gentoo weekly, and the tested baseline is
   what ships. Bunny Linux builds every binary it ships and publishes its own
   advisories (taken from Gentoo's GLSAs, plus its own patches). **This is
   the point where Bunny Linux is a fork.**
6. **Portage-free systems and an own solver** (see "Ideas for later").

**Rules that keep it manageable:**

- Each step is optional and reversible until step 5. Step 5 needs the
  maintainer's explicit go-ahead, and only once the project has the people
  and support to carry it (contributors, and something to run its build
  servers on). Decided November 23, 2026: steps 1 to 4 are what matter;
  step 5 is welcome someday, with time, if the project grows. Until then
  Bunny Linux is a personal project shared with anyone who finds it worth
  their time, and Gentoo does the heavy lifting.
- Upstream first: fix things in Gentoo when the fix isn't Bunny-specific.
- Keep the patch queue short. If it grows past what a bot can re-apply
  weekly without help, stop and rethink before adding more.
- Security updates keep flowing at Gentoo's speed: the weekly merge never
  waits on Bunny Linux's own changes.

## Desktop

Decided November 2026. The installer offers, in this order:

1. **Bunny Desktop** (the selling point, recommended): Binky, Bunny Linux's
   own shell, on **Mango or Hyprland** (the installer asks which). It works
   like a full desktop (settings, app launcher, notifications, file and
   Wi-Fi panels), so someone who never wants to open a terminal doesn't
   have to.
2. **KDE Plasma**: a full, familiar desktop (works on OpenRC with elogind).
3. **Xfce**: light and classic.
4. **Hyprland, set it up yourself**: plain Hyprland and a terminal.
5. **MangoWM, set it up yourself.**
6. **No desktop**: terminal only.

**For now, KDE Plasma is the default (decided December 5, 2026)**, with
Hyprland (set it up yourself, with a working starter config) and "No desktop"
as the other choices from alpha on (December 11). Bunny
Desktop and its island (Binky) come in a version after 0.2 (decided December
12: 0.2 is the desktop choice, the boot animation, the installer's look and a
refined manual install), together with the login screen; until then the installer recommends KDE Plasma, and "No desktop"
stays available. Plasma comes from Gentoo's prebuilt packages over the
network during the install, so the live USB doesn't grow. The boot
animation (Plymouth) stays a priority: it's the first thing everyone sees,
whatever desktop they pick.

**Binky and both compositors (decided December 14, 2026).** Binky is
written in Rust (iced on a Wayland layer-shell surface), not Quickshell, and
lives in its own repo, `bunny-linux/binky` (GPL-3.0). It supports Mango and
Hyprland equally, because neither clearly wins:

- *Mango* (GURU): small, builds in seconds, built on wlroots so standard
  tools work, and what the maintainer uses daily. Young project, small
  community, little funding.
- *Hyprland* (hyproverlay; dropped from ::gentoo in 2026): big community
  and ecosystem, and its lead developer is funded full-time for at least
  three years. Heavy to compile, has its own backend, and updates have often
  broken configs.

Everything Binky draws uses layer-shell, which both support. The few things
that need the compositor itself (workspaces, the active window, knowing a
game is fullscreen) go behind one small interface with a Mango version and a
Hyprland version, the same way OpenRC sits behind `InitSystem`. Mango gets
tested every day on the maintainer's desktop; Hyprland in a VM when a
compositor-specific feature changes. Binky never changes the system: it
reads bunny's status file (`/run/bunny/status`, format in Binky's
`docs/STATUS-FORMAT.md`), so bunny never depends on Binky and other bars
can show the same thing. Planned config: `[desktop] name = "bunny"` with
`compositor = "mango" | "hyprland"`.

GNOME leans heavily on systemd, so it isn't offered while OpenRC is the only
init system. Bunny Desktop is the one that gets the polish and testing;
the others are packaged and supported, the "set it up yourself" ones on
purpose bare. Config: `[desktop] name = "bunny" | "plasma" | "xfce" |
"hyprland" | "mango" | "none"`, `accent = "#…"`.

**COSMIC's apps without COSMIC (decided December 16, 2026; planned for 0.3,
optional).** System76's COSMIC desktop ships apps written in Rust
(libcosmic, on iced, the same toolkit as Binky) that also run outside
COSMIC, on Mango, Hyprland or Plasma. Bunny offers a few of them as an
optional set. It doesn't offer the COSMIC desktop itself. Only these apps:

| App | Why | Notes |
|---|---|---|
| COSMIC Store | A graphical store for Flatpak apps; nothing else in the plan covers that | See "With bunny's Flatpak list" below |
| COSMIC Files | A fast, modern file manager | Network shares need `gvfs` |
| COSMIC Terminal, Text Editor, Media Player | Match Files and the Store | Optional, one by one |

- **Not offered:** cosmic-session, cosmic-comp, cosmic-panel and the
  applets, cosmic-settings and cosmic-greeter. They're the desktop itself:
  they need COSMIC's compositor, lean on systemd (skipped on OpenRC, see
  "Init systems"), and would overlap with Binky's settings and greetd.
- **Where they come from:** a COSMIC overlay (fsvm88's `cosmic-overlay` is
  the one Gentoo's wiki points to), added by the user in `repositories`
  like any other (bunny never adds one on its own guess). If it isn't in
  Gentoo's repository list, this waits for custom repository addresses.
  Each app is checked on OpenRC before the Guide recommends it; an ebuild
  that wrongly requires systemd gets the `::bunny` copy described above.
- **They compile.** Overlay packages have no prebuilt copies on Gentoo's
  binhost, and these are large Rust builds, so every update compiles them.
  The plan's time estimate says so. A Bunny binhost would fix it, but
  that's the "too costly to promise yet" cache, so not before then.
- **The look:** libcosmic apps ignore GTK themes and read COSMIC's own
  theme settings (under `~/.config/cosmic`). Without cosmic-settings they
  use COSMIC's default look, which won't match GTK apps (Nemo with
  adw-gtk3). Binky (or the island) writes COSMIC's theme files whenever the
  accent or light/dark changes, so all apps follow one setting. Until
  then, the Guide says they'll look like COSMIC.
- **With bunny's Flatpak list:** apps installed from the Store are "installed
  outside the config", so `bunny status` lists them and offers to add them
  to `[flatpak] apps` (see "Flatpak in bunny.toml"). Still to check: whether
  the Store installs system-wide (needs Polkit for a normal user) or for the
  user only, and what it shows when Flathub is the only source (no Gentoo
  packages in it).
- **Config:** once package groups exist (0.2), a `cosmic-apps` group brings
  the set (its syntax comes with the groups design); single apps can still
  be listed by name. Tested in a Mango or Hyprland VM on the desktop.

**Current behaviour (`[desktop] wayland = true`, November 2026):** the base
a Wayland desktop needs on the minimal install, found in the dry run:
`sys-auth/pambase` and `sys-auth/seatd` with `USE=elogind` (logins register
with elogind, which makes `XDG_RUNTIME_DIR`; libseat asks elogind for the
seat), `sys-auth/elogind` and `sys-apps/dbus` in the world set, and the
`elogind` (boot runlevel) and `dbus` services. bunny adds them as if they
were in the file (`Config::use_flags`, `wanted_services`, `wanted_world`),
marks them "(from [desktop])" in `plan` and `diff`, and the user's own
`[pkg]` entry for one of those packages wins. After a switch that changes
pambase it says to log in again. The future `name` implies `wayland = true`
for the Wayland desktops.

Why per-package flags, not `USE="elogind"` in make.conf or Gentoo's desktop
profile: the profile (`targets/desktop`) turns on about 70 global flags
(`elogind` among `pulseaudio`, `cups`, `qt6`, `X`, …), and a global flag
rebuilds every installed package that has it; both are against the minimal
install. (bunny can manage global flags now, with `[build] use`, but
`[desktop]` doesn't use them, for the same reason.) Per-package flags change only what a
session needs, show up in `plan` like any other `[pkg]` setting, and leave
room for the user to override one. The cost: packages added later that
also have an `elogind` flag don't get it automatically; the list can grow
as real desktops need more (and `name = "plasma"` will bring its own).

**The one global flag: `wayland` (decided December 14, 2026, after the G16
with Hyprland).** Unlike `elogind`, Wayland support is needed by every app
that draws (Mesa, GTK, Qt, terminals), so a per-package list can't keep up:
kitty failed with "The DISPLAY environment variable is missing", then, built
with `wayland`, with "EGL: Failed to initialize" because Mesa lacked it too.
So `wayland = true` also adds `wayland` to the global USE flags
(`Config::wanted_build`, `Build::added_use`), with these rules:

- The user's own `[build] use` wins: `wayland` is appended to it unless the
  list names the flag (`"wayland"` or `"-wayland"`).
- Without a `[build] use` list, bunny's make.conf block says
  `USE="${USE} wayland"`, on top of make.conf's own line instead of
  replacing it (Portage expands `${USE}` to what make.conf said before the
  line), so a hand edit to that line keeps counting and nothing is copied
  out of it. The plan compares make.conf's own USE plus `wayland` with what
  make.conf says now; already on means no change and nothing written.
- With `[system] profile = "desktop"` nothing is added (that profile has it).
- The plan shows it as a `[build]` change marked "from [desktop]", with the
  usual rebuild estimate; `diff` suggests `"-wayland"` to match a system
  without it. Taking `wayland = true` out drops bunny's line like any other
  `[build]` setting.

`X`, `pipewire`, `dbus` and `vulkan` are not added: each desktop page
says when it needs them (a roadmap item checks them next).

## Look and feel

Decided November 2026. Mockups: "Bunny Linux: boot and installer mockups"
(claude.ai artifact), which covers the boot screens, installer and desktop.

The idea: Apple hides the system; Bunny Linux shows it calmly, and only when you
ask. The calm, centered, one-thing-at-a-time feel is kept. What's ours is
that your system is a readable file, every change is saved, and anything can
be undone, and the design says so.

- **Black and monochrome.** True black background (`#000000`), dark greys
  for surfaces (`#0B0B0D`, `#0D0D0F`, `#111113`), hairline borders
  (`#1C1C1F`, `#26262A`), warm white text (`#F2F1EE`), muted text
  (`#9A9AA0`), faint text (`#5C5C63`). No colored wallpapers behind the
  boot screens or installer. **The installer has the website's colours
  instead** (decided December 31, 2026): charcoal with lavender, and a light
  look. The start and the unlock screen stay black.
- **Color means something.** One accent, used sparingly: the focused window,
  the main button, the current item. Default is **Paper** (the off-white, so
  the default look is fully monochrome); choices are Amber `#F5B85C`, Mint
  `#8BE0C1`, Lilac `#C6B6FF`, Coral `#FF8E7A`. Status colors: amber for
  "needs attention", coral for "can't be undone". Not Apple blue.
- **Two type voices.** Geist for words; Geist Mono for anything that is
  "the system": file names, versions, times, config lines, key hints.
- **Centered by default, under the hood on request.** Screens are centered,
  one decision at a time. A `{ } bunny.toml` button (installer) or
  `{ } under the hood` (Settings) slides a panel in from the right showing
  the file your choices write, with the current change highlighted. It is
  never needed, and closed by default.
- **Undo is visible.** The boot menu, Settings → History and notifications
  ("Saved a version first, so you can go back. Undo") all show it.
- **Glass, barely.** Flat surfaces. A soft shadow only on things that float
  (menus, the launcher, notifications). No live blur needed anywhere, so the
  same look works in GRUB, Plymouth, the installer and the desktop.
- **Motion:** short and quiet (about 0.4 s, ease-out). Panels slide; nothing
  bounces.
- **Logo:** the placeholder bunny until a designer makes the real one.

### Staying light

The look must not cost speed. Targets (not yet measured):

- Bunny Desktop idle memory under 600 MB; Settings opens in under 300 ms.
- Power button to login screen under 10 seconds on an NVMe disk.
- Boot screens are static images plus one progress bar: no video, no blur.
- The shell is one Quickshell process; no background services that only
  exist to look nice.
- Every visual feature has an off switch in `[desktop]`, and the "set it up
  yourself" desktops ship none of it.

## Boot experience

```
power on → hidden GRUB (hold Esc for the Bunny Linux-themed menu)
         → Plymouth boot animation (Esc shows the kernel log)
         → password prompt inside Plymouth (if encrypted)
         → greetd + Quickshell greeter
```

- `quiet splash loglevel=3`, early KMS, and `GRUB_GFXPAYLOAD_LINUX=keep` for a
  flicker-free handoff.
- GRUB is the default loader with a real Bunny Linux theme, hidden by default.
- **Limine** is the other choice (`[boot] loader = "limine"`, chosen at install
  with `bunny install --loader limine`, kept in the host file; never switched
  on an installed system). Limine reads only FAT, and Bunny Linux's EFI
  partition is `/boot`, so the kernels are already where it can read them.
  bunny writes the whole menu, `/boot/limine/limine.conf` (found whether the
  computer starts Limine from its boot entry or the fallback path): the root
  options in its header (from the install), `[boot] kernel_options`, the
  newest kernel as "Bunny Linux" and older ones under "Other kernels". It's
  rewritten after each switch and, through
  `/etc/kernel/postinst.d/91-bunny-limine.install` (`bunny boot-menu`), after
  each kernel install; a menu with no kernel or no `root=` is never written.
  `[boot] other_starts` (menu name = firmware's name) adds a marked block
  under "Bunny Linux" with Limine's `efi_boot_entry` protocol: it sets the
  firmware's BootNext and restarts, rather than starting the other system's
  files itself. So that system's measured and signed chain has nothing of
  ours in it, which anti-cheats and BitLocker look at. bunny reads the
  firmware's list from efivarfs and leaves out a name that isn't in its
  order: Limine would only show an error for it. GRUB can't set BootNext, so
  `bunny check` refuses the setting there.
  "Undo the last change" and "Earlier versions" are a marked block at the
  end of the menu, built from the same generations as GRUB's. They start the
  copies `crates/bunny/src/kernels.rs` already keeps on a separate `/boot`
  (`/boot/bunny/files`, deduplicated, space-checked, pruned by clean), with
  the command line from the menu's own header (not `/proc/cmdline`, which is
  the live USB's during the install's first switch). A kernel install keeps
  the block; a switch writes it, an undo writes it without the undo entry,
  `bunny clean` refreshes it. BLAKE2B hashes only with `[boot] secure_boot`
  (`boot/limine_hashes.rs`): worked out each time the menu is written, for
  every kernel and startup image in it. A file of the main entries that can't
  be read keeps the old menu; a lost undo copy only goes without its hash.
  With them comes `hash_mismatch_panic: no`: Limine then asks before starting
  a file that changed, until the menu's own hash is locked into it, when it
  refuses whatever that line says. Once there are keys, the same write locks
  the menu into Limine (`boot/limine_lock.rs`): for each of its two copies a
  fresh program from the package, `limine enroll-config` with the menu's
  hash, then sbctl's signature, checked before anything moves. Each copy has
  its own `limine.conf` in its own folder, which Limine reads before
  `/limine/limine.conf`. Program and menu are two files and FAT can't swap
  both at once, so the old program is moved away first: a copy is whole or
  not there, and a firmware goes past one that isn't there, but not past a
  Limine that refuses its menu. The fallback copy is done first, and the
  next write puts a missing one back. A signed Limine without a lock is never
  on the partition in between, since it could be copied and would start any
  menu. A switch still refuses the setting with Limine (the roadmap's "Limine
  with Secure Boot" says what's missing).
- **The menu is grouped:** *Start* (Bunny Linux, Bunny Linux Gaming, other systems
  found), *Go back to* (recent generations named by what changed, e.g.
  "Before you added mpv · today 09:15", then "Earlier versions"), *Other*
  (firmware settings). A *History* timeline beside it shows each saved
  change. Starting an older version never deletes anything newer.
- **Loading screen:** black, the white logo, one thin progress line, and a
  faint "esc · details". Esc shows the startup log; a failed service gets a
  plain-English note under the log.

```toml
[boot]
loader = "grub"
menu = "hidden"        # "hidden" | "always" | "timeout"
theme = "bunny"
default = "last-used"
kernel_args = ["quiet", "splash"]
```

- **No text, start to finish (decided December 5, 2026)** for systems
  installed with the graphical installer: every moment that shows console
  text today shows the boot animation instead. Like a Mac, which goes
  quietly black when it shuts down and shows only its logo and a progress
  bar when it starts.
  - *Starting:* hidden GRUB menu → the logo and progress line (Plymouth)
    → the disk password asked inside the animation → the login screen
    (SDDM with KDE Plasma for now), with no flash of text in between.
  - *Restarting and shutting down:* the same black screen with the logo
    while services stop, then black. Plymouth's shutdown splash, started
    by OpenRC's shutdown (`sys-boot/plymouth-openrc-plugin`).
  - *After the graphical install:* "Restart" goes straight into the same
    black screen; the first start looks like every start after it.
  - *Updates that need a restart* (a new kernel) say so in words first;
    the restart itself looks the same.
  - Esc shows the text underneath at any point, and a failed service or
    a startup problem drops to the text with a plain-English note, never
    a frozen logo. The terminal installer and `[boot] splash = false`
    keep today's text, for people who want to see everything.
  - *Choices (maintainer, December 5):* the **bunny logo only** (no
    laptop maker's logo); while starting, a **small 2D bunny running**
    along a thin line, its place on the line showing how far start-up
    is (Plymouth learns how long a start takes); a plain progress line
    until the running bunny's frames exist, and a still logo if
    animation is turned off. At restart and shut-down the same bunny,
    then black. After the disk password: **straight to the desktop**
    when auto-login was chosen in the installer, otherwise the login
    screen.
  - *Chosen from the preview (December 5):* **starting** shows the logo
    with a thin progress line (140 px wide, 2 px tall, warm white on a
    dark grey track) and a faint `esc · details` at the bottom;
    **restarting and shutting down** show the logo with a small spinner
    and "Restarting…" / "Shutting down…", then fade to black; the **disk
    password** is a row of dots under the logo, one per character typed,
    with "Enter your password to unlock" beneath. The logo is a
    placeholder until the artist's. The running bunny comes later, as an
    optional touch drawn by Claude.
  - *The running bunny:* a short loop of frames (about 8 to 12), white
    on black, PNG, drawn at two sizes for normal and high-DPI screens.
    Plymouth's two-step theme plays frames and a progress value without
    scripts, so it stays light (no video).
  - Needs: early KMS (the graphics driver in the startup image, including
    Intel next to NVIDIA on hybrid laptops) and `vt.global_cursor_default=0`
    so the handoffs don't flicker; Plymouth's dracut module.

- **aarambh** (graphical UEFI menu) can become an option if it stays
  maintained or is forked. A Bunny Linux bootloader in Rust (`uefi` crate) is a
  long-term idea.

### Dual boot

- bunny detects Windows and other OSes itself.
- Detects BitLocker and stops before enrolling Secure Boot keys (key changes
  trigger BitLocker recovery).
- Always keeps Microsoft's keys when Windows is present.
- Clock fix: `[dualboot] clock = "windows-compatible"`.
- `keep_first = true` keeps Bunny Linux first in the boot order after Windows updates.
- Installer offers "Install alongside <the system it found>" (Windows, macOS
  on Intel Macs, another Linux, etc.), with safety checks for that system
  (for Windows: hibernation, Fast Startup, BitLocker).

## Disk layout

```
GPT
├─ EFI   2 GB  FAT32  bootloader + signed kernels (UKIs)
└─ LUKS2 (rest)
   └─ btrfs: @ (/), @home, @log, @cache, @build (/var/tmp/portage), @snapshots
```

- zstd compression, `noatime`, async discard.
- Swap: zram by default; `hibernate = true` creates an encrypted swapfile.
- ext4/xfs allowed, but generations need btrfs (bunny says so).

### Disks, swap and encryption: the plan (decided December 15, 2026)

Partitioning and encryption are the most painful part of installing Gentoo
by hand. Following principles 8 and 9:

**0.2: the Guide, two safety nets, and `[swap]`**
- **Guide pages**, each one path (the page rules in CLAUDE.md):
  "Encryption, explained" (what LUKS is, the pieces that must agree: the
  kernel option, the startup image's unlock module, crypttab for extra
  disks, fstab and the UUIDs; how they connect; changing the password and
  backing up the header with `cryptsetup` itself), "Partitioning by hand"
  with `bunny install --mounted` (encrypted and not encrypted, each its own
  full recipe), and "Choosing your base" (the profiles table above).
- **Password test before restarting:** the installer unlocks the new disk
  once with the password just typed (`cryptsetup open --test-passphrase`)
  before the first restart, so a typo or the wrong keyboard layout is
  caught while it can still be fixed.
- **A recovery key** (like FileVault): at install, a second LUKS key slot
  with a random line of words, shown once, to write down. A forgotten
  password no longer means wiping the computer. Never stored by bunny.
- **`[swap]` in bunny.toml** (zram size or off, a swapfile and its size,
  hibernation), applied by `bunny apply`, since all of it is safe to change.

**0.3: `[disk]`, with the graphical installer and ugrd**
- **One `[disk]` section that does what NixOS's disko and
  `hardware-configuration.nix` do together.** It lives in the computer's
  host file (disks differ per computer); `device = "ask"` lets the same
  file reinstall on new hardware. The installer writes it (replacing
  today's `[machine]` record), so you see exactly what was made.
- At install it partitions, encrypts and makes the subvolumes. After
  install it keeps working: it replaces hand-edited fstab (mounts, mount
  options, a second data disk: the planned `[mounts]` becomes part of it),
  adds new subvolumes (non-destructive), can mark a subvolume
  `rollback = false`, and keeps the encryption pieces in agreement on every
  apply; `bunny status` checks the whole unlock chain. Only destructive
  parts (partition sizes, encryption on or off, wiping) stay install-only,
  and bunny says "that changes at the next install".
- The password never goes in the file.
- **ugrd** as the initramfs choice comes in 0.3 too, since it touches the
  same unlock chain (see the roadmap's "Initramfs choice").

**Later or maybe never**
- `bunny disk` commands (password, recovery key, header backup, status):
  only if people find the Guide's `cryptsetup` steps hard.
- TPM unlock (with the password kept as a fallback): after Secure Boot.
- Encrypting an existing install in place: not planned. One power cut
  midway can lose the disk; reinstalling from your config is safer.

## Secure Boot and gaming

- `secure_boot = true`: bunny checks firmware Setup Mode, creates and enrolls
  keys with `sbctl` (keeping Microsoft's keys), and signs kernels and modules on
  every update.
- Disk unlock can later use the TPM.
- **Today (December 15, 2026):** `bunny status` shows a "Secure Boot" line
  read from the firmware's EFI variables (`SecureBoot`, `SetupMode`) and
  whether sbctl has made keys. Information only: off is never a problem mark.
  The one exception (fix 14, December 23): with Secure Boot on and your
  certificate in the firmware's db, a `/boot/vmlinuz-*` not signed with
  your key makes the line a ⚠ naming each such kernel, with `sbctl sign -s`
  for each (the firmware won't start it). Off, or with someone else's keys,
  bunny doesn't look. A Bunny install's /boot is root's only, so as your
  user the ✓ line says the kernels weren't checked and gives `doas bunny
  status`, rather than let the ✓ imply they were.
  With Limine (December 29) none of that applies: Limine loads the kernels
  without asking the firmware, and bunny refuses `secure_boot = true`. So
  status looks at no kernel, doesn't suggest the setting, and says under
  "on" that only Limine itself is checked. The config's `loader` decides
  which it is, because Limine's menu can only be read as root.
  Since December 30 status does look at Limine's two copies on the EFI
  partition, the files the firmware checks: one not signed with your key is
  a ⚠, by the same rules as a kernel with GRUB. Another program in the
  fallback place is left out.
- **Part 1, built December 15 (GRUB, VM-tested):** `[boot] secure_boot = true`
  (main config or host file; the host file's wins) adds `app-crypt/sbctl`
  to the world set and `secureboot` to the global USE flags. A switch makes
  the keys first (step 3b: `emerge -1 sbctl` if needed, `sbctl create-keys`)
  so the kernel it installs is signed. GRUB copies that aren't signed yet
  (a PE certificate table, `secureboot::is_signed`), and every GRUB update,
  get `grub-install --disable-shim-lock --modules="…"` (`GRUB_MODULES`) and
  `sbctl sign -s`. `bunny secure-boot enroll` checks Setup Mode and that
  GRUB and the newest kernel are signed, previews, asks, and runs `sbctl
  enroll-keys --microsoft` (with `--root`, inside that system), with
  `--custom` when you added certificates of your own to sbctl (the Fortnite
  page adds CachyOS's; without it that start would stop working). Limine is
  refused for now (one signed by hand is kept signed when Limine is
  updated: `apply/limine_code.rs`); older kernels, the undo copies and NVIDIA's module
  aren't signed yet (part 2).
- **Plan for turning it on** (researched December 15). Turning
  Secure Boot on can leave a computer that won't start, so each step is
  previewed, checked, and tested in the VM first (OVMF with Secure Boot in
  Setup Mode: `tools/bunny-vm.sh reset-keys`):
  1. `secure_boot = true` under `[boot]` in the **host file** (a per-computer
     choice: it depends on that computer's firmware).
  2. bunny adds `app-crypt/sbctl` and runs `sbctl create-keys`. The keys stay
     in `/var/lib/sbctl/keys` (root only), never in `/etc/bunny` or git.
  3. Signing uses Gentoo's own mechanism: the global `secureboot` USE flag.
     Gentoo's `secureboot.eclass` uses sbctl's db key by itself when
     `SECUREBOOT_SIGN_KEY` isn't set, and distribution kernels built here
     sign themselves with it. It doesn't sign files from a ready-made
     (binary) package: those keep the signature they were built with, which
     the firmware refuses. So after the install step bunny signs every
     `/boot/vmlinuz-*` not signed with *your* key (`sbctl sign -s`).
     "Signed with your key" means the signature names your db certificate's
     issuer and serial number, not only that a signature exists (found by
     the first VM boot with Secure Boot on, December 16). GRUB is the
     exception: its EFI file is made by
     `grub-install`, not by the package. bunny already re-runs `grub-install`
     when GRUB updates; with Secure Boot it adds `--disable-shim-lock`
     (no Shim; GRUB then can't load modules from the disk, so they're
     built in) and signs the
     result with `sbctl sign -s` so later updates keep it signed. The
     generations' kernel copies on `/boot` are signed too, so rollback keeps
     working.
     **GRUB without Shim needs a TPM:** under Secure Boot, GRUB 2.12's
     lockdown hands the kernel to a verifier, and without Shim the only one
     is the TPM module (which then lets the firmware check the kernel's
     signature). With no TPM, every kernel is refused ("verification
     requested but nobody cares"; tested in QEMU, December 16). Enroll
     refuses on a computer without a TPM. Limine or a UKI won't need one.
  4. Enrolling needs Setup Mode, which only the firmware can enter: bunny
     says how, then checks `sbctl verify` shows every boot file signed,
     shows what it will enroll, asks, and runs `sbctl enroll-keys
     --microsoft` (Microsoft's keys are kept: GPUs' firmware and Windows
     need them). Then it says to turn Secure Boot on in the firmware.
  5. Out-of-tree modules (NVIDIA): `modules-sign` with `MODULES_SIGN_KEY`
     pointing at sbctl's key; to be tested on the G16 before it's offered.
  6. What it doesn't protect, said plainly in the Guide: the firmware checks
     the kernel's signature, nothing checks the initramfs or the kernel's command line
     (a UKI would; that comes with systemd-boot/Limine).
  7. Recovery is always the same: turn Secure Boot off in the firmware.
- **Gaming kernel from the start:** two boot entries, "Bunny Linux" (your own
  kernel and keys) and "Bunny Linux Gaming" (prebuilt, centrally signed, with
  lockdown, IOMMU and BPF LSM). Same system and home.
- Epic's EAC Linux v2 (announced October 2026) requires a kernel signed with
  well-known keys, TPM 2.0, Secure Boot, measured boot, IOMMU, lockdown
  (integrity), kexec disabled and BPF LSM. Being trusted needs Epic to accept
  Bunny Linux's key and likely a Microsoft-signed shim. Long-term, outside our
  control. `bunny doctor gaming` checks the requirements meanwhile.

## Installer

- The USB boots straight into one fullscreen installer, with no desktop behind it.
- UI toolkit: **Slint** (Rust, draws directly to the screen via `linuxkms`, no
  compositor, software-render fallback). Plain Qt Quick is the fallback choice.
- The installer only writes a `bunny.toml`; `bunny install` does the work.
- **Current behaviour (part 1):** `crates/bunny-installer`, Slint with the
  software renderer (works without a GPU), `linuxkms` on the USB and
  `winit` in a window for `--demo`. Screens: welcome (or "use the terminal
  instead") → disk (from `bunny install --list-disks`) → setup (Recommended,
  or choose encryption and swap) → account → password (short: a warning,
  not a refusal) → review (bunny's own preview from a dry run with the
  answers, which also checks them; type the disk's name) → installing
  (bunny's `==>` steps as they start, the full output behind "Show the
  details") → done (Restart) or stopped (Back). It decides nothing: it
  builds `bunny install --yes --disk … --user … --password-stdin` and shows
  what bunny prints. Not yet: the step counter and top bar, Utilities, the
  map, the `bunny.toml` panel, the desktop choice, Wi-Fi.
- **Layout (gone through again December 31, 2026; the parts are in the
  roadmap, "Graphical installer: next parts"):** not the sidebar-and-steps
  layout most Linux installers share. One full screen, **one question at a
  time**, a big title, a line of explanation, the choice, and Back / Continue.
  A line along the bottom shows the steps, and the same line shows the
  progress during the install.
- **Three tabs at the top: Installer, Terminal, Guide.** The installer stays
  where you left it. "I'll do it myself" on the welcome opens the terminal.
  The whole Guide is on the USB; a newer one is only fetched when someone
  presses the button for it.
- Flow: welcome → place → Wi-Fi → disk (encryption on) → you → desktop →
  check → installing → done, or stopped with a way on. Only the last button
  before the install erases anything.
- **Place:** a map and two menus, country and closest city. Pressing the map
  sets both; scrolling, pinching and dragging move it. It sets the time zone
  and the Wi-Fi country and suggests the keyboard. It works offline: nothing
  asks a service where you are.
- **`bunny.toml`** is behind "Show the file this writes" on the check step.
- "Restore from config" rebuilds a machine from a git repo or USB.
- **Partitioning, three ways** (decided November 2026):
  1. **Guided** (default, fully supported): pick a disk; the standard layout
     with encryption. Common changes as options: no encryption, sizes,
     hibernation swapfile, `/home` on a second disk, alongside another OS.
  2. **From the config:** a `[disk]` section describes the layout (like
     NixOS's disko) and `bunny install` partitions to match.
  3. **Manual:** partition and mount at `/mnt` yourself, then `bunny install
     --mounted /mnt`. bunny never touches the disks, reads what's mounted,
     and explains anything that limits it (ext4: no undo; btrfs without
     subvolumes: offers to add them). Allowed and checked, not every layout
     tested.
- **The config is written for you, but it's yours.** Every mode writes a
  starter `bunny.toml` (like `nixos-generate-config`), with commented-out
  examples of how each thing is written (a package, a service with its
  package, a `[pkg]` entry with USE flags and keywords), each pointing to
  its Guide page; only structural examples, so they don't go stale, and a
  test uncomments them and runs the config check. `--edit` stops to edit
  it before installing; `--config <file or repo>` installs from your own.
  Disk details go in the host file (`hosts/<host>.toml`), like NixOS's
  `hardware-configuration.nix`, so the main config works on any machine.
- **One step from the config (later, needs phase 6):** `bunny install
  --config github:you/my-system` partitions, writes the Baseline image and
  applies the config and lock in one command. Same recipe, not bit-for-bit
  (see "Lockfile").
- **Current behaviour (part 1, guided):** `bunny install` lists whole disks
  from `lsblk --json` and leaves out any in use (anything mounted, swap,
  something opened on it like LUKS or LVM, or part of a mounted btrfs over
  several drives), read-only or under 20 GB. After
  the disk, "Use the recommended setup? [Y/n]" (`install::questions`):
  Enter takes it (encrypted, zram swap); `n` asks encrypt ([Y/n]) and swap
  (Enter zram; a size for zram plus a swap file; `hibernate`; `none`). An
  option answers its question (`--no-encrypt`; `--swap`, `--hibernate` or
  `--no-zram`). zram is bunny's own small OpenRC service (`zram`, boot
  runlevel), not sys-block/zram-init (its `maxs` setting breaks on kernels
  from 6.15): as big as memory up to 8 GB like Fedora, zstd when the kernel
  has it, priority 100 so it's used before a swap file. `/home` on a second
  disk isn't asked yet (on hold; `--home-disk` works). No partition sizes,
  mount points or filesystem choice: btrfs is needed for undo, and full
  control is `--mounted`. The preview then names the disks left untouched
  and, when the answers differ from the recommended setup, the options that
  repeat them (without `--disk`, which differs per computer). The
  preview lists every partition that will be erased and the layout you get;
  you confirm by typing the disk's name. Layout: GPT, EFI (2 GB, FAT32) at
  `/boot`, the rest LUKS2 (opened as `bunny-root`) with btrfs subvolumes
  `@ @home @log @cache @build @snapshots` (+ `@swap` with a swapfile).
  `/boot` on the EFI partition means kernels sit outside `@`, so undo relies
  on the kernel copies in `/boot/bunny/`. Then: the newest OpenRC stage3
  (Gentoo's detached signature `.asc` checked with `gpgv` against
  `/usr/share/openpgp-keys/gentoo-release.asc` from the live system,
  dearmored by bunny, never a key from the mirror; any status but
  GOODSIG + VALIDSIG refuses and deletes the download; then the SHA512 in
  `.DIGESTS`; `gpgv` and the key are checked for before any disk is
  touched; `BUNNY_GENTOO_KEY` names another key file; December 16), fstab, Portage settings with signed binary packages, a
  dracut config, the sudo file from `security::render`, and an embedded
  `inside.sh` run in a chroot (packages from the binhost, GRUB named
  "Bunny Linux" plus the fallback path, the kernel's startup image, the
  user). One password unlocks the disk and logs in; root stays locked.
  After the package list, `inside.sh` runs `emerge --update --deep
  --newuse @world` (bunny switch's options): Gentoo's stage3 is built with
  releng's `package.use` (`circular`: curl `-http2 -http3 -quic`;
  `openmp`: libb2, gettext, portage-utils `-openmp`), so those differ from
  the profile, and without this the first switch rebuilt them. Prebuilt
  packages with the profile's flags replace them during the install.
  The password can't be empty; under 8 characters gets a warning (easy to
  guess, a few words are better) and can be kept by typing it again, or
  replaced by pressing Enter. It's your disk and your choice.
  `--home-disk` encrypts a second disk with the same password plus a random
  key file in `/etc/bunny/keys`, unlocked by OpenRC's dmcrypt. Passwords go
  only to the tools' standard input, never to files or the screen. On a
  failure everything is unmounted and closed, so a second run starts clean.
  `--dry-run` doesn't ask for the password (it stands in a placeholder that
  nothing uses) and shows each step's name and what it does in plain words
  (StepsRunner); `--dry-run --verbose` prints every command and file
  (PrintRunner). A real install (QuietRunner around SystemRunner) prints
  each step's `==> ` heading (unchanged: the graphical installer reads
  them), then `✓ Done` (with the time from 2 s), and appends what each tool
  printed to `/var/log/bunny/<time>-install.log` on the USB, copied into the
  new system at the end. A failed tool shows `✗`, its last 12 lines
  (colour codes removed) and the log's path, before bunny's explanation.
  The stage3's progress bar, `inside.sh` and the first `bunny switch`/`lock`
  keep the screen (no `✓` after the chroot ones; their output says how it
  went). `--verbose` shows all of it live and still keeps the log.
- **Your config's history (current behaviour):** after the first switch,
  `bunny install` makes the new `/etc/bunny` a git repository (`git init -b
  main`, run with the USB's git), with a repository-only identity from the
  install's answers (the user name and a placeholder `<user>@<host>.local`),
  a `.gitignore` that keeps out `keys/` (the `/home` disk's key) and leftover
  copies, and a first commit "As installed". A `--config` repository keeps
  its own history. Failures are explained and never stop the install.
  Either way it adds `/etc/bunny` to git's system-wide `safe.directory`
  (a `[safe]` section appended to the new system's `/etc/gitconfig`,
  written directly rather than with the USB's `git config --system`, and
  only if no `[safe] directory` line already covers it or `*`): the folder
  belongs to root, and git refuses to read it as another user ("detected
  dubious ownership"). `bunny publish` does the same, so older installs get
  it, and its preview says so.
- **`bunny publish [repo]` (current behaviour):** sends `/etc/bunny` to
  GitHub with the invoking user's own `gh` sign-in (`SUDO_USER`/`DOAS_USER`;
  refused when root logged in directly). It starts the history if there's
  none, makes the repository private if it doesn't exist (`my-system` by
  default), sets a repository-only credential helper `!runuser -u <user> --
  env HOME=… gh auth git-credential` (after clearing any helper root has), so
  root's git asks the user's gh each time and no token is copied, adds
  `origin`, commits uncommitted changes ("Saved with bunny publish") and
  pushes. It shows the steps and asks first (a public repository gets a
  warning and defaults to No); `--dry-run` reads for real and prints the
  rest. Named `publish` rather than `git connect` because the same command
  is what you run after every change, not only once.
- Installs by writing a prebuilt Baseline system image, not package by package.
- `bunny install --explain` prints a handbook for the chosen path only.

### Reset ("factory reset")

Back to the latest tested Baseline, kept up to date (not the original
install). Two kinds:

- **Reset the system, keep my files** (from the running system or the USB):
  the current system is saved as a generation first (so the reset itself can
  be undone from the boot menu), a fresh, up-to-date Baseline image becomes the
  new `@`, `/home` is untouched, the desktop and color choices are kept, and
  the old config is kept as `bunny.toml.before-reset` so things can be brought
  back one at a time.
- **Erase everything** (USB only): wipes the disk and installs fresh, for
  selling or giving a computer away. Can't be undone; asks to type ERASE.

Needs the Baseline image (phases 6 and 7).

### ISO

- **One image, online only, under 1 GB** (decided December 31, 2026; about
  900 MB today). An offline image only if people ask for one.
- No desktop, no Wayland, no Mesa, no Portage or Python on the USB. BusyBox
  userland is fine there. The installer's three tabs may need a tiny
  compositor, the one exception: decided once its size is measured.
- **Current behaviour (the first, minimal image):** `tools/build-iso.sh`
  builds it from Gentoo's stage3 with prebuilt packages: gentoo-kernel-bin,
  linux-firmware, the disk tools, dhcpcd + iwd, chrony, git and bunny.
  dracut's `dmsquash-live` boots a squashfs root (`root=live:CDLABEL=BUNNY`,
  overlayfs for changes, `rd.overlay`: dracut 110 renamed
  `rd.live.overlay.overlayfs=1`, and the CI boot check fails on a
  deprecated option); `grub-mkrescue` makes a hybrid ISO that's also a
  USB image. It logs in as root on tty1 and shows a welcome (`welcome`).
  **Quiet start-up:** the normal menu entries have `quiet` on the kernel
  line; `/etc/inittab` runs every runlevel through
  `/usr/local/sbin/bunny-openrc` (`tools/iso/openrc-quiet.sh`), which sets
  `EINFO_QUIET=YES` (what `openrc --quiet` sets) when the kernel line says
  `quiet`, so OpenRC's "Starting …" lines and warnings are left out and
  errors still show. "Show start-up messages" has no `quiet`. Chosen over
  `rc_verbose` (it only adds detail), over sending OpenRC's output to a
  log (errors would disappear too) and over a different inittab per entry
  (one squashfs serves every entry). The CI boot check boots without
  `quiet`, so it still sees "Starting local". One line got past
  `EINFO_QUIET`: OpenRC's `modules` service loads what
  `/usr/lib/modules-load.d` lists (iwd's `pkcs8_key_parser`) with `modprobe
  --verbose`, which prints `insmod …` itself. The USB's
  `/etc/conf.d/modules` (read by the service first) defines a `modprobe`
  function that drops `--verbose` when `EINFO_QUIET=YES`; chosen over
  editing the package's init script and over sending OpenRC's whole output
  to a log (the console font and keymap services write to the console).
  sysvinit's own `INIT: version … booting` and `INIT: Entering runlevel`
  lines still show (later, with the boot screen).
  **Console font** (also set by `bunny install`, and by a switch on
  systems that don't have it yet: `console_font.rs`, shown in the plan,
  `/etc/conf.d/consolefont` backed up, the rest in `/` so undo removes it;
  a font the user set themselves is left alone, and a failure is a note,
  never a stop): the Linux console's usual
  font has no ✓ or ✗ (they showed as `v`, `x`), and Terminus's 512-glyph
  console fonts don't have them either (only its full, 1356-glyph BDF
  does). kbd's `eurlatgr` (part of every Gentoo system) has ✓ ✗ · but no
  ⚠, so `bunny make-console-font` (`psf.rs`; both scripts and a switch use
  it) copies it to `/usr/share/consolefonts/bunny.psfu` (next to kbd's fonts, where dracut looks for it; set by name, `consolefont="bunny"`) with a real ⚠
  glyph: a PSF1 font holds at most 512 glyphs and eurlatgr uses them all,
  so the smiley ☺ ☻ glyph (the least likely to be needed) is redrawn as a
  warning triangle as tall as the capitals. (The first copy pointed ⚠ at
  `!`; a switch makes the font again when it finds that one.) It's set in
  `/etc/conf.d/consolefont` with the `consolefont` service in the boot
  runlevel. The ISO build checks the font has all four marks, and that ⚠
  isn't `!`'s glyph.
  **Size (November 2026):** about 850 MB (it was about 1.45 GB), with a
  1 GB budget for this image. `tools/iso/smaller.sh` removes what the USB
  never needs, since everything `bunny install` builds or installs happens
  inside the new system (a full stage3 with its own compiler, Portage and
  Python): the package tree and downloaded packages, docs, translations,
  headers and static libraries, the compiler (its runtime libraries stay),
  build tools, Portage, Python and Perl, Qualcomm's Snapdragon firmware
  (except what x86 hardware can ask for, like mobile broadband cards),
  Intel's camera, AI, sensor and sound firmware, and sound and camera
  drivers. Network (Wi-Fi, Ethernet, Bluetooth) and graphics drivers and
  firmware all stay. The system is packed with xz (1 MB blocks, x86
  filter). `tools/iso/check.sh` then checks every program still has its
  libraries and the commands the USB uses start, and the build fails
  otherwise; `tools/iso/sizes.sh` shows what takes the space on each CI
  run's page.
- Without a Microsoft-signed shim, Secure Boot must be off to boot the USB.
- The run-from-memory entry (`rd.live.ram=1`) never shows a blank screen
  while dracut copies the image into memory: a small dracut module in the
  USB's startup image (`tools/iso/dracut-ram-progress`, running
  `tools/iso/ram-progress.sh`) watches the copy's size and writes one line,
  "Copying Bunny Linux into memory... 40% (360 of 900 MB)", then "done".
  It only reads sizes (dracut still does the copy), says plainly when the
  computer has too little memory (the image plus 1 GB, dracut's own sum)
  or when the copy stops moving for a minute, and prints nothing for the
  other entries. Plain ASCII only: the startup image has the kernel's font.
  The ISO workflow starts that entry and fails without the line.

### Hosting

- ISOs: GitHub Releases (public repo; each file under 2 GiB).
- Packages (binhost) and ISO mirror: Cloudflare R2 (no egress fees).
- Never from a home server. Always publish SHA256 sums and signatures.

## Ideas for later (not v1)

- **Portage-free systems:** Portage lives only in the build container; installed
  systems use a small Rust installer for finished packages (bash likely stays
  for package install scripts).
- Own dependency solver in Rust (e.g. `resolvo`).
- systemd as an init option.
- Own bootloader in Rust.

## Version 1 scope

v1 runs on an **existing Gentoo install (OpenRC, btrfs)**, tested in the VM
first, then on the author's desktop, laptop and ThinkPad T440p.

**In v1:**
- `bunny.toml`: packages, USE flags, services, managed config files (`[files]`: plain copies into `/etc` and `/usr/local`)
- `bunny.lock`
- `bunny import`, `check`, `plan`, `update`, `switch`, `status`, `diff`
- Generations as btrfs snapshots with GRUB rollback entries
- Plain-English explanations for the most common emerge errors

**Not in v1:** installer, ISO, binhost/cache, Secure Boot, gaming kernel, dual
boot handling, boot theme, musl/BusyBox, systemd, sandboxes and dev shells.

## Build order

1. Config parsing, `bunny check`, `bunny plan` (read-only, safe).
2. OpenRC service management and Portage file generation.
3. Lockfile and `bunny update`.
4. `bunny switch` with generations and GRUB entries.
5. Error translation.
6. A first, minimal ISO: terminal installer (`bunny install`), no desktop,
   so Bunny Linux can be installed from scratch and learned from the Guide.
7. Binary cache and `bunny serve`.
8. Graphical installer (off the USB from December 12, 2026 until it's finished and can join Wi-Fi; the USB starts at the terminal), Baseline image, Bunny Desktop, full ISO.
9. Secure Boot. (The gaming kernel for anti-cheat waits until there is news on games like Fortnite on Linux; decided December 11, 2026.)
10. The look: boot experience (Plymouth, GRUB theme, greetd), polish.

(Reordered November 2026: function first, and a minimal ISO early so the
maintainer can learn Bunny Linux as a new user would.)

## Upkeep

Decided November 2026. A solo-maintained distro mostly fails from maintainer
burnout, so anything weekly is automated, and the maintainer's time goes to
testing and decisions.

- **bunny:** daily sessions build, CI checks, the maintainer tests in the VM
  and merges. Releases are version tags with a changelog, built by CI and
  attached to a GitHub Release, and installed through an ebuild in
  `bunny-overlay`.
- **Keeping up with Gentoo:** a weekly scheduled CI job runs bunny in a fresh
  Gentoo container against the latest tree and opens an issue if anything
  breaks. Every new emerge message bunny gets wrong becomes a test fixture.
- **What users run (phase 6):** a tested weekly baseline, like NixOS
  channels. `bunny update` follows the published baseline, not the raw tree,
  so only tested combinations are supported.
- **Security:** `bunny status` reports Gentoo security advisories (GLSAs)
  that affect the system.
- **Dogfooding:** the maintainer runs Bunny Linux on a real machine as early as
  it's safe, with their `bunny.toml` in git.
- **Developer mode (`[dev] report`):** testers' machines record every bunny
  command with util-linux `script` (terminal output exactly as seen, without
  changing behaviour), keeping recordings in `~/.local/state/bunny/sessions/`.
  `bunny report` adds `bunny status` (run with a 60-second limit, saying
  so first: glsa-check on a cold cache made `--dry-run` look hung) and
  cleans them (colour codes, redrawn progress lines),
  swaps user names, home folders, the hostname, emails and `*.ts.net` names
  for placeholders, and files one issue in the private
  `bunny-linux/bunny-reports` with the user's own `gh` login (REST API).
  As root with `SUDO_USER`/`DOAS_USER` set (`sudo bunny …`), `gh` runs as
  that user through `config_repo::Person::run_as`, the same code
  `bunny publish` uses, since root has no sign-in.
  `"auto"` sends any command that fails or shows ⚠/✗, except ones that
  stopped because of the user's own input: those exit with code 4
  (`YOUR_INPUT`: a package name that doesn't exist, config mistakes, sudo or
  doas getting no password, Ctrl+C at its question included), which bunny
  as root passes through to the bunny that elevated. They're still recorded
  and sent by a manual `bunny report`. Other Ctrl+C stops are still sent,
  since a "hang" the user had to stop can be bunny's problem. Daily sessions read
  new reports first.
- **Recording the install:** the live USB has no config, so preview images
  (CI builds that aren't releases, `PREVIEW=1 tools/build-iso.sh`) ship
  `/etc/bunny-preview.toml` with `[dev] report = true`, which bunny uses when
  the config doesn't turn recording on. Just before it unmounts, a recorded
  `bunny install` copies its recording so far, with notes (exit code 0, and how long
  it ran from the time in the recording's name, since the live USB's
  filesystem has no creation times), to
  `/home/<user>/.local/state/bunny/sessions/` in the new system (owned by the
  user), so `bunny report` there sends it. A failed install leaves it on the
  USB. Release images record nothing. The graphical installer runs `bunny
  install` with pipes, not a terminal, and `script` needs one, so a `bunny
  install` without a terminal (except `--list-disks`) is recorded by bunny
  itself: it runs again with its output piped through the first bunny,
  which passes it on unchanged and appends it to the recording; standard
  input (the password) goes straight to the child and isn't recorded.
  Chosen over running `script` from the installer (the pty would echo the
  password into the recording) and over the installer writing the
  recording (bunny would then depend on the installer to be recorded).
  Other commands run without a terminal stay unrecorded.
- **The start check (roadmap 19b, December 17, 2026):** an OpenRC service,
  `bunny-boot-check`, in the `default` runlevel with `after *`, runs
  `bunny boot-check --quiet` last at each start. It reads what
  `last_start.rs` reads (services in `/run/openrc/failed` still not
  running, microcode that didn't load), appends one block per start to
  `/var/log/bunny/boot-check.log` (last 60 kept) and remembers the
  findings' keys in `/var/lib/bunny/boot-check.toml`, so each is marked new
  or "also at the start before". With `[dev] report` on and something new,
  it writes a recording (`<stamp>-boot-check`) into the recordings folder of
  the first config admin with an account (else the first user from uid
  1000), owned by them and refusing any link on the way, since it runs as
  root in their home; `bunny report` sends it like any other. With
  `"auto"`, bunny starts itself again in the background (`--send`), which
  tries `gh` as that person (`Person::run_as`; nobody is logged in, so
  there's no `DOAS_USER`) every 30 seconds for about five minutes while the
  network comes up, then notes the outcome in the log. The service always
  returns 0. It's on by default (`[boot] check`, default `true`); a switch
  adds or removes it through `InitSystem::add_late_service` /
  `remove_own_service`, only where `/sbin/openrc-run` exists. bunny's own
  `bunny-…` services aren't "your" services, so `bunny import` and the
  plan's "not in your config" leave them out. Chosen over a cron job (it
  must run once per start, after the services) and over checking in the
  startup image (too early: the services haven't run yet).
  **After waking from sleep (December 18, 2026):** where `/etc/elogind`
  exists, the same switch writes `/etc/elogind/system-sleep/bunny-boot-check`
  (0755; removed with the service). elogind runs it with `post` after
  waking; it starts `bunny boot-check --quiet --after-sleep` 15 seconds later
  in the background (waking never waits; drivers have had time to fail),
  and that block's header ends "· after waking from sleep". The notes also
  keep when the check ran, the start it saw (`/proc/sys/kernel/random/boot_id`)
  and the sleep count by then (`/sys/power/suspend_stats/success`), both
  readable by any user, so `bunny status` shows a **Start check** line:
  checked (when, problems, after waking or not), not checked since waking,
  this start not checked, not run yet, or notes it can't read. A check by
  hand after a sleep counts as after waking. Chosen over reading "PM:
  suspend exit" from the kernel's log (root only) and over the hook alone
  (no elogind on a server, and a hook that never fires would look like
  "fine"). Hibernation isn't in the sleep count, so status can't tell it
  apart; the hook still runs.
  **Notes from an older bunny (December 19, 2026):** notes written before
  this hold only `seen` (no start ID, no time), so the notes file's own
  modification time is compared with when this start began (`btime` in
  `/proc/stat`): written after, it's "checked at this start by
  an older bunny" (with what it found, and `doas bunny boot-check` to
  refresh them); before, "this start wasn't checked"; no time to compare,
  "an older bunny's notes, which don't say which start". Never "the service
  didn't run" just because a new bunny replaced the old one. A notes file
  that doesn't parse says so ("can't tell if this start was checked: its
  notes are broken", and `doas bunny boot-check` to write them again),
  never a clean check, and not "the service didn't run": it may well have. One case it can get wrong: a clock stepped back after a start (a
  hardware clock that was ahead, then NTP) can make the previous start's
  notes look newer than `btime`; it's rare, and the next check corrects it.
- **Naming the USB images (December 12, 2026):** an image is named after
  Bunny Linux's own version, not the bunny tool's, and says the same in its
  `/etc/os-release` (`VERSION`, `VERSION_ID`, `PRETTY_NAME`). Releases take
  it from `tools/iso/distro-version` (`0.1 alpha` →
  `bunny-linux-0.1-alpha-x86_64.iso`); previews are named after the day
  they're built (`bunny-linux-preview-2026-12-12-x86_64.iso`,
  `VERSION="preview 2026-12-12"`), so several on one Ventoy stick are easy
  to tell apart. The fixed link to the newest preview is the Preview
  release's page (`releases/tag/preview`), since the file's name changes.

## Testing

- All changes are tested in a QEMU VM with UEFI, Secure Boot (Setup Mode),
  TPM 2.0 and virtio GPU: `tools/bunny-vm.sh`. The main VM's SSH port is
  2222; each named VM (`VM=<name>`) gets the lowest port from 2223 up that
  no other VM's `~/bunny-vm-*/port` file names (and nothing listens on),
  saved in its own `port` file on first use, so several run at once
  (`PORT=` overrides once; `port` prints it). Each keeps its SSH host key
  in its own `known_hosts` file in its folder
  (`StrictHostKeyChecking=accept-new`); `forget-key` clears it after a
  reinstall.
- Snapshot before every test; restore afterwards.
- Unit tests for everything that doesn't touch the system. Anything that writes
  to a system takes a `--root` so it can be tested against a fake root.
- Fuzzing (fix 18, December 25): reading a config and a host file must
  never panic, whatever the bytes. `bunny` is a library (`lib.rs`) with a
  three-line `main.rs`, because `cargo fuzz` can only call a library; the
  library exposes only `main` and `config_fuzz::check_bytes`.
  `.github/workflows/fuzz.yml` runs `crates/bunny/fuzz/` an hour a day on
  GitHub's machines (never the desktop), keeps the corpus in GitHub's
  cache, and opens an issue labelled `fuzz` on a crash. A crash's input
  goes in `crates/bunny/fuzz-cases/`, which `cargo test` reads again.
