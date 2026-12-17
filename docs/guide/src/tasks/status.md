# Check that everything is in order

```sh
bunny status
```

It changes nothing and doesn't need your password. Each line is one thing
bunny keeps an eye on:

| Line | ✓ means | If it's ⚠ or ✗ |
|---|---|---|
| **Config** | The system matches `bunny.toml`. | Something isn't applied yet, or was installed outside bunny (say, with `emerge` directly). The line counts the changes it lists ("3 changes not applied yet: + tree, tidier boot menu, console font"; a long list ends "and 4 more"). Run `bunny diff` to see them all. |
| **Versions** | Installed versions match `bunny.lock`. | `bunny switch` puts them back; `bunny lock` accepts them as they are. If it says packages are "not in bunny.lock yet" (installed outside bunny), `bunny switch` records them. |
| **Last change** | (just information) | If it says to restart (after a rollback, or to use a new kernel or NVIDIA driver), run `doas reboot` (or `sudo reboot`). |
| **Undo** | Generations are being saved. | Your disk isn't set up for undo; see [The disk layout](../reference/disk-layout.md). |
| **Kernel** | (only shown after an undo from the boot menu, or when there's a problem) `/boot`'s kernel was put back to match the version you went back to. A `·` line saying "not checked, because /boot can only be read as root" means you ran it as yourself on an encrypted install: run `sudo bunny status` (or with doas) to check the kernel too. | The undo from the boot menu couldn't put `/boot`'s kernel back (the line says why): bunny tries again at the next start, or run `sudo bunny finish-undo` (shown on a line of its own). Or `/boot` starts a kernel this system has no drivers for: hold Esc while starting and pick the older kernel under "Advanced options". |
| **Updates** | The package list (Gentoo's list of packages and versions) is less than a week old. It counts from when Gentoo made the list, so right after installing it can already say "from 18 hours ago". | Run [`bunny update`](update.md). |
| **Security** | No Gentoo security advisory affects your packages. | Run [`bunny update`](update.md) to get the fixes. `glsa-check --dump <number>` shows an advisory in full. |
| **Repositories** | Only shown when Portage has a repository your config doesn't list (added with `eselect repository` or by hand). | It works, but won't come to your next computer: `bunny repo add <name>` records it. |
| **Flatpak** | Only shown when a system-wide Flatpak app isn't in your config's `[flatpak] apps` (installed from the COSMIC Store, `flatpak install`, or a file). It's information, not a problem: bunny never removes it. | Apps from Flathub get one command that keeps them all, `bunny add --flatpak <IDs>`, on a line of its own. Apps from a file or a developer's own repository can't be kept in the config yet, and the line says why. See [Apps you installed yourself](flatpak.md#apps-you-installed-yourself). |
| **Last start** | Every system service OpenRC started when the computer started is running. | A service failed while the computer started and still isn't running. The line names it, and the line under it says what to do: for most, `doas rc-service <name> start` shows why; for `consolefont`, `doas bunny switch` (see ["consolefont failed to start"](when-things-go-wrong.md#consolefont-failed-to-start-at-boot)). Once it's running (started by hand, or at the next start), the line goes. A `·` **Your services** line (`user.you`) is harmless: your per-user services need elogind; it says how to turn them off. |
| **Microcode** | (only shown when there's a problem) | On an Intel computer: the processor runs older microcode than the one installed, so it didn't load at start. `doas bunny switch` rebuilds the startup image with it; then restart. See [Your processor's updates](hardware.md#your-processors-updates-microcode). |
| **Crash** | (only shown when there's a problem; needs root) | Linux crashed in an earlier start (a kernel panic or an "oops") and the firmware kept its last messages. The line says when, and the lines under it what the kernel said, what it usually means, and two commands that keep a copy in `/var/log/pstore` and clear it from the firmware's small storage (then the line goes). A panic that says "Not all CPUs entered broadcast exception handler" is the processor's own error: see ["KERNEL PANIC! … Not all CPUs entered broadcast exception handler"](when-things-go-wrong.md#kernel-panic--not-all-cpus-entered-broadcast-exception-handler). |
| **Hardware** | (only shown when there's a problem; needs root) | The processor reported an error (a "machine check") at this start, usually left over from a crash just before it. `doas dmesg \| grep -i 'hardware error'` shows it. The newest microcode and a BIOS update from the computer's maker fix many. |
| **Firmware** | (only shown when there's a problem; needs root) | A driver asked for a firmware file that isn't installed, so its device (Wi-Fi, Bluetooth, sound, graphics) may not work or may lack features. The line names the file and the driver, and says which package has it (`doas bunny add sys-kernel/linux-firmware`, or `sys-firmware/sof-firmware` for sound) or, if that package is already installed, to update and restart. `regulatory.db` is Wi-Fi's country rules (which channels and power your country allows), from `net-wireless/wireless-regdb`; Linux asks for it at every start, so it's only shown on a computer with Wi-Fi, where without it Wi-Fi keeps to the strictest rules. A `·` **Firmware** line means the file is installed but was asked for before the disk was ready (from the startup image): usually harmless. |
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
`sudo bunny add app-admin/bunny-bin` installs the package and removes the
copy (see [Getting bunny](../start/getting-bunny.md#update-bunny-itself)).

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

Planned: a check that runs after every start and writes this to a log on
its own (roadmap item 19b).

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
