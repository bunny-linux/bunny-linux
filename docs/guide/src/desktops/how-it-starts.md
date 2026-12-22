# How your desktop starts

*For anyone about to add a desktop who wants to know what happens between
typing your password and seeing your windows. Before this: [What to do
first](../start/after-installing.md#add-a-desktop). After this: your
desktop's own page: [KDE Plasma](plasma.md), [Hyprland](hyprland.md),
[Mango](mango.md) or [Sway](sway.md).*

Four pieces sit between the login prompt and your desktop: a **seat**, a
**runtime folder**, a **message bus** (D-Bus, which comes in two kinds),
and a **way to log in**. Two lines in `bunny.toml` set up the seat, the
runtime folder and the system bus (and build your programs with Wayland
support); your desktop's page sets up the session bus and the way you log
in. This page explains what each one is, so the error messages on
the desktop pages make sense, and says what you lose if one is missing.

There's nothing to change on this page. The only commands are checks.

## What you'll have at the end

Once you've followed one of the desktop pages, this is how your computer
gets from power-on to windows:

| Piece | What it does | What Bunny Linux uses today | Set up by |
|---|---|---|---|
| The seat | Gives your desktop the screen, keyboard and mouse | elogind | `[desktop] wayland = true` |
| The runtime folder | A private folder for your login, where apps find the desktop | elogind makes `/run/user/<your user number>` | `[desktop] wayland = true` |
| The system bus | Lets apps talk to system services (the network, Bluetooth) | the `dbus` service | `[desktop] wayland = true` |
| Wayland support in your programs | Builds programs with their Wayland parts (the global `wayland` USE flag), so they open windows on your desktop | the `wayland` USE flag, for everything | `[desktop] wayland = true` (programs that use it are rebuilt once) |
| The session bus | Lets your apps talk to each other (notifications, file pickers) | started with your desktop | your desktop's page (its start command or its login screen) |
| How you log in | Who types the password, and what starts afterwards | the text console (Hyprland, Mango, Sway) or SDDM (KDE Plasma) | your desktop's page |

The two lines, which every desktop page has you add at the end of
`/etc/bunny/bunny.toml` (then `doas bunny switch`, and restart once):

```toml
[desktop]
wayland = true
```

## Check yours

On your Bunny system, at the computer itself (not over SSH: the reason is
under [The seat](#the-seat)), as your user, after the switch that turned on
`wayland = true` and one restart:

```sh
echo $XDG_RUNTIME_DIR
loginctl list-sessions
```

**What you should see:**

- `echo $XDG_RUNTIME_DIR` prints `/run/user/1000` (any `/run/user/…` is
  right; the number is your user's number). An **empty line** means your
  login doesn't go through elogind: `wayland = true` isn't switched on yet,
  or you haven't restarted since. (Over SSH it's usually set too, which is
  why this check is done at the computer: a runtime folder alone doesn't
  mean you have a seat.)
- `loginctl list-sessions` prints a short table with a line for your login:
  your user name, `seat0` and `tty1` (or another `tty…`). A line with no
  seat means you're logged in from somewhere that has no screen (SSH).
  `loginctl: command not found` means elogind isn't installed yet: the same
  fix as above.

<!-- OpenRC only: another init system replaces this block. -->
> **OpenRC:** the two services behind it. On your Bunny system, in any
> terminal: `rc-status boot | grep elogind` and `rc-status default | grep
> dbus` should each print one line that says `started`. No line at all means
> that service isn't in that runlevel: `wayland = true` isn't applied yet. elogind sits in the `boot` **runlevel** (the group of
> services OpenRC starts before your own), so even the very first login
> goes through it; `dbus` sits in `default`, with your other services.

Then check bunny agrees nothing is left to do:

```sh
bunny status
```

**A good result:** the Config line is a ✓, and there's no "not applied
yet" line under it.

## The order things happen

The short version, for when an error on a desktop page doesn't make sense:

1. **The computer starts.** OpenRC starts D-Bus's system bus first, then
   elogind (elogind works over that bus, so it can't start without it),
   then your other services.
2. **You log in**, at the text console or a login screen. Logging in on
   Linux goes through **PAM**, a list of steps every login runs (check the
   password, set up your session). With `wayland = true`, bunny adds
   elogind's step to that list. That step tells elogind "this person just
   logged in at the computer", and elogind does two things: it puts your
   login on the seat (`seat0`), and it makes your runtime folder and sets
   `XDG_RUNTIME_DIR` to it.
3. **Your desktop starts**, either from a command you type
   (`dbus-run-session start-hyprland`) or from the login screen. It starts a
   session bus first, then asks elogind for the screen and keyboard.
4. **Your apps start inside it.** They find the desktop through a file in
   your runtime folder, talk to each other over the session bus, and to
   system services (NetworkManager, Bluetooth) over the system bus.

If step 2 didn't go through elogind, step 3 fails. That's why every
desktop page asks you to restart once after turning on `wayland = true`:
a login from before the switch didn't run elogind's step.

## The seat

A **seat** is the set of things a person sits in front of: one screen (or
several), one keyboard, one mouse. Almost every computer has exactly one,
called `seat0`.

A Wayland desktop draws on the screen and reads the keyboard directly,
through device files under `/dev` (`/dev/dri/card0`, `/dev/input/…`) that
an ordinary user isn't allowed to take over on their own. The desktop
doesn't run as root, so something has to open them on its behalf, and
only for the person actually sitting at the computer. That's the seat manager's job:
**elogind** on Bunny Linux today. Your desktop asks through a small
library, **libseat**, which asks elogind.

This is why a desktop can't start over SSH: an SSH login has no seat. It
also takes care of switching: press Ctrl+Alt+F2 and elogind takes the
screen from your desktop and gives it to the text console on tty2, and
gives it back when you return.

**When it's missing:** Hyprland, Mango and Sway stop with "libseat: No
backend was able to open a seat" or "Could not take device". KDE Plasma's
login screen is expected to come up, with logging in going straight back to
it (expected from how Plasma works; not seen on a real install yet).

## The runtime folder

Every login at the computer gets a private folder, `/run/user/<your user
number>`, that only you can read. `XDG_RUNTIME_DIR` is the name of the
setting that says where it is. It lives in memory, so it's empty at every
start, and it's removed when your last login ends.

Your desktop puts its own address there (a file called `wayland-1` or
similar), and every app you start looks for it there to find the desktop.
The session bus, PipeWire (sound) and the desktop portals put theirs there
too.

On Bunny Linux, elogind makes it when you log in. On systems with systemd,
systemd-logind does the same job; that's why guides written for other
distributions never mention it.

**When it's missing:** desktops stop with "XDG_RUNTIME_DIR must be set" or
"XDG_RUNTIME_DIR is invalid or not set in the environment", and
`echo $XDG_RUNTIME_DIR` prints an empty line.

## D-Bus: two message buses

**D-Bus** is how programs on Linux send each other messages ("open this
file", "a new Wi-Fi network appeared", "show a notification"). There are
two of them, and they're easy to mix up:

- **The system bus**, one for the whole computer, started at boot by the
  `dbus` service. System services listen on it: elogind, NetworkManager,
  Bluetooth (BlueZ). `wayland = true` turns it on.
- **The session bus**, one for each desktop you start, owned by you. Your
  apps, the desktop portals (which do screen sharing and file pickers for
  sandboxed apps), and notifications use it. It's started with the desktop:
  `dbus-run-session` in front of the start command, as the Hyprland and
  Plasma pages show, or by the login screen. On most systemd systems
  one is started at login by itself; on Bunny Linux you ask for it with the
  desktop.

**When the system bus is missing:** NetworkManager, Bluetooth and elogind
don't start at all. Without elogind there's no seat and no runtime folder,
so no desktop on this page's route starts either. That's why "D-Bus turned
off" (planned, below) only goes with seatd, never with elogind, and never
with KDE Plasma.

**When the session bus is missing** (the desktop was started without
`dbus-run-session`): the desktop itself usually starts. But anything that needs the session bus doesn't work:
screen sharing and file pickers through the portals, notifications, and
some apps print "Failed to connect to the bus" or refuse to start. Check
from a terminal inside your desktop:

```sh
echo $DBUS_SESSION_BUS_ADDRESS
```

Something starting with `unix:` means there's a session bus; an empty line
means there isn't. To get one, leave the desktop and start it again with
`dbus-run-session` in front of the start command (for Sway:
`dbus-run-session sway`).

## How you log in

The fourth piece is who asks for your password, and what starts after it.
Each desktop page gives one full recipe:

- **The text console, then a command** (Hyprland, Mango, Sway, and KDE
  Plasma if you'd rather): log in at the black text prompt, then type the
  desktop's start command. The Hyprland page also shows how to make it
  start by itself when you log in on the first console.
  → [Hyprland](hyprland.md), [Mango](mango.md), [Sway](sway.md)
- **A login screen** (KDE Plasma): SDDM, a graphical login screen started at
  boot by the `display-manager` service. It starts Plasma and its session
  bus for you. → [KDE Plasma](plasma.md)

## Which desktop needs what

| Desktop | Seat | Session bus | How you log in today |
|---|---|---|---|
| KDE Plasma | elogind, required (Plasma doesn't work without it) | started by SDDM, or `dbus-run-session startplasma-wayland` | SDDM, or the text console |
| Hyprland | elogind (today's only choice) | `dbus-run-session start-hyprland` | the text console |
| Mango | elogind (today's only choice) | `dbus-run-session mango` | the text console |
| Sway | elogind (today's only choice) | `dbus-run-session sway` | the text console |

## What this can't do yet

- **There's one route today.** `[desktop] wayland = true` always means
  elogind for the seat and the runtime folder, and D-Bus turned on. You
  can't pick another piece from `bunny.toml` yet.
- **By hand today:** greetd, a small login screen for any desktop. "What
  to do first" has the recipe
  ([a login screen with greetd](../start/after-installing.md#a-login-screen-optional)); bunny
  doesn't set it up from `bunny.toml` yet.
- **Planned, not set up by bunny yet:** seatd instead of elogind (enough
  for Hyprland, Mango and Sway, not for Plasma), D-Bus turned off (only
  with seatd: see "When the system bus is missing" above), greetd from
  `bunny.toml`, and auto-login (straight to the desktop after the disk
  password). Each will get its own page here, with every combination
  tested in a virtual machine first. It's on the
  [roadmap](https://github.com/bunny-linux/bunny-linux/blob/main/docs/ROADMAP.md)
  as "How your desktop starts: every route, every combination tested".
- **No login screen for Hyprland, Mango or Sway** is set up by bunny yet:
  they start from the text console.
- **systemd-logind** isn't possible: Bunny Linux uses OpenRC, not systemd.
- **Starting a desktop over SSH** isn't possible: an SSH login has no seat.
  Start it at the computer itself.

To see which of these applies to your system, the checks under [Check
yours](#check-yours) are all you need.

## If you see this

> **"XDG_RUNTIME_DIR must be set"** or **"No backend was able to open a
> seat"**: your login didn't go through elogind. Check `bunny status` shows
> no "not applied yet" line (if it does, run `sudo bunny switch`), then
> restart the computer once and log in at the computer itself, not over
> SSH.

> **"Could not take device"** right after the switch that turned on
> `wayland = true`: seats are set up when the computer starts, so logging
> out isn't enough. Restart.

> **"Failed to connect to the bus"** from an app inside your desktop: the
> desktop was started without a session bus. Leave it and start it again
> with `dbus-run-session` in front of its start command.

Gentoo's [elogind page](https://wiki.gentoo.org/wiki/Elogind) and
[D-Bus page](https://wiki.gentoo.org/wiki/D-Bus) have the details behind
this page.

Next: pick your desktop: [KDE Plasma](plasma.md), [Hyprland](hyprland.md),
[Mango](mango.md) or [Sway](sway.md).

*Last checked with bunny 0.2.0.*
