# Mango

*For anyone with Bunny Linux installed who wants a small, fast tiling
Wayland desktop. Before this: [What to do
first](../start/after-installing.md#add-a-desktop) and [Set up your graphics
card](../tasks/graphics-card.md). After this: [Make apps look right on a
Wayland desktop](../tasks/gtk-apps.md).*

> **Tested** in the VM and on real hardware (November 2026).

[Mango](https://mangowm.github.io) is a small, fast Wayland desktop, set up
with one text file. Windows tile side by side, with optional effects (blur,
shadows, rounded corners).

**Where it comes from:** Mango isn't in Gentoo's own package tree. It's in
**GURU**, a repository Gentoo users look after together as a Gentoo project,
and only as a testing version. You add GURU to your config yourself
(step 2); bunny never adds a repository on its own. More about repositories:
[Where programs come from](../start/after-installing.md#where-programs-come-from).

What you'll install:

| Package | What it's for |
|---|---|
| `gui-wm/mangowm` | Mango itself (from GURU), with its effects library `gui-libs/scenefx` |
| `gui-terms/foot` | A small terminal. Mango's starting config opens foot with Alt+Enter |
| `media-fonts/dejavu` | A font. A fresh install has none, so text would show as boxes |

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

## 2. Install Mango

**First, add GURU to your config.** Open it again (`sudo nano
/etc/bunny/bunny.toml`). Near the top, above the first `[section]`, add
(or add `"guru"` to the `repositories` line you already have):

```toml
repositories = ["guru"]
```

At the end, accept the testing versions of Mango and its effects library:

```toml
[pkg."gui-wm/mangowm"]
keywords = ["~amd64"]

[pkg."gui-libs/scenefx"]
keywords = ["~amd64"]
```

Save and close. (More: [Add a repository](../tasks/repositories.md).)

**Then add Mango,** with its full name (GURU isn't downloaded yet):

```sh
bunny add gui-wm/mangowm gui-terms/foot media-fonts/dejavu
```

bunny says it'll check `gui-wm/mangowm` once GURU is downloaded, then shows
the plan: GURU to add (with a note that Gentoo doesn't check its packages
the way it checks its own), the three packages, the elogind pieces
marked "(from [desktop])", and `global USE flags (USE): … → … wayland`, also
"from [desktop]": apps are built to draw on Wayland. Press Enter.

It downloads GURU (`✓ Downloaded guru · …`) and installs. Mango and scenefx
compile on your computer (a few minutes), and so do packages rebuilt with
Wayland on (Mesa takes 15–30 minutes); the rest downloads prebuilt.

It may say a font is no longer needed (one something else pulled in before
DejaVu); that's fine to remove.

## 3. Restart once

```sh
sudo reboot
```

Logins from before the switch don't go through elogind. Logging out isn't
enough the first time: started before a restart, Mango says "Could not take
device". After the restart, log in and check:

```sh
echo $XDG_RUNTIME_DIR
```

You should see `/run/user/1000` (any `/run/user/…` is right).

## 4. Start Mango

At the computer itself (not over SSH, which has no screen), copy Mango's
starting settings so you can change them, and start it:

```sh
mkdir -p ~/.config/mango
cp /etc/mango/config.conf ~/.config/mango/
dbus-run-session mango
```

`dbus-run-session` starts your session bus with the desktop, so
notifications, file pickers and screen sharing work
([how your desktop starts](how-it-starts.md#d-bus-two-message-buses)).

You should see Mango's empty desktop.

## 5. The first keys

| Keys | What it does |
|---|---|
| Alt+Enter | Open a terminal (foot) |
| Alt+Q | Close the focused window |
| Super+R | Reload the config after you change it |
| Super+M | Leave Mango |

Everything else, keys included, is in `~/.config/mango/config.conf`:

```sh
nano ~/.config/mango/config.conf
```

Save, then Super+R to apply. Mango's website,
[mangowm.github.io](https://mangowm.github.io), explains every setting.

## If you see this

> **"XDG_RUNTIME_DIR must be set"**: your login isn't going through elogind
> yet. Check that `bunny.toml` ends with `[desktop]` and `wayland = true`
> (`bunny plan` should say nothing is left to do), and restart.

> **"No backend was able to open a seat"** or **"Could not take device"**:
> the same, or you started it over SSH, or before restarting.

> **Alt+Enter does nothing:** foot isn't installed (`bunny add
> gui-terms/foot`). Super+M still gets you out.

Next: [Install a program](../tasks/install.md), or back to
[Add a desktop](../start/after-installing.md#add-a-desktop).
