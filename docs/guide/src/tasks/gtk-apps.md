# Make apps look right on a Wayland desktop

*For anyone on a tiling desktop (Hyprland, Mango or Sway) whose apps look
bright white or can't open a file picker. Before this: your desktop's page
([Hyprland](../desktops/hyprland.md), [Mango](../desktops/mango.md) or
[Sway](../desktops/sway.md)). After this: [Install desktop apps with
Flatpak](flatpak.md).*

On a tiling desktop (Hyprland, Mango, Sway) nothing sets a theme for you, so
apps start bright white, with odd fonts, and some can't open a file picker.
This page fixes that. (KDE Plasma does all of it by itself: it has its own
settings app.)

Most desktop apps are **GTK** apps (Firefox, Nemo, Thunar, GIMP, anything
from GNOME): GTK is the toolkit they're built with, and it decides how they
look. A few things make them look right:

1. dark or light,
2. fonts,
3. *portals*, which let apps ask the desktop for things,
4. a theme and icons, if you want more than the default.

The first three are system-wide, so bunny can do them from `bunny.toml`. The
fourth is taste, so it's yours, in your home folder.

## 1. Dark by default

Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

Find the `[desktop]` section at the end (you added it for your desktop) and
add one line under it:

```toml
[desktop]
wayland = true
dark = true
```

Save (Ctrl+O, Enter), close (Ctrl+X), and apply it:

```sh
sudo bunny switch
```

The plan shows:

```text
Dark by default ([desktop] dark):
  + /etc/dconf/profile/user
  + /etc/dconf/db/local.d/00-bunny-dark
  + /etc/gtk-3.0/settings.ini
  + /etc/gtk-4.0/settings.ini
    Apps follow it from their next start; your own settings still win.
```

and three packages marked "(from [desktop])": `gnome-base/dconf` (where
GTK apps read their settings), and `sys-apps/xdg-desktop-portal` and
`sys-apps/xdg-desktop-portal-gtk` (the portals, below). Press Enter.

