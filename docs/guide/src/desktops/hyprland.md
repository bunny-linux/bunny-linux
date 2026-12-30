# Hyprland

*For anyone with Bunny Linux installed who wants a tiling Wayland desktop
with animations. Before this: [What to do
first](../start/after-installing.md#add-a-desktop) and [Set up your graphics
card](../tasks/graphics-card.md). After this: [Make apps look right on a
Wayland desktop](../tasks/gtk-apps.md).*

> **Tested on a real Bunny install** (a laptop with Intel and NVIDIA
> graphics, December 13, 2026), with the fixes found there in this page. If
> a step doesn't do what this page says, [send a report](../start/helping-test.md).

[Hyprland](https://hypr.land) is a tiling Wayland desktop: windows sit side
by side instead of on top of each other, with smooth animations, and
everything is set up in one text file. It's bare on purpose: you get windows,
a terminal and a launcher, and add the rest (a bar, a wallpaper, a lock
screen) as you like.

**Where it comes from:** Gentoo removed Hyprland from its own package tree in
2026 (it was out of date). It now lives in **hyproverlay**, a repository run
by Hyprland users outside Gentoo, and only as testing versions. You add it
to your config yourself (step 2); bunny never adds a repository on its own.
What a repository is, and the trust it asks for: [Where programs come from](../start/after-installing.md#where-programs-come-from).

What you'll install:

| Package | What it's for |
|---|---|
| `gui-wm/hyprland` | Hyprland itself (from hyproverlay) |
| `x11-terms/kitty` | A terminal. Hyprland's starting config opens kitty with Super+Q |
| `media-fonts/dejavu` | A font. A fresh install has none, so text would show as boxes |
| `gui-apps/hyprlauncher` | Hyprland's app launcher, opened with Super+R (from hyproverlay) |

(**Super** is the key with the Windows logo on most keyboards.)

<!-- The nightly VM test installs this page's setup: tests/vm/configs/hyprland.toml. Change that file with this page. -->

## 1. Turn on what a Wayland desktop needs

A Wayland desktop takes over the screen and keyboard through **elogind**, a
small service that keeps track of who is logged in at the computer itself.
Bunny Linux's minimal system doesn't run it until you ask. One line does
that. Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

Add these two lines at the very end of the file:

```toml
[desktop]
wayland = true
```

That also turns on Wayland for your apps. Bunny Linux starts on Gentoo's
minimal profile, which builds programs without Wayland support, so apps
(kitty, the launcher, anything that draws with the graphics card) wouldn't
open in Hyprland; `wayland = true` turns on the `wayland` **USE flag** (a
feature switch Gentoo builds every program with) for every package. The
plan in the next step shows it under "How packages are compiled", marked
"from [desktop]". (Switched to `profile = "desktop"`, as explained in
[Minimal or desktop](../start/after-installing.md#minimal-or-desktop-choose-your-starting-point)?
That has it on already, and bunny adds nothing.)

Save (Ctrl+O, Enter) and close (Ctrl+X). Nothing changes yet: the next
command applies it together with Hyprland. (Already did this for another
desktop? Skip this step.)

## 2. Install Hyprland

**First, add hyproverlay to your config.** Open it again:

```sh
sudo nano /etc/bunny/bunny.toml
```

Near the top, with the other top-level settings (above the first
`[section]`), add the repository. If there's already a `repositories` line,
add `"hyproverlay"` inside it instead:

```toml
repositories = ["hyproverlay"]
```

And at the end of the file, accept Hyprland's testing version:

```toml
[pkg."gui-wm/hyprland"]
keywords = ["~amd64"]
```

Save and close. (More on both lines, and how to remove a repository later:
[Add a repository](../tasks/repositories.md).)

**Then add Hyprland,** with its full name (hyproverlay isn't downloaded yet,
so bunny can't look up the short one):

```sh
bunny add gui-wm/hyprland x11-terms/kitty media-fonts/dejavu
```

What it does, in order:

**a. It says it'll check the name after downloading.** You should see:

```text
· gui-wm/hyprland isn't in the repositories downloaded so far. hyproverlay is in your config but not downloaded yet; the switch downloads it first and checks the name before installing anything.
```

**b. It shows the plan and asks.** The plan lists the repository to add (with a
note that Gentoo doesn't check its packages), the
three packages, the elogind pieces marked "(from [desktop])", and
`global USE flags (USE): … → … wayland` with the packages rebuilt for it
(Mesa among them, which compiles for 15–30 minutes). Press Enter.

**c. It downloads hyproverlay** (`✓ Downloaded hyproverlay · …`).

**d. It finds the settings Hyprland needs.** Hyprland's own libraries are in
hyproverlay too, also as testing versions, so bunny works out the list and
asks once:

```text
A few settings have to change first. Finding them (a minute or two)…

To install this, these settings need to change:

  Testing versions
    gui-libs/aquamarine   ~amd64  needed by gui-wm/hyprland
    gui-libs/hyprutils    ~amd64  needed by gui-wm/hyprland
    …

As lines in /etc/bunny/bunny.toml:

    [pkg."gui-libs/aquamarine"]
    keywords = ["~amd64"]

    [pkg."gui-libs/hyprutils"]
    keywords = ["~amd64"]

    … and 6 more. Answering n shows every line.

Should bunny write them for you and continue? (n: write them yourself) [Y/n]
```

The exact list depends on the day. Press Enter: bunny writes them into
`bunny.toml` and carries on.

**e. It installs.** Gentoo doesn't prebuild packages from other
repositories, so Hyprland and its libraries **compile on your computer**:
expect anywhere from 15 minutes to an hour, depending on the processor. The
rest downloads prebuilt. At the end you should see `✓` lines and a reminder
to restart.

Then add the launcher. hyproverlay is downloaded now, so this is one line:

```sh
bunny add gui-apps/hyprlauncher
```

It asks once more about testing versions (hyprlauncher and anything it
needs); press Enter.

## 3. Restart once

```sh
sudo reboot
```

Logins from before the switch don't go through elogind, so Hyprland couldn't
take the screen yet. Logging out isn't enough the first time; restarting is.

After the restart, log in at the computer itself and check:

```sh
echo $XDG_RUNTIME_DIR
```

You should see `/run/user/1000` (your user's number; any `/run/user/…` is
right). An empty line means your login doesn't go through elogind: see
"If you see this" below.

## 4. Start Hyprland

At the computer itself (not over SSH, which has no screen):

```sh
dbus-run-session start-hyprland
```

- **`start-hyprland`** is Hyprland's own launcher. It starts Hyprland and
  watches it, so a crash shows a message instead of leaving you at a blank
  console. Typing `Hyprland` directly also works, but then Hyprland shows a
  warning that it "was started without start-hyprland".
- **`dbus-run-session`** gives the desktop its own message bus (*D-Bus*),
  which apps use to talk to each other (notifications, the launcher, file
  pickers). Systems with systemd make one at login; on OpenRC you ask for it
  here.

**What you should see:** the screen goes dark and then shows Hyprland's
wallpaper, with a note at the top saying it made a config for you. That's
expected the first time: Hyprland writes a starting config to
`~/.config/hypr/hyprland.lua`.

## 5. The first keys

| Keys | What it does |
|---|---|
| Super+Q | Open a terminal (kitty) |
| Super+R | Open the launcher (type an app's name, Enter) |
| Super+M | Leave Hyprland (back to the text console) |
| Super+1 … Super+9 | Go to workspace 1 to 9 (each is its own screenful of windows) |
| Super+Shift+1 … 9 | Move the focused window to that workspace |
| Super+arrow keys | Move the focus to the window in that direction |
| Super + drag with the left mouse button | Move a window |

Super+Q, Super+R and Super+M are Hyprland's "emergency" keys: they work even
if a mistake in your config stops the rest from loading. The others are in
the starting config; to see them all, or to change one, look at the lines
with `hl.bind` in it. The line with `window.close()` says which key closes a
window.

## 6. Make it yours

Hyprland's settings are in one file:

```sh
nano ~/.config/hypr/hyprland.lua
```

Current Hyprland writes its settings in **Lua**, a small programming
language. Many guides on the web still show the older format
(`hyprland.conf`, lines like `bind = SUPER, Q, exec, kitty`); it looks
different, so check which one a guide uses. Hyprland's wiki
([wiki.hypr.land](https://wiki.hypr.land)) has every setting.

- **Saving reloads it.** Hyprland notices the file changed and applies it at
  once; a mistake shows as a red note at the top of the screen.
- **To make the "generated config" note go away**, delete the line that says
  `hl.config({ autogenerated = true })` once you've changed something.
- **Your config is yours, not bunny's.** bunny installs Hyprland; your
  `~/.config/hypr` folder is your own (keep it in a git repository of your
  dotfiles, if you like). `bunny.toml` doesn't touch home folders.

### Start Hyprland when you log in (optional)

To have Hyprland start by itself when you log in on the first console
(tty1), and stay a plain text login on the others:

```sh
nano ~/.bash_profile
```

Add at the end:

```sh
if [ -z "$WAYLAND_DISPLAY" ] && [ "$(tty)" = /dev/tty1 ]; then
    exec dbus-run-session start-hyprland
fi
```

Save and close. Next time you log in on tty1, Hyprland starts. (Leaving
Hyprland then logs you out; log in on another console with Ctrl+Alt+F2 to
get a text login.)

## What to add next

None of these is needed to start; add them when you want them. Each is a
`bunny add`:

| You want | Add | Then |
|---|---|---|
| Sound | `media-video/pipewire media-video/wireplumber` | Start it with Hyprland (below): `gentoo-pipewire-launcher` |
| Password prompts for apps (mounting a disk, admin tools) | `sys-auth/hyprpolkitagent` (hyproverlay) | Start it with Hyprland: `/usr/libexec/hyprpolkitagent` |
| Screen sharing, file pickers, Flatpak apps working right | `gui-libs/xdg-desktop-portal-hyprland` (hyproverlay) and `sys-apps/xdg-desktop-portal-gtk` | On OpenRC the portals are started by your config; Gentoo's wiki has a script: [Hyprland, Flatpak portals](https://wiki.gentoo.org/wiki/Hyprland) |
| Notifications | `gui-apps/mako` | Start it with Hyprland: `mako` |
| A bar at the top | `gui-apps/waybar` | Start it with Hyprland: `waybar` |
| A wallpaper | `gui-apps/hyprpaper` (hyproverlay) | See its page on Hyprland's wiki |
| A lock screen, and locking when idle | `gui-apps/hyprlock gui-apps/hypridle` (hyproverlay) | See their pages on Hyprland's wiki |

"Start it with Hyprland" means a line in `hyprland.lua`, inside the block
that runs once when Hyprland starts:

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("gentoo-pipewire-launcher")
    hl.exec_cmd("/usr/libexec/hyprpolkitagent")
end)
```

Each `bunny add` for a hyproverlay package asks about testing versions, like
in step 2; press Enter. For apps looking right (dark mode, fonts), see
`[desktop] dark` in [bunny.toml, every setting](../reference/config.md#desktop).

## NVIDIA

**A laptop with Intel (or AMD) graphics and an NVIDIA card** (most gaming
laptops): the built-in screen is usually wired to the Intel chip, and
Hyprland runs on it, which saves battery. Nothing special is needed to
start. The NVIDIA card is used for games and heavy apps.

What does matter, for NVIDIA cards in general:

1. **The driver.** Follow
   [Graphics cards: an NVIDIA laptop](../tasks/hardware.md#example-an-nvidia-laptop):
   `x11-drivers/nvidia-drivers` with `kernel-open` (RTX 50-series and newer
   need it), and `video_cards = ["intel", "nvidia"]`, in your computer's own
   file, `/etc/bunny/hosts/<name>.toml`.
2. **Kernel options** in the same host file, so the NVIDIA driver can drive
   a Wayland screen (an external monitor plugged into the NVIDIA card's
   port, say):

   ```toml
   [boot]
   kernel_options = ["nvidia_drm.modeset=1", "nvidia_drm.fbdev=1"]
   ```

   Then `sudo bunny switch` and restart.
3. **If Hyprland runs on the NVIDIA card** (a desktop PC with only NVIDIA,
   or a laptop whose screen is wired to it), Hyprland's wiki asks for these
   lines at the top of `hyprland.lua`:

   ```lua
   hl.env("LIBVA_DRIVER_NAME", "nvidia")
   hl.env("__GLX_VENDOR_LIBRARY_NAME", "nvidia")
   ```

Hyprland's own [NVIDIA page](https://wiki.hypr.land/Nvidia/) has the rest
(suspend, flickering, choosing which card Hyprland uses), and changes with
each driver; read it if something looks wrong.

**Running one program on the NVIDIA card** (a laptop's Intel screen):

```sh
__NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia vkcube
```

(`vkcube` is in `dev-util/vulkan-tools`.) `nvidia-smi` should then list it.

## If you see this

> **"XDG_RUNTIME_DIR must be set"**, or `echo $XDG_RUNTIME_DIR` prints an
> empty line: your login doesn't go through elogind yet. Check that the end
> of `bunny.toml` has `[desktop]` and `wayland = true`, that `bunny plan`
> says there's nothing left to do, and restart the computer
> (`sudo reboot`), not just log out.

> **"No backend was able to open a seat"**, or Hyprland can't open the
> screen ("Could not take device", "failed to open any DRM device"): the
> same cause as above, or you started it over SSH. Start it at the computer
> itself, after a restart.

> **"… only available as a testing version"**, or `bunny add` stops at a
> "Testing versions" list: hyproverlay's packages have no stable versions.
> Accept the list (Enter). If you said no, run the same `bunny add` again.

> **"There's no package called "gui-apps/hyprlauncher""**: hyproverlay isn't
> downloaded yet. Do step 2 first (it downloads it), then add the launcher.

> **Super+Q does nothing, or a window outline flashes and disappears:**
> kitty starts and fails. To see why, from another computer over SSH:
> `hyprctl -i 0 dispatch 'hl.dsp.exec_cmd("kitty > /tmp/kitty.log 2>&1")'`,
> then `cat /tmp/kitty.log`. (Hyprland's commands use Lua now, so the old
> `hyprctl dispatch exec kitty` gives "')' expected near 'kitty'".)
>
> - **"X11: The DISPLAY environment variable is missing"**: kitty was built
>   without Wayland. Check `bunny.toml` has `[desktop]` and
>   `wayland = true` (and no `"-wayland"` in `[build] use`), then
>   `sudo bunny switch`. (bunny 0.2.0 and older don't turn the flag on by
>   themselves: there, add `use = ["wayland"]` under `[build]`.)
> - **"EGL: Failed to initialize EGL … kitty requires working OpenGL"**:
>   the graphics library (Mesa) was built without Wayland. Same fix: the
>   switch rebuilds Mesa too (15–30 minutes), then kitty opens.
> - **No log at all:** kitty isn't installed (`bunny add x11-terms/kitty`),
>   or your config opens another terminal: look for `terminal` in
>   `hyprland.lua`. Super+M still gets you out.

> **All text shows as empty boxes:** there's no font. `bunny add
> media-fonts/dejavu`, then leave and start Hyprland again.

> **A black screen on a computer that uses the NVIDIA card for its screen:**
> the kernel options in "NVIDIA" above, then restart. To get back meanwhile,
> press Ctrl+Alt+F2 for a text login, or pick "Undo the last change" in the
> boot menu.

Next: [Install a program](../tasks/install.md), or back to
[Add a desktop](../start/after-installing.md#add-a-desktop).
