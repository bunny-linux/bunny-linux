# KDE Plasma

*For anyone with Bunny Linux installed who wants a full, familiar desktop
that works with the mouse. Before this: [What to do
first](../start/after-installing.md#add-a-desktop) and [Set up your graphics
card](../tasks/graphics-card.md). After this: [Install desktop apps with
Flatpak](../tasks/flatpak.md).*

> **Written from the documentation, not yet tested on a real Bunny install.**
> The package names and the OpenRC steps come from Gentoo's own KDE and SDDM
> pages. If a step doesn't do what this page says,
> [send a report](../start/helping-test.md).

[KDE Plasma](https://kde.org/plasma-desktop/) is a full, familiar desktop: a
taskbar, a start menu, a system tray with Wi-Fi and sound, and settings for
everything in one app, all with the mouse. It's the one to pick if you want
a desktop that works like Windows or macOS without setting anything up by
hand. It works on OpenRC with elogind, which is how Bunny Linux runs it.

**Where it comes from:** Gentoo's own package tree, as stable versions. No
second repository, nothing to accept. It's big: a few hundred packages the
first time, most of them downloaded prebuilt.

What you'll install:

| Package | What it's for |
|---|---|
| `kde-plasma/plasma-meta` | Plasma itself, with its login screen (**SDDM**) and the networking, sound and power parts. A *meta* package installs nothing of its own; it pulls in the pieces |
| `kde-apps/konsole` | KDE's terminal |
| `kde-apps/dolphin` | KDE's file manager |

## 1. Change three settings

Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

**a. Gentoo's desktop defaults.** Find the `[system]` section and change
`profile = "minimal"` to:

```toml
[system]
profile = "desktop"
```

A *profile* is Gentoo's set of defaults. `"desktop"` turns on what desktops
need (Wayland, sound, D-Bus and the like) for every package, so Plasma needs
far fewer settings of its own. Packages whose features change are downloaded
again (or rebuilt) in the next switch; that's expected, and the plan says so.

**b. What a Wayland desktop needs.** Add these two lines at the very end of
the file:

```toml
[desktop]
wayland = true
```

That turns on **elogind**, a small service that keeps track of who is
logged in, which Plasma and its login screen need.

**c. The network.** Plasma's Wi-Fi menu talks to NetworkManager, and a fresh
Bunny Linux uses dhcpcd and iwd instead. Switch first, following
[Move the network to NetworkManager](../tasks/networkmanager.md), or later:
Plasma works without it, only its network menu stays empty.

Save (Ctrl+O, Enter) and close (Ctrl+X).

## 2. Install Plasma

```sh
bunny add kde-plasma/plasma-meta kde-apps/konsole kde-apps/dolphin
```

bunny shows the plan: the profile change, the three packages, and the
elogind pieces marked "(from [desktop])". Press Enter.

If bunny then says "A few settings have to change first" and lists USE
flags, those are what Plasma's parts need from each other; press Enter to
add them (see [When emerge needs settings changed](../tasks/install.md#when-emerge-needs-settings-changed)).

emerge's list is long (a few hundred packages). Most download prebuilt; the
whole thing takes from 20 minutes to an hour or two, depending on the
network and on how much has to compile.

## 3. Turn on the login screen

The login screen, SDDM, is started by an OpenRC service called
`display-manager`, which reads which login screen to start from
`/etc/conf.d/display-manager`. Keep that file with your config, so it's the
same on every computer:

```sh
sudo mkdir -p /etc/bunny/files
printf 'CHECKVT=7\nDISPLAYMANAGER="sddm"\n' | sudo tee /etc/bunny/files/display-manager
```

That writes a two-line file next to `bunny.toml`: start SDDM, on the
seventh console. You should see the two lines printed back.

Then open `bunny.toml` again:

```sh
sudo nano /etc/bunny/bunny.toml
```

Add `"display-manager",` to the `services` list (near the top), and these
two lines at the very end:

```toml
[files]
"/etc/conf.d/display-manager" = "files/display-manager"
```

Save and close, then apply it:

```sh
sudo bunny switch
```

The plan shows the file (`~ /etc/conf.d/display-manager`) and the service
to start at boot. Press Enter.

## 4. Restart

```sh
sudo reboot
```

**What you should see:** after the disk password (if your disk is
encrypted), a graphical login screen instead of the text console. Pick
**Plasma (Wayland)** at the bottom left if it isn't already, type your
password, and Plasma starts.

## 5. Find your way around

- The **start menu** is at the bottom left; type to search for an app.
- **System Settings** (in the start menu) has everything: screens, keyboard,
  look, Wi-Fi.
- Konsole is your terminal; `bunny` works there like on the console.
- Ctrl+Alt+F2 gives a text login if you ever need one; Ctrl+Alt+F7 goes back
  to the login screen.

Your Plasma settings are in your home folder (`~/.config`), not in
`bunny.toml`: bunny installs Plasma, and you set it up the way you like.

## Without the login screen (optional)

To start Plasma from the text console instead, skip step 3, log in at the
computer itself after the restart, and run:

```sh
dbus-run-session startplasma-wayland
```

(`dbus-run-session` gives the desktop its own message bus, *D-Bus*, which
its apps use to talk to each other; systems with systemd make one at login.)

## If you see this

> **Still a text login after the restart:** check `bunny plan` says nothing
> is left to do, and that `cat /etc/conf.d/display-manager` shows
> `DISPLAYMANAGER="sddm"`. `sudo rc-service display-manager start` starts it
> now; `/var/log/sddm.log` says why if it won't.

> **The login screen comes up, but logging in goes straight back to it:**
> usually elogind. Check `bunny.toml` ends with `[desktop]` and
> `wayland = true`, and that `rc-status boot` lists `elogind` as started.

> **The plan says a service "isn't installed yet"** for `display-manager`:
> Plasma isn't installed yet. Do step 2 first, then step 3.

Gentoo's [KDE page](https://wiki.gentoo.org/wiki/KDE) and
[SDDM page](https://wiki.gentoo.org/wiki/SDDM) have the details behind these
steps.

Next: [Install a program](../tasks/install.md), or back to
[Add a desktop](../start/after-installing.md#add-a-desktop).
