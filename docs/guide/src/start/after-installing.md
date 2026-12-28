# What to do first

*For anyone who has just installed Bunny Linux, or just added bunny to a
Gentoo system they already had. Before this: [Install Bunny
Linux](installing.md) or [Getting bunny](getting-bunny.md). After this: a
desktop ([KDE Plasma](../desktops/plasma.md),
[Hyprland](../desktops/hyprland.md), [Mango](../desktops/mango.md) or
[Sway](../desktops/sway.md)), then [Check that everything is in
order](../tasks/status.md).*

You have bunny and a terminal. Three things are worth doing first: learn how
a change works, keep your config safe in git, and add a desktop.

**Where to start on this page:**

- **You installed Bunny Linux from the USB:** bunny already manages your
  system. Skip the next section and start at
  [Your system is one file](#your-system-is-one-file).
- **You added bunny to a Gentoo system you already had:** start with the
  next section, [Hand your Gentoo system to
  bunny](#on-a-gentoo-you-already-had-hand-your-system-to-bunny) (about
  five minutes), then carry on with the rest of the page like everyone else.

## On a Gentoo you already had: hand your system to bunny

*Only if you came from [Getting bunny](getting-bunny.md). A Bunny Linux
install did this for you already.*

These five steps turn the system you have into one that bunny manages,
**without changing anything** until the last step. Run them on your
computer, as your user (bunny asks for your password through sudo or doas
when it needs root).

### 1. Write down your current system

```sh
sudo bunny import -o /etc/bunny/bunny.toml
```

bunny looks at what's installed, which services start at boot and your USE
flags, and writes them into `/etc/bunny/bunny.toml` (creating the
`/etc/bunny` folder first, and saying so). `/etc/bunny/bunny.toml` is
where every bunny command looks by default, so you won't need to type the path.

It tells you if it found anything it couldn't bring over (they're listed at
the end of the file as comments, and keep working where they are).

### 2. Have a look

```sh
less /etc/bunny/bunny.toml
```

It's your whole system: a list of packages, a list of services, and USE
flags per package. Delete things you don't recognise later, not now.

### 3. Check it

```sh
bunny check
```

This catches mistakes in the file and tells you how to fix each one,
including package names that don't exist (with close names to pick from):

```
✗ 1 package in the config doesn't exist in your package repositories:
  • www-client/firefx: did you mean www-client/firefox, www-client/firefox-bin?
  Fix the names in your config, or find them with: bunny search <name>
```

Other mistakes say which file and line to open (`Where:`), since a config
can be two files (this one and your computer's host file, explained in
[bunny.toml, every setting](../reference/config.md)):

```
  • "" in `services` isn't a valid service name.
    Where: /etc/bunny/hosts/laptop.toml, line 20
    Fix: Use the plain service name, for example "sshd".
```

### 4. See what bunny would do

```sh
bunny plan
```

Right after `import` this should say:

```
✓ This system already matches your config. Nothing to do.
```

`plan` never changes anything. Use it whenever you're unsure.

### 5. Let bunny take over

```sh
bunny switch
```

Since your config matches the system, there's nothing to install. bunny
creates `bunny.lock` (the exact versions you have now) and from then on keeps
your packages at those versions until you choose to update.

> **Note:** the first real switch also **takes over your USE flag files** in
> `/etc/portage/package.use/`: they're moved to a backup and replaced by one
> file generated from `bunny.toml`. Nothing is lost, since the flags were
> imported in step 1. Lines bunny can't manage yet are kept word for word.
> Details: [What bunny changes on your system](../reference/what-bunny-changes.md).

### Check it worked

```sh
bunny status
```

A good result ends with `Everything is in order.`, every line marked ✓ or
`·`:

```
✓ Config        the system matches your config
✓ Versions      all 812 packages match bunny.lock
· Last change   a switch, Nov 17, 9:15 AM (3 hours ago)
✓ Undo          1 generation saved, newest Nov 17, 9:15 AM
                `bunny rollback list` shows them.
✓ Updates       package list from 2 days ago

Everything is in order.
```