**What it does:** sets the defaults every user starts with to "prefer dark",
both where GTK apps look (GTK 3 and 4's `settings.ini`) and where the portal
looks (dconf's system settings), which Firefox, Signal and Flatpak apps
follow. Close and open an app again to see it.

**Check it:**

```sh
gsettings get org.gnome.desktop.interface color-scheme
```

You should see `'prefer-dark'`. (If you've set it yourself with
`gsettings set`, yours wins: that's on purpose.)

To go back to light, take the `dark = true` line out and switch again: bunny
removes its files. Exact details: [`[desktop]`](../reference/config.md#desktop).

## 2. Fonts

A fresh Bunny Linux has almost no fonts, so a desktop page needs one
(DejaVu) to show text at all. For web pages and apps to look normal, add a
few more families:

```sh
bunny add media-fonts/noto media-fonts/noto-emoji
```

- **Noto** covers most of the world's alphabets, in matching styles.
- **Noto Emoji** shows emoji in colour instead of empty boxes.
- Chinese, Japanese or Korean text needs `media-fonts/noto-cjk` too (large:
  a few hundred MB).

Apps pick them up the next time they start. To see what's installed:

```sh
fc-list : family | sort -u | head
```

## 3. Portals: file pickers, screen sharing, links

A **portal** is a small background program that apps ask for things the
desktop should do for them: "show a file picker", "share this screen", "open
this link", "is the desktop dark?". Flatpak apps can't do any of these
without one, and Firefox and others use them too.

`dark = true` above already installs the general portal and the GTK one (file
pickers, and the dark setting). Hyprland has its own for screen sharing,
`gui-libs/xdg-desktop-portal-hyprland`, from hyproverlay.

Portals are started when an app first asks for one, by the desktop's message
bus (*D-Bus*). They need to know which screen to use, and on OpenRC nothing
tells them unless your desktop does at start. Add one line to your desktop's
config, so it runs when the desktop starts:

- **Hyprland**, in `~/.config/hypr/hyprland.lua`:

  ```lua
  hl.on("hyprland.start", function()
      hl.exec_cmd("dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP")
  end)
  ```

  (If you already have an `hl.on("hyprland.start", …)` block, put the
  `hl.exec_cmd` line inside it.)

- **Sway**, at the end of `~/.config/sway/config`:

  ```text
  exec dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP=sway
  ```

- **Mango**, in `~/.config/mango/config.conf` (next to its other
  `exec-once` lines, if it has some):

  ```text
  exec-once=dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP=mango
  ```

Leave the desktop and start it again. **Check it:** in Firefox, press Ctrl+O:
a file picker should open. If nothing opens, the portal isn't reachable; see
"If you see this" below.

## 4. A theme, icons and a cursor (yours)

GTK's own look, *Adwaita*, is what you get by default (dark, with
`dark = true`). If you want something else, that's taste, so it lives in
your home folder, not in `bunny.toml`. bunny installs the packages; you
choose.

**Icons, the plain way.** Papirus is an icon set that covers most apps,
from Gentoo's own tree:

```sh
bunny add x11-themes/papirus-icon-theme
```

Then tell GTK to use it, in a terminal inside your desktop, as yourself (no
sudo: it's your setting):

```sh
gsettings set org.gnome.desktop.interface icon-theme 'Papirus-Dark'
mkdir -p ~/.config/gtk-3.0
printf '[Settings]\ngtk-icon-theme-name=Papirus-Dark\n' >> ~/.config/gtk-3.0/settings.ini
```

The first line is for GTK 4 apps and the portal, the other two for GTK 3
apps. Open an app again to see the new icons. (Run the `printf` line only
once; it adds to the file.)

**With a settings app (from GURU).** **nwg-look** is a small settings app for
GTK themes, icons, fonts and the cursor on Wayland desktops (GNOME's own
settings app needs GNOME). **adw-gtk3** makes GTK 3 apps look like the newer
GTK 4 ones. Both are in
[GURU](../start/after-installing.md#where-programs-come-from), as testing
versions. Add `"guru"` to `repositories` in `bunny.toml` first, then:

```sh
bunny add app-misc/nwg-look x11-themes/adw-gtk3
```

bunny asks to accept their testing versions; press Enter. Then open
`nwg-look` from a terminal or your launcher, pick **Widgets → adw-gtk3-dark**
and **Icons → Papirus-Dark**, and **Apply**. It writes your choices to
`~/.config/gtk-3.0/settings.ini` and to `gsettings`, which win over bunny's
system-wide defaults.

Keep `~/.config/gtk-3.0`, `~/.config/gtk-4.0` and your desktop's config in a
git repository of your own (your *dotfiles*), if you want the same look on
every computer: `bunny.toml` brings the packages, your dotfiles bring the
choices.

> **On an X11 desktop instead of Wayland?** Every desktop in this Guide
> runs on Wayland, so this page is written for it. Most of it works the
> same on X11: `~/.config/gtk-3.0/settings.ini` and Qt settings are read
> either way. Two differences: on X11, GTK 4 apps and the dark setting
> follow `gsettings` only if a settings helper is running (your desktop's
> own, or `xsettingsd`); and the cursor is set in `~/.icons/default/index.theme`
> instead of the desktop's config. Not tested on Bunny yet.

## What bunny does, and what you do

| | bunny (`bunny.toml`) | You (your home folder) |
|---|---|---|
| Dark by default | `[desktop] dark = true` | `gsettings set org.gnome.desktop.interface color-scheme prefer-light` to change it for yourself |
| Fonts | `bunny add media-fonts/noto …` | Which font apps use: nwg-look, or `gsettings` |
| Portals | Installs them (`dark = true`, or `bunny add`) | One start-up line in your desktop's config |
| Theme, icons, cursor | Installs them (`bunny add`) | Picks them: `gsettings` and `~/.config/gtk-3.0/settings.ini`, or nwg-look |

## If you see this

> **An app is still light after `dark = true`:** close it completely and
> open it again. A GTK 3 app with its own theme setting (in
> `~/.config/gtk-3.0/settings.ini`) follows that instead: yours wins.

> **Ctrl+O in Firefox does nothing, or Flatpak apps can't open files:** the
> portal doesn't know your screen. Add the start-up line in section 3, then
> leave the desktop and start it again. `ps -e | grep portal` should then
> list `xdg-desktop-portal` and `xdg-desktop-portal-gtk` after you press
> Ctrl+O.

> **Text shows as empty boxes in some apps or web pages:** a font for that
> alphabet or the emoji is missing (section 2).

> **`gsettings` prints `'default'`:** the switch with `dark = true` hasn't
> run, or you set your own value earlier (`gsettings reset
> org.gnome.desktop.interface color-scheme` goes back to bunny's default).
