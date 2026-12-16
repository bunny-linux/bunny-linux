# The boot animation

*For anyone with Bunny Linux installed who'd rather see a calm screen than
scrolling text when the computer starts. Before this: an installed system
([Install Bunny Linux](../start/installing.md)). After this: back to
[Everyday tasks](status.md), or [Undo a change](undo.md) if you want it
gone.*

**What you'll have at the end:** the computer starts on a black screen with
the Bunny Linux logo and a thin progress line under it. If your disk is
encrypted, the password is asked on that same screen, as a row of dots.
Restarting and shutting down show the logo with a small spinner. Press
**Esc** at any point to see the text underneath.

![Starting: the logo and a thin progress line, "esc · details" at the bottom](../images/boot-animation-boot.png)

> **New in 0.3.** This page describes the `next/0.3` version of bunny. The
> logo is a placeholder until the artist's is ready.

## Turn it on

**On your new system**, open your config:

```sh
doas nano /etc/bunny/bunny.toml
```

Add this under `[boot]` (make the `[boot]` line if the file doesn't have
one yet):

```toml
[boot]
splash = true
```

Save (`Ctrl+O`, Enter, `Ctrl+X`), then see what it will do:

```sh
bunny plan
```

You should see, among the rest:

```text
  + sys-boot/plymouth   (from [boot] splash: the boot animation)
  + sys-boot/plymouth-openrc-plugin   (from [boot] splash: the boot animation)
…
Versions to accept beyond stable ones ([pkg] keywords):
  ~ sys-boot/plymouth-openrc-plugin: stable only → ~amd64   (from [boot] splash: the boot animation)
…
Kernel options ([boot] kernel_options, /etc/default/grub):
  + quiet
  + splash
  + loglevel=3
  + vt.global_cursor_default=0
…
Boot animation ([boot] splash):
  + Bunny Linux's look for Plymouth (/usr/share/plymouth/themes/bunny)
  ~ Plymouth's theme: bunny (/etc/plymouth/plymouthd.conf)
  + Plymouth in the startup image (/etc/dracut.conf.d/bunny-splash.conf)
  The startup image is rebuilt, so the change shows from the next start.
```

Then make the change:

```sh
doas bunny switch
```

It installs Plymouth, puts the look in place, and ends with
"Rebuilding the startup image with the boot animation…" (or "…with the
console's keyboard layout and font, and the boot animation…" if the console
font's setting is new too: one rebuild does both) and the note "The
boot animation shows from the next start." Restart to see it:

```sh
doas reboot
```

The restart itself already shows the logo and "Restarting…" (Plymouth is
installed now); the next start shows the progress line.

## What each part does

The pieces, in the order the computer meets them:

- **Plymouth** is the program that draws the boot screen. It starts inside
  the **startup image** (the small system, also called the initramfs, that
  the boot menu loads with the kernel; it unlocks your disk and finds your
  system before anything else runs). That's why bunny tells dracut, the
  program that builds the startup image, to include Plymouth
  (`/etc/dracut.conf.d/bunny-splash.conf`) and rebuilds it during the
  switch. Without that, the animation would only start halfway through, and
  the disk password would be asked as text.
- **The kernel options** `quiet splash loglevel=3 vt.global_cursor_default=0`
  tell the kernel to keep its own messages off the screen (`quiet`,
  `loglevel=3` still shows real errors), to start Plymouth (`splash`), and to
  hide the blinking text cursor so nothing flickers between screens. bunny
  adds them to your `[boot] kernel_options`, so they work the same with
  GRUB and with Limine.
- **The look** is a Plymouth *theme* called `bunny`, in
  `/usr/share/plymouth/themes/bunny`: a description file and a few images.
  `/etc/plymouth/plymouthd.conf` says which theme Plymouth uses; bunny sets
  `Theme=bunny` there and keeps anything else in that file.

<!-- OpenRC -->
> **OpenRC:** `sys-boot/plymouth-openrc-plugin` lets OpenRC tell Plymouth
> how far start-up has got (that's what moves the progress line) and start
> Plymouth's screen when the computer shuts down or restarts. bunny adds it
> with Plymouth. Without it the progress line wouldn't move and shutting
> down would show text.
>
> Gentoo only has a *testing* version of the plugin (one not yet marked
> stable, called `~amd64`), so bunny accepts that for this one package; the
> plan shows it under "Versions to accept beyond stable ones".
>
> When it's installed, the plugin prints "The 'rc_interactive' feature in
> /etc/rc.conf must be disabled for Plymouth work properly". It's already
> off unless you turned it on. Check with
> `grep '^rc_interactive' /etc/rc.conf`: no output, or `rc_interactive="NO"`,
> means it's off. If it says `"YES"`, change it to `"NO"`.
<!-- /OpenRC -->

The other screens:

![Restarting: the logo, a small spinner and "Restarting…"](../images/boot-animation-reboot.png)

![The disk password: the logo, a row of dots as you type, and the question under it](../images/boot-animation-pw.png)

## See the text underneath

Press **Esc** while the animation plays: Plymouth switches to the text that
would have been on the screen (the kernel's and OpenRC's messages). Press
Esc again to go back to the animation.

To see the messages after the computer has started:

```sh
doas dmesg | less
```

## Turn it off

**On your new system**, take the `splash = true` line out of
`/etc/bunny/bunny.toml` (or write `splash = false`), then:

```sh
doas bunny switch
```

The plan shows `- Bunny Linux's look for Plymouth, and Plymouth in the
startup image`, and the four kernel options going. bunny removes its theme,
its dracut setting and the `Theme=bunny` line, rebuilds the startup image,
and removes the Plymouth packages. The next start shows text again.

Skipping the animation costs nothing: the system starts exactly the same,
only with the text showing.

## What doesn't work yet

- **The question under the password dots is dracut's**, not "Enter your
  password to unlock": dracut's `crypt` module asks for the password and
  writes its own question, which names the disk. Making it say Bunny
  Linux's words is planned.
- **The logo is a placeholder** and doesn't run yet; the running bunny along
  the line (DESIGN.md, December 5) comes later.
- **The text font is your system's default** ("Sans"), not Geist, which
  Gentoo doesn't package.
- **The boot menu still flashes** before the animation: GRUB's and Limine's
  own looks are the next pieces of the 0.3 work.
- **In a virtual machine** the animation may only appear after the disk is
  unlocked, or not at all, if the VM's graphics card isn't one the kernel
  can drive early. Esc and the text still work.

Check what your system has now:

```sh
grep -o 'splash' /proc/cmdline          # "splash" means the kernel was told to show it
cat /etc/plymouth/plymouthd.conf        # Theme=bunny under [Daemon]
doas lsinitrd | grep -c plymouth        # more than 0: Plymouth is in the startup image
```

> **If you see this:** the screen stays black for a long time and then the
> login appears, with no logo. Plymouth started, but the graphics card's
> driver wasn't in the startup image yet (common with NVIDIA's own driver).
> The animation is skipped, nothing else is wrong. Press Esc during the
> next start to see how far it gets, and see
> [Set up your graphics card](graphics-card.md).

Upstream: [Plymouth on the Gentoo wiki](https://wiki.gentoo.org/wiki/Plymouth)
(it describes setting it up by hand with `plymouth-set-default-theme`; bunny
does those steps for you).
