# Check that everything is in order

*For anyone who wants to know whether their system is in good shape: after
any change, or whenever something feels off. Before this: [What to do
first](../start/after-installing.md). After this: whatever page a ⚠ or ✗
line points to, or [Update your system](update.md) when it's all ✓.*

One command checks your whole system and tells you what to do about
anything that's wrong. It changes nothing and doesn't need your password.

**On your Bunny system, as your user:**

```sh
bunny status
```

**What you should see:** a column of lines, each starting with a mark, and
last of all **"Everything is in order."** If that's your last line, you're
done: nothing needs you.

## A healthy result

This is a healthy system, checked as your user. Your numbers, dates and
times will differ:

<!-- The block below is checked by a unit test in crates/bunny/src/status.rs
     (guide_healthy_example_is_what_bunny_prints): change both together. -->

```text
✓ Config        the system matches your config
✓ Versions      all 812 packages match bunny.lock
· Last change   a switch, Nov 17, 9:15 AM (1 day ago)
✓ Undo          1 generation saved, newest Nov 17, 9:15 AM
                `bunny rollback list` shows them.
✓ Updates       package list from 2 days ago
✓ Security      no Gentoo security advisories affect this system
✓ Last start    every system service started
                `doas bunny status` also checks for crashes and firmware.
✓ Start check   checked 3 hours ago: nothing wrong
· Secure Boot   off
                To turn it on: `secure_boot = true` under [boot] in the host
                file, `bunny apply`, then `bunny secure-boot enroll` (the
                Guide's "Secure Boot" page).

Everything is in order.
```

The marks:

- **✓** fine.
- **·** information only. Nothing to do: "Secure Boot off" is not a
  problem, it just says how to turn it on if you want it.
- **⚠** needs a look.
- **✗** something's broken.

Your screen may have a few lines more or fewer: some only appear on some
systems (**Security** needs gentoolkit, **Start check** needs the start
check, which a switch sets up), and many only when there's something to say.
[bunny status, line by line](../reference/status.md) lists them all.

## A line marked ⚠ or ✗: what to do

When something needs you, the last line reads **"Things marked ⚠ or ✗ need
a look; the line under each says what to do."**

