# Check that everything is in order

*For anyone who wants to know whether their system is in good shape: after
any change, or whenever something feels off. Before this: [What to do
first](../start/after-installing.md). After this: whatever page a ⚠ or ✗
line points to, or [Install a program](install.md) when it's all ✓.*

```sh
bunny status
```

It changes nothing and doesn't need your password. Each line is one thing
bunny keeps an eye on. Everything fits an 80-column window (the plain
console included): a long sentence wraps under itself, and a command you
might run is on a line of its own, so you can copy it whole. A command too
long for one line goes on over the next, each line but the last ending in
` \`; paste all of its lines together and the shell reads them as one
command.

| Line | ✓ means | If it's ⚠ or ✗ |
|---|---|---|
| **Config** | The system matches `bunny.toml`. | Something isn't applied yet, or was installed outside bunny (say, with `emerge` directly). The line counts the changes it lists ("3 changes not applied yet: + tree, tidier boot menu, console font"; a long list ends "and 4 more"). Run `bunny diff` to see them all. |
| **Versions** | Installed versions match `bunny.lock`. | `bunny switch` puts them back; `bunny lock` accepts them as they are. If it says packages are "not in bunny.lock yet" (installed outside bunny), `bunny switch` records them. |
| **Last change** | (just information) What bunny did last and when: "a switch" (`bunny apply`, `add` or `remove`), "an update" (`bunny update`) or "rolled back to generation 3". | If it says to restart (after a rollback, or to use a new kernel or NVIDIA driver), run `doas reboot` (or `sudo reboot`). |
| **Unfinished** | (only shown when a switch or update didn't finish) A `·` line, "is running right now": another bunny command is still at it; wait for it. | A switch or update stopped part-way after it started changing the system: "was stopped with Ctrl+C", "stopped part-way" (emerge or something else failed; bunny said why at the time), or "didn't finish" (bunny itself was stopped: closed, killed, or the computer went off). Some of its changes are in and some aren't. The lines under it say what it was doing and both ways on, each command on a line of its own: run the same command again (`bunny switch` or `bunny update`) to finish it, or `bunny rollback`, then restart, to go back to just before it. The line goes once one of them is done. See [If you press Ctrl+C](when-things-go-wrong.md#if-you-press-ctrlc). |
| **Undo** | Generations are being saved. | Your disk isn't set up for undo; see [The disk layout](../reference/disk-layout.md). |
| **Kernel** | (only shown after an undo from the boot menu, or when there's a problem) `/boot`'s kernel was put back to match the version you went back to. A `·` line saying "not checked, because /boot can only be read as root" means you ran it as yourself on an encrypted install: run `sudo bunny status` (or with doas) to check the kernel too. | The undo from the boot menu couldn't put `/boot`'s kernel back (the line says why): bunny tries again at the next start, or run `sudo bunny finish-undo` (shown on a line of its own). Or `/boot` starts a kernel this system has no drivers for: hold Esc while starting and pick the older kernel under "Advanced options". |
| **Updates** | The package list (Gentoo's list of packages and versions) is less than a week old. It counts from when Gentoo made the list, so right after installing it can already say "from 18 hours ago". | It's older than a week ("there may be security fixes waiting"): run [`doas bunny update`](update.md) (or with sudo), shown on a line of its own. |
| **Security** | No Gentoo security advisory affects your packages. | The line lists up to five advisories (number and title). Run [`doas bunny update`](update.md) (or with sudo) to get the fixes; the line after it, `glsa-check --dump <number>` with the first advisory's number filled in, shows that advisory in full. |
| **Repositories** | Only shown when Portage has a repository your config doesn't list (added with `eselect repository` or by hand). | It works, but won't come to your next computer: `bunny repo add <name>` records it. |
| **Flatpak** | Only shown when a system-wide Flatpak app isn't in your config's `[flatpak] apps` (installed from the COSMIC Store, `flatpak install`, or a file). It's information, not a problem: bunny never removes it. | Apps from Flathub get one command that keeps them all, `bunny add --flatpak <IDs>`, on a line of its own. Apps from a file or a developer's own repository can't be kept in the config yet, and the line says why. See [Apps you installed yourself](flatpak.md#apps-you-installed-yourself). |
| **Last start** | Every system service OpenRC started when the computer started is running. | A service failed while the computer started and still isn't running. The line names it, and the line under it says what to do: for most, `doas rc-service <name> start` shows why; for `consolefont`, `doas bunny switch` (see ["consolefont failed to start"](when-things-go-wrong.md#consolefont-failed-to-start-at-boot)). Once it's running (started by hand, or at the next start), the line goes. A `·` **Your services** line (`user.you`) is harmless: your per-user services need elogind; it says how to turn them off. |
| **Microcode** | (only shown when there's a problem) | On an Intel computer: the processor runs older microcode than the one installed, so it didn't load at start. `doas bunny switch` rebuilds the startup image with it; then restart. See [Your processor's updates](hardware.md#your-processors-updates-microcode). |
| **Crash** | (only shown when there's a problem; needs root) | Linux crashed in an earlier start (a kernel panic or an "oops") and the firmware kept its last messages. The line says when, and the lines under it what the kernel said, what it usually means, and two commands that keep a copy in `/var/log/pstore` and clear it from the firmware's small storage (then the line goes). A panic that says "Not all CPUs entered broadcast exception handler" is the processor's own error: see ["KERNEL PANIC! … Not all CPUs entered broadcast exception handler"](when-things-go-wrong.md#kernel-panic--not-all-cpus-entered-broadcast-exception-handler). |
| **Hardware** | (only shown when there's a problem; needs root) | The processor reported an error (a "machine check") at this start, usually left over from a crash just before it. `doas dmesg \| grep -i 'hardware error'` shows it. The newest microcode and a BIOS update from the computer's maker fix many. |
| **Firmware** | (only shown when there's a problem; needs root) | A driver asked for a firmware file that isn't installed, so its device (Wi-Fi, Bluetooth, sound, graphics) may not work or may lack features. The line names the file and the driver, and says which package has it (`doas bunny add sys-kernel/linux-firmware`, or `sys-firmware/sof-firmware` for sound) or, if that package is already installed, to update and restart. `regulatory.db` is Wi-Fi's country rules (which channels and power your country allows), from `net-wireless/wireless-regdb`; Linux asks for it at every start, so it's only shown on a computer with Wi-Fi, where without it Wi-Fi keeps to the strictest rules. A `·` **Firmware** line means the file is installed but was asked for before the disk was ready (from the startup image): usually harmless. A driver that asks for its newest firmware first and then loads an older version that is installed (Intel's Wi-Fi does at every start: "Direct firmware load for iwlwifi-…-c99.ucode failed", then "loaded firmware version 101…") isn't shown: nothing is wrong. |
| **Start check** | (only shown where the [start check](#every-start-is-checked) is on) It ran at the end of this start, and again after the computer last woke from sleep, and found nothing wrong: "checked 5 minutes ago, after waking from sleep: nothing wrong". It runs as root, so this line also covers the crashes and firmware that your user can't read. | ⚠ "found 2 problems": `tail -n 20 /var/log/bunny/boot-check.log` shows them, each with what to do. A `·` line means **not checked**, which isn't the same as fine: "not checked since waking from sleep" (it runs about 15 seconds after waking; without elogind it doesn't run after waking at all), "this start wasn't checked" (the service didn't run at the end of this start), "checked … by an older bunny" (right after bunny itself was updated: the older bunny checked this start, but its notes don't say which start, so bunny compares their time with when this start began; the next check, or `doas bunny boot-check`, writes them in the new format), "an older bunny's notes, which don't say which start they're from" (there was no time to compare), or "not run yet" (just turned on: it runs from the next start). `doas bunny boot-check` checks now, on a line of its own. |
| **Secure Boot** | Information only: whether the firmware has Secure Boot on. It's off on Bunny Linux today. | Nothing to do; [Secure Boot](secure-boot.md) says where it stands. |

The **Security** line needs `glsa-check`, from Gentoo's gentoolkit. If it isn't
installed, status says so; `bunny add app-portage/gentoolkit` turns it on.
Advisories arrive with the package list, so it's only as current as your last
`bunny update`.

If you see **"Also starting at boot, not in your config"**, a service was
turned on outside bunny. Add it to `services` in `bunny.toml` to keep it, or
turn it off with `sudo rc-update del <name>`.

If you see **"bunny: not a package, so it doesn't get updates"**, this
system's bunny is the copy the 0.1 alpha installer put in `/usr/local/bin`.
`sudo bunny add app-admin/bunny-bin` (shown on a line of its own) installs
the package and removes the copy (see [Getting
bunny](../start/getting-bunny.md#update-bunny-itself)).

**Crash, Hardware and Firmware need root.** The kernel's messages and the
crashes it kept are root's only, so as your user `bunny status` says, under
**Last start**, that `doas bunny status` checks these too:

```sh
doas bunny status
```

**What these lines can't see:**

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

## Every start is checked

bunny checks each start by itself and writes down what went wrong, so you
don't have to catch a message as it scrolls past. To read it:

**On your Bunny system, as your user:**

```sh
tail -n 20 /var/log/bunny/boot-check.log
```

You should see one block per start, the newest last. A good start looks
like this:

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

The same check, right now (it adds a block to the log too):

```sh
doas bunny boot-check
```

**How it works.** A small service, `bunny-boot-check`, starts last, after
every other service OpenRC starts with the computer. It runs `bunny
boot-check`, which reads the same things as the **Last start** and
**Microcode** lines above, writes a block to `/var/log/bunny/boot-check.log`
(the last 60 starts are kept), and remembers what it found in
`/var/lib/bunny/boot-check.toml`, which is how it knows "new" from "also at
the start before". It takes a fraction of a second and never stops the
computer from starting: if bunny isn't there or can't write the log, you see
one line at start-up and the computer carries on.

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
bunny, from before it noted the start's ID, don't have it; for those, bunny compares
when they were written with when this start began (`btime` in `/proc/stat`)
and says "checked … by an older bunny" instead of "wasn't checked".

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

**In [developer mode](../reference/developer-mode.md),** a start with
something new is also kept as a recording for `bunny report`; with `report =
"auto"`, it's sent by itself once the network is up. See [Problems at
start-up](../reference/developer-mode.md#problems-at-start-up).

**Turning it off.** It's on unless you say otherwise. To turn it off, add
this to `/etc/bunny/bunny.toml`:

```toml
[boot]
check = false
```

then `doas bunny switch`. The plan shows "Checking each start: turned off";
the service and the sleep script go, and the log stays. Skipping it costs you nothing at start
up; you just lose the written record (`bunny status` still reads the last
start when you run it).

> **Check your own system:** `rc-update show default | grep bunny-boot-check`
> shows `bunny-boot-check | default` when it's on. Nothing there? Run `doas
> bunny switch`: the plan adds it (shown as "Checking each start").

**What it can't see yet:** the same things as **Last start** above (a crash
in the previous start, firmware that didn't load, a service that stopped by
itself later), and anything after it runs: a service started by hand later,
or a problem in your desktop after you log in. It checks the start it runs
in, so a start that never got as far as OpenRC's services (stuck in the boot
menu or at the disk password) leaves no block; the boot menu's undo entries
are for that (see [Undo a change](undo.md#if-the-system-doesnt-start-at-all)).

## In scripts and scheduled checks

```sh
bunny status --check
```

Prints the same screen, then exits with code 1 if anything is marked ⚠ or ✗
(0 when everything is in order), so a script or a scheduled job can tell
something needs a look.

## See exactly what's different

```sh
bunny diff
```

```
Comparing /etc/bunny/bunny.toml with this system.

Packages
  config only   media-video/mpv   (in your config, not installed yet)
  system only   app-text/tree   (installed outside bunny; a switch would remove it)

Services at boot (OpenRC)
  system only   rsyncd   (turned on outside bunny; a switch leaves it alone)

To make the system match your config:
    bunny switch

(`bunny plan` shows exactly what that switch would do.)

To keep the system as it is instead:
  Edit /etc/bunny/bunny.toml:
    • add to `packages`: "app-text/tree"
    • take out of `packages`: "media-video/mpv"
    • add to `services`: "rsyncd"
  Then accept the installed versions:
    bunny lock
```

If Bunny Linux's own package repository is still set up with its old
address (from before it moved to `bunny-linux` on GitHub), `diff` lists it
under **Repositories** as "bunny's old address"; the next `bunny switch`
updates it.

**config only** means it's in `bunny.toml` but not on the system;
**system only** means the opposite. For each difference you get both ways to
fix it, and you choose:

- **Your config is right:** run `bunny switch`.
- **The system is right** (you installed something on purpose and want to
  keep it): make the edits it lists, then `bunny lock`. Nothing gets
  installed or removed.

For USE flags, only the flags that differ are shown, as "wayland on" or
"telemetry off".
