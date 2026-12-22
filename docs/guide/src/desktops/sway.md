# Sway

*For anyone with Bunny Linux installed who wants a keyboard-driven tiling
desktop that works like i3. Before this: [What to do
first](../start/after-installing.md#add-a-desktop) and [Set up your graphics
card](../tasks/graphics-card.md). After this: [Make apps look right on a
Wayland desktop](../tasks/gtk-apps.md).*

> **Tested** in the VM (November 2026): installing it, starting it, a
> terminal. The launcher (Super+D) is written from Sway's documentation.

[Sway](https://swaywm.org) is a tiling Wayland desktop that works like the
classic i3: windows tile side by side, everything is done from the keyboard,
and it's set up in one text file. It's been around for years and changes
slowly, so guides you find online keep working.

**Where it comes from:** Gentoo's own package tree, as a stable version. No
second repository, nothing to accept.

What you'll install:

| Package | What it's for |
|---|---|
| `gui-wm/sway` | Sway itself |
| `gui-terms/foot` | A small terminal. Sway's starting config opens foot with Super+Enter |
| `media-fonts/dejavu` | A font. A fresh install has none, so text would show as boxes |
| `gui-apps/wmenu` | A launcher, opened with Super+D (see step 5) |

## 1. Turn on what a Wayland desktop needs

A Wayland desktop takes over the screen and keyboard through **elogind**, a
small service that keeps track of who is logged in at the computer itself.
Bunny Linux's minimal system doesn't run it until you ask. Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

Add these two lines at the very end of the file:

```toml
[desktop]
wayland = true
```

Save (Ctrl+O, Enter) and close (Ctrl+X). (Already did this for another
desktop? Skip this step.)

## 2. Install Sway

```sh
bunny add gui-wm/sway gui-terms/foot media-fonts/dejavu gui-apps/wmenu
```

bunny shows the plan: the four packages, the elogind pieces marked
"(from [desktop])", and `global USE flags (USE): … → … wayland`, also "from
[desktop]": apps are built to draw on Wayland. Press Enter. It downloads
packages prebuilt where Gentoo has them; ones rebuilt with Wayland on compile
on your computer (Mesa takes 15–30 minutes). At the end it reminds you to
restart.

## 3. Restart once

```sh
sudo reboot
```

Logins from before the switch don't go through elogind, so Sway couldn't
take the screen yet. After the restart, log in and check:

```sh
echo $XDG_RUNTIME_DIR
```

You should see `/run/user/1000` (any `/run/user/…` is right).

## 4. Start Sway

At the computer itself (not over SSH, which has no screen), copy Sway's
starting settings so you can change them, and start it:

```sh
mkdir -p ~/.config/sway
cp /etc/sway/config ~/.config/sway/
dbus-run-session sway
```

`dbus-run-session` starts your session bus with the desktop, so
notifications, file pickers and screen sharing work
([how your desktop starts](how-it-starts.md#d-bus-two-message-buses)).

You should see Sway's wallpaper (or a plain background) and a bar along one
edge showing the date and time.

## 5. The first keys

| Keys | What it does |
|---|---|
| Super+Enter | Open a terminal (foot) |
| Super+D | Open the launcher: type a program's name, Enter |
| Super+Shift+Q | Close the focused window |
| Super+1 … Super+9 | Go to workspace 1 to 9 |
| Super+Shift+1 … 9 | Move the focused window there |
| Super+Shift+C | Reload the config after you change it |
| Super+Shift+E | Leave Sway (it asks first) |

Everything is in `~/.config/sway/config`:

```sh
nano ~/.config/sway/config
```

The `set $term` and `set $menu` lines near the top choose the terminal and
the launcher. If Super+D does nothing, `$menu` names a program you don't
have (older Sway versions used `dmenu`): install that one, or change the
line to `wmenu-run`. Sway's manual explains every setting:
`man 5 sway`, and the [Sway wiki](https://github.com/swaywm/sway/wiki).

## If you see this

> **"XDG_RUNTIME_DIR must be set"**: your login isn't going through elogind
> yet. Check that `bunny.toml` ends with `[desktop]` and `wayland = true`
> (`bunny plan` should say nothing is left to do), and restart.

> **"No backend was able to open a seat"**: the same, or you started it over
> SSH.

> **Super+Enter does nothing:** foot isn't installed (`bunny add
> gui-terms/foot`). Super+Shift+E still gets you out.

Next: [Install a program](../tasks/install.md), or back to
[Add a desktop](../start/after-installing.md#add-a-desktop).