1. **Read the lines under it.** They say what happened and what to do, and
   any command to run is on a line of its own, so you can copy it whole. A
   command that ends in ` \` goes on over the next line: copy all its
   lines together.
2. **Run the command it gives** (in the same terminal, as your user; it says
   `doas` when it needs your password).
3. **Want to know more first?** Find the line's name below: each links to
   what it means, every message it can show, and the page with the fix.
4. **Check it worked:** run `bunny status` again. That line is ✓ now, or
   gone, and the last line reads "Everything is in order."

| Line | What it watches | More |
|---|---|---|
| **Config** | The system matches your `bunny.toml` | [Config](../reference/status.md#config) |
| **Versions** | Installed versions match `bunny.lock` | [Versions](../reference/status.md#versions) |
| **Last change** | What bunny did last, and a restart it needs | [Last change](../reference/status.md#last-change) |
| **Unfinished** | A switch or update that stopped part-way | [Unfinished](../reference/status.md#unfinished) |
| **Undo** | Generations are being saved | [Undo](../reference/status.md#undo) |
| **Kernel** | `/boot`'s kernel after an undo from the boot menu | [Kernel](../reference/status.md#kernel) |
| **Updates** | The package list is less than a week old | [Updates](../reference/status.md#updates) |
| **Security** | Gentoo's security advisories | [Security](../reference/status.md#security) |
| **Last start** | Every service started when the computer did | [Last start](../reference/status.md#last-start) |
| **Microcode** | Your processor's updates loaded | [Microcode](../reference/status.md#microcode) |
| **Crash** | Linux crashed in an earlier start | [Crash](../reference/status.md#crash) |
| **Hardware** | The processor reported an error | [Hardware](../reference/status.md#hardware) |
| **Firmware** | A driver is missing a firmware file | [Firmware](../reference/status.md#firmware) |
| **Start check** | The check that runs after every start | [Start check](../reference/status.md#start-check) |
| **bunny** | bunny itself gets updates | [bunny: not a package](../reference/status.md#bunny-not-a-package) |
| **Repositories** | Repositories added outside bunny | [Repositories](../reference/status.md#repositories) |
| **Flatpak** | Flatpak apps installed outside your config | [Flatpak](../reference/status.md#flatpak) |
| **Secure Boot** | Whether Secure Boot is on | [Secure Boot](../reference/status.md#secure-boot) |
| **⚠ The disk is 92% full** | The disk has room (shown after the last line) | [Free up space](free-space.md) |

> **If you see this:** "Everything is in order." followed by "⚠ The disk is
> 92% full". The system is fine; the disk is nearly full. Old generations
> usually take the most room: `bunny clean --keep 3` removes all but the
> newest 3. More ways: [Free up space](free-space.md).

## Check the parts that need root

Three lines (**Crash**, **Hardware** and **Firmware**) read things only root
can: the kernel's messages and the crashes it kept. As your user, the line
under **Last start** says so. On an encrypted install, **Kernel** needs root
too (it says "not checked" as your user). To check them too:

**On your Bunny system, as your user (it asks for your password):**

```sh
doas bunny status
```

**What you should see:** the same screen. A crash, a hardware error or a
missing firmware file adds its own ⚠ line; none of them means none was
found. If the start check is on, its ✓ line already covers these: it ran as
root at the end of the start.

## See what went wrong at the last start

bunny checks each start by itself and writes down what went wrong, so you
don't have to catch a message as it scrolls past.

**On your Bunny system, as your user:**

```sh
tail -n 20 /var/log/bunny/boot-check.log
```

**What you should see:** one block per start, the newest last. A good start
looks like this:

```text
== 2026-12-17 09:20 UTC · kernel 6.12.58-gentoo-dist
✓ Nothing went wrong: every system service started.
```

A start with a problem says what happened, whether it's new, and the command
that fixes it, on a line of its own. To check right now (it adds a block to
the log too):

```sh
doas bunny boot-check
```

No log at all (`No such file or directory`)? The start check isn't set up:
`doas bunny switch` adds it. How it works, the check after waking from sleep,
and how to turn it off: [Every start is
checked](../reference/status.md#every-start-is-checked).

## See exactly what's different

When **Config** or **Versions** is ⚠, this shows each difference, with both
ways to fix it.

**On your Bunny system, as your user:**

```sh
bunny diff
```

**What you should see** (your packages will differ):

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

**config only** means it's in `bunny.toml` but not on the system;
**system only** means the opposite. For each difference you get both ways to
fix it, and you choose:

- **Your config is right:** run `bunny switch`.
- **The system is right** (you installed something on purpose and want to
  keep it): make the edits it lists, then `bunny lock`. Nothing gets
  installed or removed.

For USE flags, only the flags that differ are shown, as "wayland on" or
"telemetry off".

Everything a switch would change has a line of its own, so `diff` never
says the system doesn't match without saying where. Two parts can show up
even when you haven't changed anything:

- **Other settings** are the parts of `bunny.toml` that bunny looks after
  outside Portage: Flatpak apps and remotes, the firewall's rules, dark by
  default, the DNS cache, your Secure Boot keys and the start check. Each
  line says **config only** or **system only**, like the rest.
- **Still to set up by bunny** is what every Bunny system gets, whatever
  your config says, and this one doesn't have yet: the console font that
  draws ✓ ✗ ⚠, waiting for udev at every start, the newest microcode in the
  startup image, a tidier boot menu. A system that was installed some other
  way, or put back with an undo to before bunny added one of these, shows
  them. `bunny switch` sets them up; there's nothing to edit.

For example, on a plain Gentoo system that bunny hasn't switched yet:

```
Comparing bunny.toml with this system.

Other settings
  config only   the bunny-boot-check service   (checks each start; not set up
                yet)

Still to set up by bunny (on every Bunny system)
  + console font: use it on the console (/etc/conf.d/consolefont)
  + each start waits until udev, which loads the drivers, is ready

To make the system match your config:
    bunny switch
```

If Bunny Linux's own package repository is still set up with its old
address (from before it moved to `bunny-linux` on GitHub), `diff` lists it
under **Repositories** as "bunny's old address"; the next `bunny switch`
updates it.

**Check it worked:** after `bunny switch` or `bunny lock`, run `bunny
status`: **Config** and **Versions** are ✓.

## What it can't do

- **It doesn't fix anything itself.** It says what to run; you run it.
- **It doesn't see everything.** A crash the firmware didn't keep (a sudden
  power loss), a service that started and then stopped by itself, and
  anything in your desktop or apps after you log in. The full list, with a
  command to check your own computer: [What these lines can't
  see](../reference/status.md#what-these-lines-cant-see).
- **It's a snapshot.** It reads the system when you run it; a scheduled job
  can run `bunny status --check`, which exits with 1 when anything needs a
  look (see [In scripts and scheduled
  checks](../reference/status.md#in-scripts-and-scheduled-checks)).

*Last checked with bunny 0.2.0.*
