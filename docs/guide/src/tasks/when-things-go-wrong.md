# When something goes wrong

*For anyone who saw a ✗ line, an error, or a computer that won't start.
Before this: whatever you were doing. After this: [Check that everything is
in order](status.md), all ✓.*

First: don't worry. bunny saves your system before every change, so almost
nothing here can leave you stuck. This page goes through what you might
see, from the most common to the rarest, and what to do about each.

## bunny explains it for you

When emerge (Portage's tool) stops during a `switch` or `update`, bunny reads
its message and tells you what it means:

```
emerge stopped, so the changes weren't installed.

Here's what happened:

✗ swtpm needs gnutls built with these features turned on: pkcs11, tools.
  This only rebuilds gnutls; nothing else changes.
  Fix: add this to your bunny.toml, then run `bunny switch` again:
       [pkg."net-libs/gnutls"]
       use = ["pkcs11", "tools"]

Nothing is lost: your old files are backed up in /var/lib/bunny/backups/…
The system before this change is saved in /.snapshots/… (see `bunny rollback list`).
```

Do what the **Fix** says and run the same command again.

## If you press Ctrl+C

It's safe to stop bunny at any point:

- **At a question** ("Apply these changes?", "Install these?"), Ctrl+C
  counts as **no**: nothing is installed, and `bunny.toml` is put back as it
  was.
- **While it's installing**, emerge stops, and bunny says how far it got:

  ```
  ✗ Stopped with Ctrl+C while installing.
    101 of 102 packages finished installing.
    www-client/firefox was in progress and didn't.
    Your config still lists www-client/firefox, so `bunny status`
    will show it as not applied yet.

  Two ways on from here:
    • Undo the whole attempt: `bunny rollback`, then restart. …
    • Finish it later: `bunny switch` picks up where this stopped.
  ```

  Until you do one of the two, `bunny status` reminds you, with the same
  two ways on:

  ```
  ⚠ Unfinished    a switch was stopped with Ctrl+C
                  Started Dec 18, 5:20 AM (3 minutes ago).
                  It was doing: + firefox
                  Some of its changes are in, some aren't. To finish it:
                    sudo bunny switch
                  Or undo it (back to just before it), then restart:
                    sudo bunny rollback
  ```

  The same line shows if a switch or update stopped any other way part-way
  (emerge failed, or bunny was closed or the computer went off). Your
  `bunny.toml` and `bunny.lock` are left as they were; `bunny.lock` is
  only brought up to date once a switch finishes.

  Running the same command again finishes it wherever it stopped, even
  if the power went off while bunny was installing or removing packages, or
  after the packages were done. Its preview then starts with what's left:

  ```
  A switch didn't finish (it was doing: - go).
    A switch finishes it: what's listed below, and packages that were still
    waiting to be installed.

  Packages not in your config (would be removed):
    - dev-lang/go
  ```

  When nothing else differs from your config, it says "Everything else
  already matches your config. A switch installs what was still waiting (if
  anything was), runs its last steps again (services, the boot menu) and
  clears the note." Say yes. If packages were still waiting, bunny lists them
  and asks "Install these?" before it installs them. Then the Unfinished line
  goes.

  (bunny 0.3.0 and older could leave out packages that were still waiting.
  The next `doas bunny update` installs them.)
- **During `bunny install`** (on the live USB), bunny stops what's running
  in the new system, unmounts it and locks the disk again, so the same
  `bunny install` command can be run again from the beginning. See
  [If the install goes wrong](../start/install-problems.md#while-it-installs).

## If the disk is full

bunny writes each file it manages (make.conf, its package.use and
repos.conf files, the world file, the sudo or doas file, your `[files]`)
beside the old one first and only then swaps it in. So a full disk never
leaves half a file: the old one stays as it was, and its copy is in the
switch's backup folder (`/var/lib/bunny/backups/<time>/`). bunny says what
happened:

```
✗ Couldn't write /etc/portage/make.conf: the disk is full, so the file was
  left as it was. Free some space (`bunny clean` removes old versions you
  don't need), then run the same command again
```

Free some space (`bunny clean`, or `df -h /` to see what's full), then run the
same command again. A read-only disk is explained the same way ("the disk is
mounted read-only"); restarting usually fixes that.

If the disk fills up part-way through the files a switch writes before it
installs anything (make.conf, the profile, package.use,
package.accept_keywords, package.license, the world file), bunny puts back
the ones it had already changed, as if you'd said no, and removes the
snapshot it took for this switch. `bunny add` and `bunny remove` put
`bunny.toml` back too. Nothing has changed, so free some space and run the
same command again.

If even putting them back fails (the disk is still full), bunny says so and
where the copies from before the switch are. Free some space, then run
`bunny rollback` to go back to the snapshot taken just before.

## Messages from outside bunny

If you ran `emerge` yourself and got something confusing, paste it into
bunny:

```sh
bunny explain
```

Paste the message, then press **Ctrl+D**. Or save it to a file and run
`bunny explain file.txt`.

## What bunny recognises

| emerge says | What it means |
|---|---|
| "USE changes are necessary" / "Change USE" | A program needs another one built with certain features. bunny gives you the exact lines to add. |
| keyword changes with `~amd64` | It's only available as a **testing** version. |
| keyword changes with `9999` or `**` | ⚠ emerge wants **unreleased development code**. Don't accept it; bunny tells you how to find the real problem. |
| "have been masked" | Gentoo **blocked it on purpose**; bunny shows Gentoo's reason. |
| "slot conflict" | Two programs need **different versions** of the same thing. Each conflict is shown on its own, with which version each program wants. When it's a prebuilt package wanting an older version, that's Gentoo's prebuilt packages being built at different times: `bunny update` usually fixes it within days, or compile that one package (`prebuilt = false`). |
| "circular dependencies" | **Packages that need each other to be built** (on a fresh system: glib → docutils → pillow → harfbuzz → glib, when the prebuilt glib is a revision behind). bunny first offers to install Gentoo's prebuilt copies of them, which usually breaks the circle, and asks emerge again. If that doesn't do it, add the newest things in two steps (switch without them first). |
| "skipped due to a dependency conflict" | ℹ emerge **left out one update for now** and carried on without it. Nothing to do: it usually comes in with a later `bunny update`. bunny never shows this as the reason a switch stopped, and never suggests compiling something to get it. When there are several, bunny shows them as one line ("emerge left out 12 updates for now (…)") with the command that lists each one; `--verbose` shows them all. |
| `[blocks B]` | Two programs **can't be installed together**. |
| "Fetch failed" | A **download failed**: check your connection, try later. When the server answered 404 (the file isn't there any more), bunny says so: it's not your connection, the package's recipe points at an old address. Remove the package for now and add it back once its repository is fixed. When the computer couldn't look the server up at all ("Temporary failure in name resolution"), bunny says that instead: the server is fine, so check DNS (another big download such as a Steam update, a Pi-hole's lookup limit, Tailscale's MagicDNS). |
| "Failed to emerge" / "Failed to install" | A package **couldn't be built or installed**. emerge's short output only names its log, so bunny reads the end of that log to say why: a failed download, or which step broke (compiling, installing). Otherwise it tells you the `tail` command to read the log yourself. |
| `Traceback (most recent call last)` | **emerge itself crashed** (an error inside Portage, not your config), usually while downloading. Run the same command again; bunny shows Portage's one-line error, not the whole Python trace. |
| "no ebuilds to satisfy" / "don't exist" | **No package by that name**, usually a typo. |

When emerge stops, bunny lists the problems under "Here's what happened".
Notes emerge also printed (a skipped update, news) come after them, under
"emerge also mentioned (not why it stopped)", so they aren't mistaken for
the cause.

If bunny doesn't recognise a message, it says so instead of guessing. Please
[share it](https://github.com/bunny-linux/bunny-linux/issues) so it can learn it.

## Typos are caught early

If `bunny.toml` asks for a package that doesn't exist, `switch` stops before
changing anything:

```
✗ These packages don't exist in your package repositories:
  ? app-misc/tmuxx
```

`bunny check` says the same with the closest real names, and which file and
line the name is on:

```
✗ 1 package in the config doesn't exist in your package repositories:
  • app-misc/tmuxx: did you mean app-misc/tmux?
    Where: /etc/bunny/bunny.toml, line 4
```

## "bunny.toml has a mistake in it"

> **If you see this:** `✗ /etc/bunny/bunny.toml has a mistake in it` (or
> your host file, `hosts/<name>.toml`), then `TOML parse error at line …`.

Nothing was changed: bunny stops before doing anything when it can't read
the config. The message names the file, shows the line, and ends with two
lines from bunny: **In plain words** (what the reader's message means) and
**Fix** (what to change). **On your system**, open the file it names at
the line it says:

```
doas nano +5 /etc/bunny/bunny.toml
```

(`+5` opens nano on line 5.) Then check it, which changes nothing:

```
bunny check
```

You should see `✓ … looks good.` The most common slips:

| The reader says | What it is | The fix |
|---|---|---|
| `invalid array`, `expected ]` | A list isn't closed, or two items have no comma between them. The reader points at the line *after*; bunny says which line to look at. | Add the `]` or the comma. |
| `invalid basic string` | A `"` without its partner. | Add the closing `"`. |
| `unknown field` | A setting or `[section]` name bunny doesn't know, usually a typo. | Use the name bunny suggests ("The closest one is …"). |
| `unknown field` for `packages` or `services` | It's below a `[section]` header, so TOML reads it as part of that section. | Move it above the first `[section]`. |
| `invalid type … expected a sequence` | A list written as one value. | Put it in square brackets: `packages = ["…"]`. |
| `invalid type … expected a boolean` | `"yes"` or `"true"` in quotes. | Write `true` or `false`, without quotes. |
| `duplicate key` | The same setting or `[section]` twice in one file. | Keep one. |

**What it can't do yet:** a rarer slip gets the reader's message and the
line, without "In plain words". If a message leaves you guessing, that's a
bug in bunny: [tell us](../start/helping-test.md), with the message.

## "The download didn't match Gentoo's signed list of files"

`bunny update` downloads the package tree from one of Gentoo's mirrors and
checks it against a list Gentoo signs. If a mirror is in the middle of
updating, one file can be newer than the list, and Portage refuses the whole
download to keep you safe:

```text
✗ Couldn't sync the package tree, so nothing was changed.
  The download didn't match Gentoo's signed list of files. That usually means
  the mirror was being updated at that moment, …
```

Nothing is wrong with your computer or your connection. Wait a few minutes
and run `bunny update` again; it usually gets a finished mirror.

## "glibc can't go back to an older version"

glibc is the library nearly every program on your computer needs. It refuses
to be replaced by an older version, because programs made for the newer one
would stop working.

**Why it comes up:** Gentoo's prebuilt packages are often newer than the
package list on your computer. One of them can bring a newer glibc along,
which your list doesn't know yet, or still calls a testing version. Going by
the list, Portage then wants to go back to the older one.

**What bunny does:** it keeps out every glibc older than the one you have, so
this doesn't come up. You don't have to do anything.

> **If you see this:** `✗ glibc can't go back to an older version, so emerge
> stopped.` usually comes from running plain `emerge`. Your system is fine and
> keeps the glibc it has. Get a newer package list, tomorrow if yours is from
> today:
>
> ```sh
> sudo bunny update
> ```
>
> A good result ends with `✓ Updated.`

**bunny 0.3.0 and older** don't keep it yet: there, a switch (also the first
one, during an install) can stop at glibc. The same command, the
next day, fixes it. After an install that stopped, run `sudo bunny switch`
once more after it.

## When a big download slows everything down

A big download (a Steam game, a large update) can use the whole connection.
Then everything else waits, including the lookups that turn server names
into addresses (DNS), and bunny's downloads fail with "couldn't look up the
download servers' addresses". With a Pi-hole on the network, one busy
computer can also pass its limit of lookups a minute and be cut off for a
while. This isn't bunny's doing, but two settings help:

- **A download limit in Steam**: Steam → Settings → Downloads → "Limit
  download speed", a bit below your connection's speed.
- **Smart queue management (SQM) on your router**, if it has it (OpenWrt:
  the `luci-app-sqm` package). It keeps a big download from crowding out
  everything else, on every computer at once.

Then run the bunny command again.

## "user.you failed to start" when you log in

OpenRC starts your per-user services at every login, and they need
`XDG_RUNTIME_DIR`, which only elogind sets. On a system without it (Bunny
Linux's minimal install) that fails with "ERROR: user.you failed to start".
Nothing is broken, and new installs turn it off. On an older install, turn it
off yourself: in `/etc/rc.conf`, set

```
rc_autostart_user="NO"
```

## "consolefont failed to start" at boot

> **If you see this:** `setfont: ERROR kdfontop.c:183 put_font_kdfontop:
> Unable to load such font with such kernel version`, then
> `ERROR: consolefont failed to start`, while the computer starts.

**On your system**, as your user, switch once and restart:

```
doas bunny switch
doas reboot
```

You should see the plan list "Console font" with "load it once the graphics
driver has the screen, not before". After the restart the error is gone and
the text console uses bunny's font. To check without restarting:

```
doas rc-service consolefont restart
```

should print `* Setting console font [bunny] ... [ ok ]` (or `bunny-2x` on a
big screen).

**Why it happens.** The console font service loads bunny's font
early in startup. On some laptops (Intel graphics, seen on a 2560×1600
screen) the graphics driver takes over the screen at that same moment, and
for a split second the console can't take any font: the kernel says no, and
`setfont` reports it as "such kernel version", which has nothing to do with
your kernel's version. Loaded a moment later, the same font works.

bunny fixes it with one line in `/etc/conf.d/consolefont`:

```
rc_need="udev-settle"
```

`udev-settle` is the service that waits until udev has set up every device,
the graphics card included, so the font service now starts after it. Your
startup doesn't get slower in practice: udev is busy setting up devices
then anyway. bunny only adds the line when `/etc/init.d/udev-settle` exists
(it comes with udev).

**Big screens get a bigger font.** bunny's font is 8×16 dots, which is
tiny on a 2560×1600 screen. On a screen 1440 dots tall or taller, bunny
uses a double-size copy, `bunny-2x` (16×32, the size the kernel picks there
by itself), so the console stays readable. It looks at the screen when you
switch, so if you move the disk to a computer with a different screen,
switch once there.

**What it can't do yet.** The live USB doesn't have the fix until the
next release, so you may still see the error there (it's harmless: the
kernel's own font is used). Check which font your console uses:

```
doas showconsolefont -i
```

It prints the font's width and height: 16 and 32 with `bunny-2x`, 8 and 16
with `bunny`.

## "KERNEL PANIC! … Not all CPUs entered broadcast exception handler"

> **If you see this:** the screen goes dark with "KERNEL PANIC! Please
> reboot your computer. Timeout: Not all CPUs entered broadcast exception
> handler", often when the charger is pulled or plugged in, or under load.

The processor itself reported an error (a "machine check"), and Linux
stopped to keep your files safe. It's not something a program did. Hold
the power button to turn the computer off, and start it again.

**Then, on your system, as your user**, check that the processor's newest
microcode loads:

```
doas dmesg | grep microcode
```

Only one line ("Current revision")? The processor is running the old
microcode from the computer's firmware. Switch and restart:

```
doas bunny switch
doas reboot
```

The plan installs Intel's microcode and rebuilds the startup image with it
(see [Your processor's updates](hardware.md#your-processors-updates-microcode)).
After the restart, `doas dmesg | grep microcode` should also say "Updated
early from".

**If it still happens** with the newest microcode loaded: look for a BIOS
update from the laptop's maker, and [send a report](../start/helping-test.md) with
what you were doing when it happened.

## If emerge suggests something risky

emerge sometimes offers to "fix" a problem by writing changes to
`/etc/portage` and asks "Would you like to add these changes to your config
files?". If the suggestion includes `9999` or `**`, answer **No**. Those are
untested development versions. Run the command again and look at the actual
problem (or paste it into `bunny explain`).
