# Mango

> **Tested** in the VM and on real hardware (November 2026).

[Mango](https://mangowm.github.io) is a small, fast Wayland desktop, set up
with one text file. Windows tile side by side, with optional effects (blur,
shadows, rounded corners).

**Where it comes from:** Mango isn't in Gentoo's own package tree. It's in
**GURU**, a repository Gentoo users look after together as a Gentoo project,
and only as a testing version. bunny knows this and sets both up for you
(step 2). More about repositories:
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

```sh
bunny add mangowm gui-terms/foot media-fonts/dejavu
```

bunny says Mango is in the GURU repository and asks:

```text
· gui-wm/mangowm isn't in Gentoo's own package tree. It's in the guru repository.
  It's run by a Gentoo project, but its packages aren't checked the way Gentoo's own are.
  Packages run their build steps as root, so only add repositories you trust.
  It only has testing versions there, so bunny also accepts those for:
    gui-wm/mangowm, gui-libs/scenefx
Add the guru repository to your config, and install gui-wm/mangowm from it? [y/n]
```

Type `y` and press Enter. It adds three things to `bunny.toml`:
`"guru"` in `repositories`, and `keywords = ["~amd64"]` for Mango and its
effects library, which allows their testing versions. Then it shows the
plan, with the elogind pieces marked "(from [desktop])", and asks again
before changing anything. Press Enter.

It downloads GURU (`✓ Downloaded guru · …`) and installs. Mango and scenefx
compile on your computer (a few minutes); the rest downloads prebuilt.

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
mango
```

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
