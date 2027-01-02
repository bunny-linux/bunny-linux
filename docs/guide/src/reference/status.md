# bunny status, line by line

*For anyone who wants the exact meaning of a line of `bunny status`, every
mark and every message it can show. Before this: [Check that everything is
in order](../tasks/status.md), the everyday page, whose links lead here.
After this: the page a line's fix points to.*

`bunny status` prints one line per thing bunny keeps an eye on, in the order
below, then one last line: **"Everything is in order."** or **"Things marked
⚠ or ✗ need a look; the line under each says what to do."** It changes
nothing and doesn't need your password (a few lines see more as root: see
[Lines that need root](#lines-that-need-root)).

## How the screen is laid out

Each line starts with a mark, then the line's name, then what it found:

| Mark | Means |
|---|---|
| ✓ | Fine. |
| · | Information only. Nothing to do, though the line may say what you could do. |
| ⚠ | Needs a look. The lines under it say what happened and what to do. |
| ✗ | Something's broken: so far only **Config** (no config, it can't be read, or it has mistakes) and **Versions** (`bunny.lock` can't be read). |

Everything fits an 80-column window (the plain console included): a long
sentence wraps under itself, and a command you might run is on a line of its
own, so you can copy it whole. A command too long for one line goes on over
the next, each line but the last ending in ` \`; paste all of its lines
together and the shell reads them as one command.

Many lines only appear when there's something to say (marked "only shown
…" below), so a healthy system shows about ten.

After the last line, `bunny status` adds a warning when the disk holding `/`
is 90% full or has less than 5 GB free: "⚠ The disk is 92% full (40.0 GB
free). Old generations usually take the most room: `bunny clean --keep 3`
removes all but the newest 3." It can follow "Everything is in order.":
the system is fine, the disk isn't. See [Free up space](../tasks/free-space.md).

## The lines

### Config

**✓** "the system matches your config": every package, service and setting
in `bunny.toml` is applied.

**⚠** "3 changes not applied yet: + tree, tidier boot menu, console font"
(a long list ends "and 4 more"): something in `bunny.toml` isn't applied
yet, or something was installed outside bunny (say, with `emerge`
directly). Run `bunny diff` to see them all side by side, with both ways
to fix each (see [See exactly what's
different](../tasks/status.md#see-exactly-whats-different)).

**✗** "there's no /etc/bunny/bunny.toml": the line under it gives `doas
bunny import -o /etc/bunny/bunny.toml`, which writes one from this system.
"… can't be read" or "… has 2 mistakes": run `bunny check`, which names
the file and line of each mistake and how to fix it.

**Also starting at boot, not in your config** (under **Config**): a
service was turned on outside bunny. To keep it, paste the lines shown under
it into `bunny.toml`, where it says (with more than five services, `bunny
diff` lists them all). Or turn it off with `doas rc-update del <name>`
(`<name>` is the service the line names).

### Versions

**✓** "all 812 packages match bunny.lock": installed versions are the ones
the lockfile records. A second line, "3 were built with other USE flags than
bunny.lock notes", means the versions are right but some packages were built
differently: `bunny diff` lists them, and it isn't a problem by itself
([Same versions, other flags](lock-and-pins.md#same-versions-other-flags)).

**⚠** "3 differences from bunny.lock": `bunny switch` puts them back;
`bunny lock` accepts them as they are. "3 installed packages not in
bunny.lock yet" (installed outside bunny): `bunny switch` records them.
"no bunny.lock yet": it's written on the next `bunny switch` (or run
`bunny lock`). **✗** "… can't be read": `bunny lock` writes a fresh one.
See [The lockfile and version pins](lock-and-pins.md).

### Last change

**·** Information: what bunny did last and when: "a switch" (`bunny
apply`, `add` or `remove`), "an update" (`bunny update`) or "rolled back to
generation 3", then the date ("Nov 17, 9:15 AM (1 day ago)"). "none yet"
on a system bunny hasn't changed.

**⚠ Restart …** lines under it: a restart is needed to finish something:
"Restart to finish the rollback", or to use a new kernel or NVIDIA driver.
The command (`doas reboot`, or `sudo reboot`) is on a line of its own. Two
reminders that need the same restart show it once.

### Unfinished

*Only shown when a switch or update didn't finish.*

**·** "is running right now": another bunny command is still at it; wait
for it.

**⚠** A switch or update stopped part-way after it started changing the
system: "was stopped with Ctrl+C", "stopped part-way" (emerge or something
else failed; bunny said why at the time), or "didn't finish" (bunny itself
was stopped: closed, killed, or the computer went off). Some of its changes
are in and some aren't. The lines under it say what it was doing and both
ways on, each command on a line of its own: run the same command again
(`bunny switch` or `bunny update`) to finish it, or `bunny rollback`, then
restart, to go back to just before it. The line goes once one of them is
done. Running the switch again always finishes it, even when nothing else
differs from your config (then the Config line says it matches, and only
this line is left until you do). See [If you press Ctrl+C](../tasks/when-things-go-wrong.md#if-you-press-ctrlc).

### Undo

**✓** "1 generation saved, newest Nov 17, 9:15 AM", with `bunny rollback
list` under it to see them; or "ready; a generation is saved on the next
change" on a new system.

**⚠** "not available: there's no /.snapshots on btrfs": changes still work,
but they can't be rolled back. See [The disk layout](disk-layout.md).

### File versions

*Only shown where earlier versions of your files are kept
([`[backup] earlier_versions`](config.md#backup), after bunny 0.3.0).*

**✓** "newest 20 minutes ago, 31 kept", with "`bunny rewind <file>` lists
a file's." under it.

**⚠** "the newest earlier version is from 5 hours ago" (more than two
hours and ten minutes) or "no earlier versions of your files yet": one
should come every hour, so the service isn't running or something went
wrong. Under it, on lines of their own, the commands that show whether the
service runs and what it wrote: `doas rc-service bunny-earlier-versions
status` and `doas tail /var/log/bunny/earlier-versions.log`. A nearly full
drive is one reason (none is taken below 2 GB or 5% free). See [Get back
an earlier version of a file](../tasks/earlier-versions.md).

### Backup

*Only shown once you've made a backup with [`bunny
backup`](../tasks/backup-to-a-drive.md), or when your config names a drive
for them ([`[backup] drive`](config.md#backup)). After bunny 0.3.0.*

**✓** "backed up 20 minutes ago": the last backup that finished, on any
drive, counted from when it started.

**·** "backed up 9 days ago": the same, when your config names no drive.
Then bunny never warns, however old it is.

**⚠** "last backed up 9 days ago" (more than 7 days) or "not backed up yet",
when your config names a drive. Plug the drive in and run `bunny backup`.
To stop the warning, take `drive` out of `[backup]`. The 7 days can't be
changed yet.

**⚠** "backed up 5 hours ago, but the last try didn't work": a backup bunny
started by itself ([`[backup] every`](config.md#backup)) failed, for example
because the drive is full. The command under it shows why. It goes away with
the next backup that works, by itself or by hand.

bunny doesn't look at the drive for this, because it's usually unplugged. It
writes the time down in `/var/log/bunny/last-backup` after each backup. So
backups you deleted from the drive, or a drive that broke, don't show here;
and on a system you installed again it says "not backed up yet" until the
next one.

### Kernel

*Only shown after an undo from the boot menu, or when there's a problem.*

**✓** `/boot`'s kernel was put back to match the version you went back to.

**·** "not checked, because /boot can only be read as root": you ran it as
yourself on an encrypted install. `doas bunny status` (or with sudo) checks
the kernel too.

**⚠** The undo from the boot menu couldn't put `/boot`'s kernel back (the
line says why): bunny tries again at the next start, or run `doas bunny
finish-undo` (shown on a line of its own). Or `/boot` starts a kernel this
system has no drivers for: hold Esc while starting and pick the older kernel
under "Advanced options". See [Generations and rollback, in
detail](generations.md#undo-from-the-boot-menu).

### Updates

**✓** "package list from 2 days ago": the package list (Gentoo's list of
packages and versions) is less than a week old. It counts from when Gentoo
made the list, so right after installing it can already say "from 18 hours
ago".

**⚠** It's older than a week ("There may be security fixes waiting"), or
was never synced: run [`doas bunny update`](../tasks/update.md) (or with
sudo), shown on a line of its own.

### Security

**✓** "no Gentoo security advisories affect this system".

**⚠** The line lists up to five advisories (number and title). Run
[`doas bunny update`](../tasks/update.md) (or with sudo) to get the fixes;
the line after it, `glsa-check --dump <number>` with the first advisory's
number filled in, shows that advisory in full.

The line needs `glsa-check`, from Gentoo's gentoolkit. Without it, the
line says so and gives `bunny add
app-portage/gentoolkit`, which turns it on. Advisories arrive with the
package list, so it's only as current as your last `bunny update`.

### Last start

**✓** "every system service started": every system service OpenRC started
when the computer started is running.

**⚠** A service failed while the computer started and still isn't running.
The line names it, and the line under it says what to do: for most, `doas
rc-service <name> start` shows why (`<name>` is the service the line names);
for `consolefont`, `doas bunny switch` (see ["consolefont failed to
start"](../tasks/when-things-go-wrong.md#consolefont-failed-to-start-at-boot)).
More than three: `rc-status --all` lists them all. Once it's running
(started by hand, or at the next start), the line goes.

As your user, a line under it says "`doas bunny status` also checks for
crashes and firmware": the next three lines need root (see [Lines that need
root](#lines-that-need-root)).

**· Your services** (`user.you`): your per-user services didn't start. That's
harmless without elogind; the line says how to turn them off.

### Microcode

*Only shown when there's a problem.*

**⚠** On an Intel computer: the processor runs older microcode than the one
installed, so it didn't load at start. `doas bunny switch` rebuilds the
startup image with it; then restart. See [Your processor's
updates](../tasks/hardware.md#your-processors-updates-microcode).

### Crash

*Only shown when there's a problem; needs root.*

**⚠** Linux crashed in an earlier start (a kernel panic or an "oops") and
the firmware kept its last messages. The line says when, and the lines under
it what the kernel said, what it usually means, and two commands that keep a
copy in `/var/log/pstore` and clear it from the firmware's small storage
(then the line goes). A panic that says "Not all CPUs entered broadcast
exception handler" is the processor's own error: see ["KERNEL PANIC! … Not
all CPUs entered broadcast exception
handler"](../tasks/when-things-go-wrong.md#kernel-panic--not-all-cpus-entered-broadcast-exception-handler).

### Hardware

*Only shown when there's a problem; needs root.*

**⚠** The processor reported an error (a "machine check") at this start,
usually left over from a crash just before it. `doas dmesg | grep -i
'hardware error'` shows it. The newest microcode and a BIOS update from the
computer's maker fix many.

### Firmware

*Only shown when there's a problem; needs root.*

**⚠** A driver asked for a firmware file that isn't installed, so its device
(Wi-Fi, Bluetooth, sound, graphics) may not work or may lack features. The
line names the file and the driver, and says which package has it (`doas
bunny add sys-kernel/linux-firmware`, or `sys-firmware/sof-firmware` for
sound) or, if that package is already installed, to update and restart.

`regulatory.db` is Wi-Fi's country rules (which channels and power your
country allows), from `net-wireless/wireless-regdb`; Linux asks for it at
every start, so it's only shown on a computer with Wi-Fi, where without it
Wi-Fi keeps to the strictest rules.

**·** The file is installed but was asked for before the disk was ready (from
the startup image): usually harmless.

Not shown: a driver that asks for its newest firmware first and then loads
an older version that is installed (Intel's Wi-Fi does at every start:
"Direct firmware load for iwlwifi-…-c99.ucode failed", then "loaded firmware
version 101…"). Nothing is wrong.

### Start check

*Only shown where the [start check](#every-start-is-checked) is on.*

**✓** It ran at the end of this start, and again after the computer last
woke from sleep, and found nothing wrong: "checked 5 minutes ago, after
waking from sleep: nothing wrong". It runs as root, so this line also covers
the crashes and firmware that your user can't read.

**⚠** "found 2 problems": `tail -n 20 /var/log/bunny/boot-check.log` shows
them, each with what to do.

**·** means **not checked**, which isn't the same as fine:

- "not checked since waking from sleep": it runs about 15 seconds after
  waking; without elogind it doesn't run after waking at all.
- "this start wasn't checked": the service didn't run at the end of this
  start.
- "an older bunny's notes, which don't say which start they're from":
  right after bunny itself was updated, when there's no way to tell.
  `doas bunny boot-check` checks this start.
- "not run yet": just turned on; it runs from the next start.
- "can't tell if this start was checked: its notes are broken": the notes
  file (`/var/lib/bunny/boot-check.toml`) is cut short or was edited, so it
  says nothing either way. `doas bunny boot-check` writes it again.

`doas bunny boot-check` checks now, on a line of its own.

Right after bunny itself was updated, a `·` "checked … by an older bunny:
nothing wrong" (or ⚠ "found 2 problems") means the older bunny did check
this start. Its notes are in an older format; the next check, or
`doas bunny boot-check`, rewrites them.

### bunny: not a package

*Only shown on a system set up by the 0.1 alpha installer.*

**⚠** "not a package, so it doesn't get updates": this system's bunny is the
copy the 0.1 alpha installer put in `/usr/local/bin`. `doas bunny add
app-admin/bunny-bin` (shown on a line of its own) installs the package and
removes the copy (see [Getting
bunny](../start/getting-bunny.md#update-bunny-itself)).

### Repositories

*Only shown when Portage has a repository your config doesn't list (added
with `eselect repository` or by hand).*

**·** It works, but won't come to your next computer: `bunny repo add
<name>` (shown with the name filled in) records it.

### Flatpak

*Only shown when a system-wide Flatpak app isn't in your config's `[flatpak]
apps` (installed from the COSMIC Store, `flatpak install`, or a file).*

**·** Information, not a problem: bunny never removes it. Apps from Flathub
get one command that keeps them all, `bunny add --flatpak <IDs>` (with
their IDs filled in), on a line of its own. Apps from a file or a developer's own repository can't be kept
in the config yet, and the line says why. See [Apps you installed
yourself](../tasks/flatpak.md#apps-you-installed-yourself).

### Secure Boot

Information only: whether the firmware has Secure Boot on. Off isn't a
problem.

- **✓** "on, with your own keys (sbctl)", or "on" (as your user, a line
  under it says `bunny status` as root can tell whose keys they are).
- **·** "off", with how to turn it on under it: `secure_boot = true` under
  `[boot]` in the host file, `bunny apply`, then `bunny secure-boot
  enroll`. "off; the firmware is in Setup Mode, ready for your own keys"
  means the firmware is ready for that last step.
- **·** "not available: this computer started in legacy BIOS mode", or "the
  firmware doesn't say".
- **⚠** "on, but 1 kernel in /boot isn't signed with your key:" and its
  name. With Secure Boot on and your keys in the firmware, the firmware
  won't start a kernel that isn't signed with your key (one installed by
  plain `emerge`, or one whose signing failed). Under it, one `doas sbctl
  sign -s /boot/<kernel>` per kernel to copy, then `doas sbctl verify`
  lists it as signed. Only with Secure Boot on and your own keys: off, or
  with someone else's keys, bunny doesn't look. On a Bunny install /boot
  (the EFI partition) can only be read as root, so as your user the ✓ line
  gets a line under it: "Whether every kernel in /boot is signed with your
  key wasn't checked", and `doas bunny status` to check.
- **With Limine** (`loader = "limine"` in the config), the advice is
  different, because bunny can't turn Secure Boot on there yet. "off" says
  so instead of suggesting `secure_boot = true`. "on" (after you [signed
  Limine yourself](../tasks/fortnite.md#9-leave-secure-boot-on-limine-only))
  adds that the firmware checks only Limine itself, not its menu or the
  kernels. There's no ⚠ about unsigned kernels: Limine starts them without
  asking the firmware. bunny 0.3.0 and older give GRUB's advice here too;
  ignore it.
- **⚠** "on, but 1 copy of Limine in /boot isn't signed with your key:" and
  which one. Limine is in two places, `EFI/limine/BOOTX64.EFI` and
  `EFI/BOOT/BOOTX64.EFI`, and the firmware may use either. With Secure Boot
  on and your keys in the firmware, it won't start one without a signature
  it knows. Under it, the command to sign it: `doas sbctl sign -s
  /boot/EFI/BOOT/BOOTX64.EFI`. Run `doas bunny status` again afterwards: the
  ✓ is back. Another program in the second place (Windows can put its own
  there) is left out. bunny can only look as root on a Bunny install, so
  check with `doas bunny status`. bunny 0.3.0 and older don't look at
  Limine's signature.

See [Secure Boot](../tasks/secure-boot.md) for what works with it on today.

## Lines that need root

**Crash, Hardware and Firmware need root**, and so does **Kernel** on an
encrypted install. The kernel's messages and the crashes it kept are
root's only, so as your user `bunny status` says, under **Last start**,
that `doas bunny status` checks these too:

```sh
doas bunny status
```

The **Start check** line covers the same things without root when the start
check is on: it ran as root at the end of the start.

## What these lines can't see

- A crash the firmware didn't keep. Linux leaves its last messages with
  the firmware (EFI) or in memory that survives a restart only when it
  can; a sudden power loss or a frozen screen leaves nothing. To check your
  own computer, after a crash: `doas ls /sys/fs/pstore` (empty means
  nothing was kept).
- Firmware messages from long ago, on a computer that's been running for
  weeks: bunny reads the kernel's messages now and the copy OpenRC saved
  at start (`/var/log/dmesg`); the oldest may have scrolled out of the
  first.
- A firmware file a driver asks for quietly (some, like Wi-Fi's, try newer
  versions first and say nothing if an older one loads: that isn't a
  problem, and bunny doesn't count it either).
- A service that started and then stopped by itself. That still needs
  its log in `/var/log`.
- Your desktop, your apps and your files: `bunny status` looks at the
  system bunny manages, not at what happens after you log in.

## In scripts and scheduled checks

```sh
bunny status --check
```

Prints the same screen, then exits with code 1 if anything is marked ⚠ or ✗,
or the disk warning is shown (0 when everything is in order), so a script or
a scheduled job can tell something needs a look.

## Every start is checked

bunny checks each start by itself and writes down what went wrong, so you
don't have to catch a message as it scrolls past. Reading it is on the
everyday page ([See what went wrong at the last
start](../tasks/status.md#see-what-went-wrong-at-the-last-start)); this is
how it works.

**How it works.** A small service, `bunny-boot-check`, starts last, after
every other service OpenRC starts with the computer. It runs `bunny
boot-check`, which reads the same things as the **Last start** and
**Microcode** lines above, writes a block to `/var/log/bunny/boot-check.log`
(the last 60 starts are kept), and remembers what it found in
`/var/lib/bunny/boot-check.toml`, which is how it knows "new" from "also at
the start before". It takes a fraction of a second and never stops the
computer from starting: if bunny isn't there or can't write the log, you see
one line at start-up and the computer carries on.

A good start's block:

```text
== 2026-12-17 09:20 UTC · kernel 6.12.58-gentoo-dist
✓ Nothing went wrong: every system service started.
```

and one with a problem says what happened, whether it's new, and the
command that fixes it, on a line of its own:

```text
== 2026-12-17 09:20 UTC · kernel 6.12.58-gentoo-dist
⚠ consolefont didn't start, and is not running. (new)
    The console font loads before the graphics driver is ready on some laptops. This makes it wait for the driver (then restart):
      doas bunny switch
```

### After waking from sleep

Waking from sleep can go wrong in ways a fresh start doesn't (a Wi-Fi card
that doesn't come back, a driver that asks for firmware again). OpenRC
doesn't start its services again after waking, so the service above can't
see it. **When elogind is set up** (any Bunny desktop has it), a switch also
puts a small script in `/etc/elogind/system-sleep/bunny-boot-check`.
elogind runs it after waking, and about 15 seconds later it runs the same
check again, in the background so waking never waits for it. Its block in
the log is marked:

```text
== 2026-12-17 23:41 UTC · kernel 6.12.58-gentoo-dist · after waking from sleep
✓ Nothing went wrong: every system service started.
```

Problems the check at the start already found are marked "also at the start
before"; anything new since then is "new".

`bunny status` tells "checked, fine" from "not checked": its **Start check**
line says when the check last ran and whether that was after waking, or
says plainly that this start, or this wake-up, wasn't checked. It knows
because the check notes which start it saw (the kernel's random ID for each
start, `/proc/sys/kernel/random/boot_id`) and how many times the computer
had slept by then (`/sys/power/suspend_stats/success`); both can be read as
your user, so no `doas` is needed for this line. Notes written by an older
bunny, from before it noted the start's ID, don't have it, or even the time
it checked; for those, bunny compares when the notes file was last written
with when this start began (`btime` in `/proc/stat`) and says "checked … by
an older bunny" instead of "wasn't checked". A notes file that can't be
read as notes (cut short, or edited by hand) is never "nothing wrong": the
line says "can't tell if this start was checked: its notes are broken", and
`doas bunny boot-check` checks this start and writes them again.

> **Check your own system:** `ls -l /etc/elogind/system-sleep/` shows
> `bunny-boot-check` (with `x` in its permissions) when it's set up. Not
> there, and `/etc/elogind` exists? Run `doas bunny switch`. To try it:
> put the computer to sleep, wake it, wait 20 seconds, then `bunny status`
> shows "checked just now, after waking from sleep".

**What it can't do after waking:**

- Without elogind (a system with no desktop), nothing runs after waking:
  `bunny status` says "not checked since waking from sleep", and `doas
  bunny boot-check` checks by hand (that block is marked "after waking"
  too).
- Hibernation isn't counted by the kernel's sleep count, so after waking
  from hibernation `bunny status` can't tell whether it was checked; the
  script still runs, and the log has the block.
- A problem that starts more than about 15 seconds after waking (a device
  that drops out a minute later) isn't seen until the next check.

**In [developer mode](developer-mode.md),** a start with something new is
also kept as a recording for `bunny report`; with `report = "auto"`, it's
sent by itself once the network is up. See [Problems at
start-up](developer-mode.md#problems-at-start-up).

### Turning it off

It's on unless you say otherwise. To turn it off, add this to
`/etc/bunny/bunny.toml`:

```toml
[boot]
check = false
```

then `doas bunny switch`. The plan shows "Checking each start: turned off";
the service and the sleep script go, and the log stays. Skipping it costs
you nothing at start up; you just lose the written record (`bunny status`
still reads the last start when you run it, but its **Start check** line
goes, and with it the crashes and firmware your user can't read).

> **Check your own system:** `rc-update show default | grep bunny-boot-check`
> shows `bunny-boot-check | default` when it's on. Nothing there? Run `doas
> bunny switch`: the plan adds it (shown as "Checking each start").

**What it can't see yet:** the same things as **Last start** above (a crash
in the previous start, firmware that didn't load, a service that stopped by
itself later), and anything after it runs: a service started by hand later,
or a problem in your desktop after you log in. It checks the start it runs
in, so a start that never got as far as OpenRC's services (stuck in the boot
menu or at the disk password) leaves no block; the boot menu's undo entries
are for that (see [Undo a
change](../tasks/undo.md#if-the-system-doesnt-start-at-all)).

*Last checked with bunny 0.3.0.*