Anything marked ⚠ or ✗ has a line underneath saying what to do;
[Check that everything is in order](../tasks/status.md) explains each one.
No `Undo` line, or one that says undo isn't possible? Your root isn't on
btrfs with a `/.snapshots` subvolume, so switches can't be rolled back (see
[Getting bunny](getting-bunny.md#what-you-need)).

From here on your system works like any Bunny Linux install: carry on with
the rest of this page.

## Your system is one file

Everything you choose about this computer is in `/etc/bunny/bunny.toml`:
the programs, the services that start with it, who can use sudo. To change
the system, you change that file and run `bunny switch`, or let bunny change
the file for you:

```sh
bunny add app-misc/tmux
```

bunny shows what will change, asks, saves a copy of the system first, then
installs it and adds it to `bunny.toml`. If you don't like the result:

```sh
bunny rollback
```

You can also edit the file yourself. It has a few examples in it, commented
out with `#`: a package, a service, and a package's USE flags. Remove the `#`
from an example's lines to use it, then run `sudo bunny switch`. Each one
says which Guide page tells you more.

That's the whole idea; [The big idea](the-big-idea.md) explains it more, and
[Everyday tasks](../tasks/install.md) covers the rest.

Two more files sit next to `bunny.toml`:

- **`bunny.lock`**: the exact versions installed. bunny keeps them until you
  run `bunny update`.
- **`hosts/<computer name>.toml`**: what this computer needs to start (the
  kernel, the boot menu, the disk tools) and a record of how its disk was
  set up. Keeping these apart is what lets the same `bunny.toml` work on
  another computer. See [host files](../reference/config.md#host-files).

## Keep your config in git

`/etc/bunny` is already a git repository: `bunny install` made one, with a
first commit called "As installed". So you have the history of every change
from the start (`cd /etc/bunny && git log`, as yourself; no sudo needed to
read it), and you can install the same system on another computer with one
command.

**Came from an existing Gentoo?** Then `/etc/bunny` isn't a git repository
yet: `bunny import` doesn't make one. `bunny publish` below starts it the
first time (its plan says "Start its git history"), so the steps are the
same for you.

To keep it on GitHub, sign in to GitHub once, as yourself:

```sh
bunny add dev-util/github-cli
gh auth login
```

Pick GitHub.com, HTTPS, and "Login with a web browser". Without a desktop,
it then says it can't copy the code or open a browser: that's expected.
Open `github.com/login/device` on another device (your phone works) and
type the code it shows. Then:

```sh
bunny publish
```

It shows what it will do and asks first. It makes a **private** repository
called `my-system` on your GitHub account (or give another name:
`bunny publish laptop-config`), connects `/etc/bunny` to it, and sends
the history. `/etc/bunny` belongs to root, but bunny uses your own GitHub
sign-in to send it, so you don't have to sign root in to GitHub.

After a change (like `bunny add app-misc/tmux`), run `bunny publish` again:
it saves what changed in a new commit and sends it. To write your own
message instead, commit first: `cd /etc/bunny && sudo git commit -am "Added tmux"`.

Commits are made with your user name and a placeholder email
(`you@<computer name>.local`). To have GitHub show them as yours, use your
GitHub "noreply" address (from GitHub's Settings → Emails):

```sh
sudo git -C /etc/bunny config user.email "you@users.noreply.github.com"
```

To install the same system on another computer, start it from the USB and run:

```sh
bunny install --config github:you/my-system
```

(For a private repository, that needs its `https://` address with a token in
it. Or copy `bunny.toml` onto the USB and give its path instead.)

## Where programs come from

Before adding anything, it helps to know where bunny finds programs.

**Gentoo's own package tree** is the main source: about 20,000 packages,
looked after and checked by Gentoo's developers. `bunny search` and `bunny
add` look there first, and most things you want are in it.

**Other repositories** (Gentoo calls them *overlays*) add packages that
aren't in Gentoo's tree. The biggest is **GURU**, which Gentoo users look
after together as a Gentoo project. Others are run by people outside Gentoo,
like the one for Hyprland. Their packages aren't checked the way Gentoo's
own are, and installing a package runs its build steps as root, so **only
add repositories you trust**.

Packages in these repositories are often only available as **testing
versions**: newer versions Gentoo hasn't declared stable yet. Most work
fine; you just have to say you accept them.

**bunny never adds a repository by itself.** Adding one means trusting the
people who run it, so it's always your choice, written in your own
`bunny.toml`.

If `bunny add` says there's no package by that name, look it up on
[packages.gentoo.org](https://packages.gentoo.org) (Gentoo's tree) or
[gpo.zugaina.org](https://gpo.zugaina.org) (every repository). When it's in
a repository, add it with bunny:

```sh
bunny repo add guru
```

It checks the name is on Gentoo's list, shows who runs it, and asks before
changing anything. `bunny repo list` shows what you have, and
`bunny repo remove guru` takes one out. You can also write the line in
`bunny.toml` yourself; [Add a repository](../tasks/repositories.md) walks
through both ways step by step
(GURU, hyproverlay, testing versions, checking it worked, and taking a
repository away again).

## Add a desktop

Bunny Linux starts with only a terminal on purpose: adding a desktop is the
first thing you learn to do with bunny. Choosing a whole desktop in one line
(`[desktop] name = "plasma"`, Bunny Desktop) is planned. Until then, pick
one below; each has its own page with every step.

**Every Wayland desktop needs one setting first.** A Wayland desktop takes
over the screen and keyboard through **elogind**, a small service that keeps
track of who is logged in at the computer itself. Bunny Linux's minimal
system doesn't run it until you ask, with two lines at the end of
`bunny.toml`:

```toml
[desktop]
wayland = true
```

That turns on elogind and D-Bus, logins that go through elogind, and the
`wayland` USE flag (below) for every package (the exact settings are in
[`[desktop]`](../reference/config.md#desktop)). After
the switch that turns it on, **restart once**: logins from before don't go
through elogind. Each desktop's page includes this step, so you can't miss
it.

What elogind, D-Bus and a "seat" are, and what each costs if it's missing:
[How your desktop starts](../desktops/how-it-starts.md).

### Minimal or desktop: choose your starting point

Gentoo builds every program with a set of features switched on or off
(**USE flags**), and a **profile** decides the defaults. Bunny Linux starts
on Gentoo's **minimal** profile: only what a system without a screen needs.
That's on purpose, but it means features a desktop expects are off, the most
important being **`wayland`**: without it, apps are built without Wayland
support and won't open on a Wayland desktop (kitty, for example, fails with
"The DISPLAY environment variable is missing" or "EGL: Failed to
initialize"). Pick one of these before adding a desktop:

**A. Switch to Gentoo's desktop profile** (simplest for a full desktop). In
`bunny.toml`, under `[system]` (add the section if it isn't there):

```toml
[system]
profile = "desktop"
```

What to expect when you `sudo bunny switch`:

- The plan says `Profile: minimal → desktop` and a number of packages to
  download again: they're rebuilt with the desktop's features. Gentoo
  prebuilds packages for this profile, so it's mostly downloads, not
  compiling, and takes minutes, not hours.
- About 70 features come on at once: Wayland and X (for older apps, through
  XWayland), sound (PulseAudio and PipeWire support), D-Bus, printing
  (`cups`), Qt and GTK, and more.

What not to worry about:

- **"Will this install a printer system / KDE / things I don't want?"** No.
  A USE flag only says "if you install this program, build it with that
  feature". Nothing new is installed unless something you add needs it.
- **Packages being downloaded again** is normal: same programs, built with
  more features.
- **Changing your mind** is safe: `profile = "minimal"` switches back, and
  "Undo the last change" in the boot menu puts the old profile back too.

**B. Stay minimal, and turn on only what you need.** For a small system, or
if you'd rather know every flag. Wayland comes with `[desktop] wayland =
true` above: the plan shows `global USE flags (USE): … → … wayland`, marked
"from [desktop]". It's as if you'd written this yourself (on top of any
flags of your own):

```toml
[build]
use = ["wayland"]
```

Then add flags as recipes ask for them (`X` for XWayland apps, `pipewire`
for sound, …). Each desktop's page says which ones it needs. The plan
shows every change, and how many packages rebuild.

Not sure? **A** for KDE Plasma or any desktop you'll use every day; **B** if
you like a lean system and don't mind adding flags as you go.

| Desktop | What it's like | Where it comes from | Tested on Bunny |
|---|---|---|---|
| [KDE Plasma](../desktops/plasma.md) | A full desktop: taskbar, start menu, settings app. Works with the mouse, nothing to set up by hand | Gentoo, stable | Not yet |
| [Hyprland](../desktops/hyprland.md) | Tiling, with animations; you build it up from a bare start, in one Lua file | hyproverlay, testing versions | Yes |
| [Mango](../desktops/mango.md) | Tiling, small and fast, with optional effects; one text file | GURU, testing versions | Yes |
| [Sway](../desktops/sway.md) | Tiling, keyboard-driven, works like i3; changes slowly, so online guides stay right | Gentoo, stable | Yes |

Not sure? **KDE Plasma** if you want a desktop that's ready when it starts;
**Sway** if you want to try tiling with the least surprise; **Hyprland** or
**Mango** if you like setting things up yourself.

> **Being tested:** these steps are new, and some packages compile for a
> while instead of downloading. If something fails, bunny explains what
> happened; if it's still unclear, [send a report](helping-test.md).

### A login screen (optional)

KDE Plasma brings its own login screen (its page sets it up). For the tiling
desktops, to log in to a screen instead of the text console, greetd is a
small login manager. Gentoo's package only starts it under systemd, so Bunny Linux's
repository has the OpenRC part (`gui-libs/greetd-openrc`):

```sh
bunny add gui-libs/greetd gui-libs/greetd-openrc
```

Set up what it shows in `/etc/greetd/config.toml` (see `man 5 greetd`). Then
add `greetd` to `services` in `bunny.toml`. greetd takes over the terminal
named there (tty1 by default), so take `agetty.tty1` out of what starts at
boot: `sudo rc-update del agetty.tty1 default`.

## Your computer's hardware

Something doesn't light up, or a key does nothing? Some computers need one
more step. [Computer Hardware](../hardware/find-your-computer.md) has them, by laptop
model and by part.

Next: the rest of [Everyday tasks](../tasks/status.md).

*Last checked with bunny 0.2.0.*
