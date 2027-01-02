# bunny.toml, every setting

The default location is `/etc/bunny/bunny.toml`. Every command takes another
path if you keep it somewhere else (`bunny plan ~/my.toml`, or
`--config ~/my.toml` for `add` and `remove`).

The file is [TOML](https://toml.io). bunny checks it with `bunny check`.

## A complete example

```toml
# Top-level settings first (see "The TOML section trap" below).
packages = [
    "app-editors/neovim",
    "net-misc/freerdp:3",       # a specific slot
    "www-client/firefox",
]

services = [
    "NetworkManager",
    "sshd",
]

[system]
init = "openrc"
multilib = true

[pkg."www-client/firefox"]
use = ["pgo", "wayland", "-telemetry"]

[pkg."dev-lang/python:3.12"]
use = ["sqlite", "python_targets_python3_12"]

[desktop]
wayland = true
```

## `packages`

The programs you want installed: Gentoo's **world set**. Write the full name,
`category/name`. Add `:slot` to ask for a specific
[slot](../glossary.md#slot).

You only list what you want *directly*. Whatever those need (dependencies) is
installed automatically. Removing something from the list removes it and any
dependencies nothing else needs.

`bunny add` and `bunny remove` edit this list for you.

Two things are kept even if they're not in the list:

- the admin tool chosen in [`[security]`](#security) (sudo or doas),
- what [`[desktop]`](#desktop) needs (elogind and D-Bus), and
- bunny itself, when it was installed from the Bunny Linux overlay
  (`app-admin/bunny-bin` or `app-admin/bunny`), so a switch never removes
  bunny.

## `services`

Services that start at boot, by their plain name (as in `/etc/init.d/`).
bunny adds them to OpenRC's `default` runlevel and starts them. The one
exception is `elogind`, which goes in the `boot` runlevel, as Gentoo
recommends, so even the first login goes through it.

Services already started in the `boot` or `sysinit` runlevels (like
`elogind`) count as enabled. bunny doesn't turn off services you leave out of
the list. `bunny plan` shows them as "Also starting at boot, but not in your
config".

One exception: when a switch removes a package, the services that package
installed stop starting at boot too (the package took their start script
away). The plan lists them under "Stops starting at boot (its package is
removed)", and bunny only does it after the package is really gone, so
saying no to the cleanup changes nothing. Services you wrote yourself in
`/etc/init.d/` (no package installed them) are never touched.

When `NetworkManager` is added while another network service starts at
boot (`iwd`, `wpa_supplicant`, `dhcpcd`, `connman`, or a netifrc `net.*`
one), it's only enabled at boot, not started during the switch: starting it
would take the network over at once and cut the connection in use. The plan
says "Network: NetworkManager takes over from …"; restart afterwards.

While `NetworkManager` is in `services`, the other network services that
start at boot but aren't in `services` stop starting at boot: two programs
managing the network fight over it. The plan lists them under "Stops
starting at boot (NetworkManager handles the network)". They aren't stopped
during the switch (the connection you're using keeps working until the next
restart), and only once NetworkManager itself starts at boot: if it isn't
installed, or can't be set to start, they stay, with a note saying why. To
keep one beside it (iwd as NetworkManager's Wi-Fi backend, say), list it in
`services`. See [Move the network to NetworkManager](../tasks/networkmanager.md).

When `ufw` (the firewall) is added to `services`, bunny first adds the rules
something else in your config needs, so that once the firewall is on (when
the service starts, or after `ufw enable`), it doesn't block them. The plan
lists them under "Firewall (ufw), before it's turned on":

- **SSH** (`ufw allow ssh`), when `sshd` starts at boot. Otherwise turning
  ufw on over SSH would cut off the session you're running the switch from.
- **KDE Connect** (`ufw allow 1714:1764/udp` and `/tcp`), when
  `kde-misc/kdeconnect` is in `packages`, so your phone can find the
  computer. Also when KDE Connect is added later, with ufw already on.

Only rules ufw doesn't have yet are added (bunny reads
`/etc/ufw/user.rules`). Before ufw's service has started, `ufw allow` can
print "ERROR: problem running" although it saved the rule; bunny checks
`user.rules` afterwards, so that isn't reported as a failure. If a rule
really wasn't saved, the switch says so and names the log with ufw's
words. bunny never removes a ufw rule and doesn't manage
any others: add your own with `ufw allow …` as usual.

## `repositories`

Package repositories (overlays) besides Gentoo's own, by the name Gentoo's
[list of repositories](https://repos.gentoo.org) gives them:

```toml
repositories = ["guru"]
```

They're downloaded with git: `dev-vcs/git` must be in `packages` (`bunny check`
and `bunny plan` warn if it isn't; a switch installs it first if it's listed
but not installed yet). `bunny status` lists repositories Portage has that
this list doesn't (added with `eselect repository` or by hand).

On the next `bunny switch`, bunny looks the repository up in Gentoo's list,
writes `/etc/portage/repos.conf/bunny-guru.conf`, and downloads it with git,
before checking and installing packages, so a package from it can be added
in the same switch. `bunny update` keeps it up to date with the rest, and
`bunny.lock` records its version like Gentoo's own.

While it downloads you see one line per repository:

```
  ✓ Downloaded guru · 17.5 MB
```

The download tool's own output (git's lines, Portage's "Performing Global
Updates") is saved in `/var/log/bunny/<time>-download-<name>.log`. If the
download fails, bunny shows the end of that output and where the log is.
With `--verbose`, the full output is shown as it comes instead.

> **Only add repositories you trust.** Gentoo's developers don't check
> them, and their packages run their build steps as root. GURU is run by a
> Gentoo project (users look after it together); most others are run by
> people outside Gentoo.

- Taking a repository out of the list removes bunny's `repos.conf` file for
  it. Its files stay in `/var/db/repos/<name>`, and packages installed from
  it stay installed but get no more updates.
- Repositories set up another way (like `eselect repository`) are left
  alone. `bunny plan` lists them as "not in your config".
- `bunny add` knows where a few well-known packages went (Hyprland,
  Mango, Howdy, Hyprshot), and offers to add their repository and testing
  versions for you.
- `bunny add category/name` for a package in a repository that's in your
  list but not downloaded yet adds it anyway: the switch downloads the
  repository first and checks the name before installing anything. A short
  name (`nwg-displays`) can't be looked up until the repository is there.
- Repositories must be downloadable with git (`dev-vcs/git`, which the
  installed system has).
- **`"bunny"`** is Bunny Linux's own repository
  ([bunny-overlay](https://github.com/bunny-linux/bunny-overlay)). It isn't
  in Gentoo's list, so bunny knows its address itself, and doesn't show the
  warning above for it. It has `sys-apps/bunny-release`, which makes the
  system say Bunny Linux (`/etc/os-release`, and the logo in `fastfetch`),
  and bunny itself. A config from `bunny install` has it already.
- The project moved on GitHub (from `bunnyos-dev` to `bunny-linux`). If a
  repos.conf file still gets the `bunny` repository from the old address,
  even one set up with `eselect repository`, `bunny switch` changes just its
  `sync-uri` line to the new one. The plan shows "Bunny Linux's repository
  moved on GitHub; its address will be updated", the old file is kept in the
  switch's backup, and Portage points `/var/db/repos/bunny` at the new
  address on its next sync. An address you changed yourself (a fork, say) is
  left alone.

Like `packages`, put `repositories` above the first `[section]`.

## `[system]`

| Setting | Values | Default | Meaning |
|---|---|---|---|
| `init` | `"openrc"` | `"openrc"` | The init system. Only OpenRC for now. |
| `multilib` | `true` / `false` | `true` | 32-bit support (needed for Steam). Decided when Gentoo is installed. Changing it later needs a reinstall. |
| `profile` | `"minimal"` / `"desktop"` | not set (left as it is) | Gentoo's defaults. `"minimal"` is Gentoo's plain profile: only what a system needs is on. `"desktop"` is Gentoo's desktop profile: what most desktops need (Wayland, X, sound, D-Bus, …) is on by default, so installing a desktop needs fewer settings. Gentoo prebuilds packages for both. Changing it shows `Profile: minimal → desktop` in the plan; packages whose features change are downloaded again or rebuilt, and undo puts the old profile back. A system on another profile (hardened, plasma, systemd, …) is left alone, with a note. |
| `licenses` | `["@FREE", "@BINARY-REDISTRIBUTABLE"]`, `["*"]` | not set (what make.conf says) | The licences every package may have (Gentoo's `ACCEPT_LICENSE`). Licence names as Gentoo writes them (`Spotify`, `MIT`) and groups (`@FREE`: free software; `@BINARY-REDISTRIBUTABLE`: may be shared, like most firmware). `["*"]` accepts every licence. Not set, the system keeps what `bunny install` wrote in make.conf: `-* @FREE @BINARY-REDISTRIBUTABLE`. To allow one package more, use [`[pkg] license`](#pkgcategoryname) instead. |
| `needed_settings` | `"ask"` / `"show"` | `"ask"` | What bunny does when an install [needs settings changed](../tasks/install.md#when-emerge-needs-settings-changed). `"ask"`: it shows the lines and asks whether to write them for you. `"show"`: it shows the lines and stops, so only you write them. `--yes` still means yes for that one command. |

## `[pkg."category/name"]`

Settings for one package.

| Setting | Example | Meaning |
|---|---|---|
| `use` | `["pgo", "-telemetry"]` | USE flags: turn features on (`pgo`) or off (`-telemetry`). `bunny check` and the plan warn about a flag the package doesn't have (from the repository's metadata cache; repositories without one aren't checked). |
| `keywords` | `["~amd64"]` | Versions to accept beyond stable ones. `"~amd64"` allows testing versions (most work fine; Gentoo just hasn't declared them stable yet). `"**"` allows any version, including unreleased ones from git: avoid it unless you mean it. |
| `license` | `["Spotify"]` | Licences to accept for this package, on top of [`[system] licenses`](#system). Needed for programs that aren't free software, like Spotify. Accepting one means you agree to its terms: Gentoo keeps the text in `/var/db/repos/gentoo/licenses/<name>`. |
| `prebuilt` | `false` | Always compile this package instead of downloading Gentoo's prebuilt copy. Leave it out normally: bunny downloads a prebuilt copy whenever one was built with your flags. bunny sets it itself only when every prebuilt copy gets in the way (see [When emerge needs settings changed](../tasks/install.md#when-emerge-needs-settings-changed)). |

Group flags (Gentoo's `PYTHON_TARGETS: python3_12` style) are written as one
word: `python_targets_python3_12`.

A `[pkg]` block can be for a package that isn't installed (yet): its flags are
written now and apply when something installs it. `bunny plan` marks it
`(not installed; applies when it is)`, and the switch then has nothing to
build for it.

`keywords` go in bunny's own `/etc/portage/package.accept_keywords/zz-bunny`.
Other files in that folder are left alone (and a `package.accept_keywords`
that's a single file is moved into the folder as `00-yours`, unchanged).
When emerge says a package is only available as a testing version, bunny's
explanation shows the exact lines to add.

`license` and [`[system] licenses`](#system) go in bunny's own
`/etc/portage/package.license/zz-bunny`, the same way: other files there are
left alone, and a single-file `package.license` becomes `00-yours`.
`[system] licenses` is written as a `*/* -* …` line (Portage applies it
before the lines for single packages, in any file), so make.conf is never
changed. `bunny plan` shows both under "Licences to accept":

```text
Licences to accept ([pkg] license, [system] licenses):
  ~ every package ([system] licenses): as make.conf says → @FREE
  ~ media-sound/spotify: (none) → Spotify
```

When emerge needs a licence accepted, bunny lists it and asks before writing
it into bunny.toml (see [When emerge needs settings changed](../tasks/install.md#when-emerge-needs-settings-changed));
it never accepts one by itself. `bunny import` reads `package.license` into
`license`, and an `ACCEPT_LICENSE` in make.conf other than the default into
`[system] licenses`.

## `[boot]`

```toml
[boot]
undo_entry = true   # "Undo the last change" and "Earlier versions" in the boot menu
kernel_options = ["i915.enable_dpcd_backlight=1", "quiet"]
```

| Setting | Values | Default | Meaning |
|---|---|---|---|
| `undo_entry` | `true` / `false` | `false` | After each change, add a boot menu entry that undoes it, for when the system won't start. See [Undo a change](../tasks/undo.md#if-the-system-doesnt-start-at-all). |
| `kernel_options` | list of options | `[]` | Extra start-up options for the kernel. |
| `other_starts` | menu name = firmware's name | none | Other ways to start this computer (Windows, the Fortnite start) in Limine's menu. Limine only. See below. |
| `loader` | `"grub"` / `"limine"` | `"grub"` | Which boot menu starts the computer. Chosen at install (`bunny install --loader limine`, written to the host file); bunny doesn't move an installed system to the other one, and says so in `bunny plan` if the config and the system disagree. See [Limine](install.md#limine). |
| `secure_boot` | `true` / `false` | `false` | Secure Boot with your own keys: installs sbctl, makes the keys before anything is installed, turns on Gentoo's `secureboot` USE flag (the kernel signs itself) and sets GRUB up to start with them. GRUB only for now. Usually in the host file. Then `bunny secure-boot enroll`. See [Secure Boot](../tasks/secure-boot.md). |
| `check` | `true` / `false` | `true` | After every start, check what went wrong (services that didn't start, microcode that didn't load) and write it to `/var/log/bunny/boot-check.log`; in developer mode, anything new is kept for a report. A switch adds the `bunny-boot-check` service (and, where elogind is set up, a script that checks again after waking from sleep), or with `false` removes them. It doesn't touch the boot menu or the startup image. See [Every start is checked](status.md#every-start-is-checked). |

`undo_entry` is off by default for now, while it's new, because it changes the
startup image. The Bunny Linux installer turns it on.

**`kernel_options`** are options you'd otherwise add to `GRUB_CMDLINE_LINUX`
in `/etc/default/grub` by hand, like a laptop's backlight fix. bunny keeps
them in its own block at the end of that file:

```text
# BEGIN bunny: kernel options ([boot] kernel_options in bunny.toml)
GRUB_CMDLINE_LINUX="$GRUB_CMDLINE_LINUX i915.enable_dpcd_backlight=1 quiet"
# END bunny: kernel options
```

so they're recorded in `bunny.toml` (and come along to another computer), a
GRUB update that replaces the rest of the file doesn't lose them, and
`bunny plan` lists any change under "Kernel options". They take effect at the
next start. One option per string; no spaces, quotes or `$`. bunny sets
`root`, `rootflags`, `ro` and the disk-unlock setting (`rd.luks.uuid`)
itself, so those can't be listed. Options for one computer only
(like that backlight fix) can go under `[boot]` in its host file,
`hosts/<host name>.toml` (see [Set up another computer](../tasks/another-computer.md)):
they're added to the main config's.

With `loader = "limine"`, bunny writes the options straight into Limine's
menu (`/boot/limine/limine.conf`) instead.

`bunny import` writes the options already in bunny's block as
`kernel_options`, and lists any others the system started with as a comment,
for you to add.

**`other_starts`** puts another start of this computer in Bunny Linux's own
boot menu, so you don't need the firmware's (the one behind Esc, F8, F11 or
F12). It works with Limine only, for now. First see what the firmware calls
your other starts:

```sh
doas efibootmgr
```

Each line that starts with `Boot` and a number is one, with its name next to
it, like `Boot0007* Gentoo EAC`. Only the ones in the `BootOrder` line count.
Then write the name you want in the menu, and the firmware's name for it. It
belongs in this computer's host file, `hosts/<host name>.toml`, because
another computer has other starts:

```toml
[boot]
other_starts = { Fortnite = "Gentoo EAC", Windows = "Windows Boot Manager" }
```

After `doas bunny apply`, they're in the menu right under Bunny Linux.
Picking one restarts the computer once, straight into the other system, as
if you had picked it in the firmware's menu. Nothing of Bunny Linux's is in
between, so Secure Boot and anti-cheats see the other system's own files
only. The restart after that is Bunny Linux again.

A start the firmware doesn't have is left out of the menu, and `bunny plan`
says so and lists the names it does have. If a firmware (BIOS) update
forgets one, `doas bunny boot-menu` takes it out of the menu.

## `[desktop]`

What a graphical desktop needs from the base system. Bunny Linux installs a
minimal system where logins don't go through
[elogind](https://wiki.gentoo.org/wiki/Elogind), and a Wayland desktop
(Mango, Sway, Hyprland, …) needs them to: without it, the desktop says
"XDG_RUNTIME_DIR must be set" or "libseat: No backend was able to open a
seat". One line sets it up:

```toml
[desktop]
wayland = true
```

| Setting | Values | Default | Meaning |
|---|---|---|---|
| `wayland` | `true` / `false` | `false` | Set up elogind logins and seats, and turn on the `wayland` USE flag for every package: what any Wayland desktop needs. |
| `dark` | `true` / `false` | `false` | Apps start dark: Firefox, Signal, Flatpak, GTK and libadwaita apps. See below. |

**`dark = true`** sets the system-wide defaults every user starts with (your
own settings, in `~/.config` or with `gsettings`, still win):

- the desktop portal's color scheme, which Firefox, Signal and Flatpak apps
  follow: `color-scheme='prefer-dark'` and `gtk-theme='Adwaita-dark'` in
  dconf's system database (`/etc/dconf/profile/user`,
  `/etc/dconf/db/local.d/00-bunny-dark`, then `dconf update`);
- GTK 3 and 4 apps: `gtk-application-prefer-dark-theme=1` in
  `/etc/gtk-3.0/settings.ini` and `/etc/gtk-4.0/settings.ini`;
- the packages for it, marked "(from [desktop])": `gnome-base/dconf`,
  `sys-apps/xdg-desktop-portal` and `sys-apps/xdg-desktop-portal-gtk` (Hyprland's
  own portal doesn't answer the color-scheme question, so the GTK one does).

A file of yours already in one of those places is left alone, and the plan
says so. `dark = false` (or taking the line out) removes bunny's files
again. Apps pick it up when they next start.

`wayland = true` is as if you'd written these yourself:

```toml
packages = ["sys-apps/dbus", "sys-auth/elogind"]
services = ["dbus", "elogind"]      # elogind in the boot runlevel

[pkg."sys-auth/pambase"]
use = ["elogind"]    # logins register with elogind, which makes /run/user/<id>

[pkg."sys-auth/seatd"]
use = ["elogind"]    # libseat asks elogind for the screen and keyboard

[build]
use = ["wayland"]    # added to your own flags: apps are built to draw on Wayland
```

`bunny plan` and `bunny diff` mark each of these "(from [desktop])". Your own
settings win: a `[pkg."sys-auth/seatd"]` entry of yours replaces the one
`[desktop]` would add, and listing `elogind` in `services` too is fine.

**The `wayland` USE flag.** Gentoo's minimal profile, which Bunny Linux
starts on, builds programs without Wayland support, so on a Wayland desktop
apps fail with "The DISPLAY environment variable is missing" (kitty) or
"EGL: Failed to initialize" (anything that uses Mesa, the graphics
library). `wayland = true` turns the flag on for every package:

- **With your own `[build] use` list**, `wayland` is added to it. A list
  that already says `"wayland"` or `"-wayland"` is left as it is, so
  `use = ["-wayland"]` keeps it off.
- **Without one**, bunny's block in make.conf adds it on top of make.conf's
  own line: `USE="${USE} wayland"`. Your `USE=` line stays as it is, and an
  edit you make to it later still counts.
- **With `profile = "desktop"`** under `[system]`, nothing is added: that
  profile has it on already.

The plan shows it under "How packages are compiled", with how many
installed packages are rebuilt for it (Mesa, GTK, Qt and the like; these
compile on this computer, since Gentoo's prebuilt ones are built without
it):

```text
How packages are compiled ([build], in /etc/portage/make.conf):
  ~ global USE flags (USE): not set → wayland
    wayland from [desktop]: Wayland apps need it, and the minimal profile
    leaves it off. To keep it off, put "-wayland" in [build] use.
```

Turning `wayland` off again (or taking the section out) takes bunny's line
out of make.conf, and the next switch rebuilds those packages without it.

Set this up by hand before (the `[pkg]` lines and services above)? Those
lines can stay, or you can replace them with the section: `bunny plan` then
says there's nothing to do.

After the switch that turns it on, **restart the computer once**: the seats
a desktop takes over (screen, keyboard) are set up at startup, and logins
from before don't go through elogind. bunny reminds you.

It doesn't install a desktop itself; add the one you want with `bunny add`.
Choosing a whole desktop in this section (`name = "mango"`, Bunny Desktop,
KDE Plasma, Xfce) is planned.

Why only these packages, and not `USE="elogind"` for everything or Gentoo's
desktop profile: both rebuild every installed package with that flag (the
profile also turns on about 70 other flags, like `pulseaudio`, `cups` and
`qt6`), which isn't what a minimal system wants. Some programs you add later
have an `elogind` flag of their own; if one needs it, turn it on in that
program's `[pkg]` entry.

## `[hardware]`

This computer's graphics cards and CPU features: Gentoo's `VIDEO_CARDS` and
`CPU_FLAGS_X86`. Usually in the [host file](#host-files); `bunny hardware`
suggests both. Walk-throughs: [Graphics drivers and processor
updates](../tasks/hardware.md) for `video_cards`, and [Build programs for
your processor](../tasks/cpu-features.md) for `cpu_flags`.

```toml
[hardware]
video_cards = ["intel", "nvidia"]
cpu_flags = ["aes", "avx", "avx2", "sse4_2"]
```

| Setting | Default | What it does |
|---|---|---|
| `video_cards` | not managed | Gentoo's `VIDEO_CARDS` values (`intel`, `nvidia`, `amdgpu`, `radeonsi`, `nouveau`, `virgl`…), the **whole list**: bunny writes `*/* VIDEO_CARDS: -* intel nvidia`, so Gentoo's defaults don't apply. `[]` means no graphics drivers (`-*` alone). |
| `cpu_flags` | not managed | Gentoo's `CPU_FLAGS_X86` values, as `cpuid2cpuflags` prints them, **added to** Gentoo's defaults: `*/* CPU_FLAGS_X86: aes avx …`. `[]` writes nothing. |
| `video_decoding` | `true` (with `video_cards`) | Video decoding with the graphics card (VA-API), so videos play on the card instead of the processor. For `intel`: `media-libs/libva-intel-media-driver` (Skylake, 2015, and newer; older Intel needs `media-libs/libva-intel-driver` in `packages`). For `intel`, `amdgpu` and `radeonsi`: `vaapi` on Mesa. For any card: `vaapi` on FFmpeg and Qt's multimedia, and `media-video/libva-utils` (`vainfo`). Shown in the plan as "(from [hardware]: video decoding)"; your own `[pkg]` for one of these packages wins. `false` leaves it all out. NVIDIA's driver (`media-libs/nvidia-vaapi-driver`) is still a testing version in Gentoo, so add it yourself (see [Graphics cards](../tasks/hardware.md#video-decoding)). `bunny import` writes `video_decoding = false`, since the system it reads doesn't have it yet. |
| `microcode` | `true` | The processor's newest microcode. On a computer with an Intel processor (read from `/proc/cpuinfo`; not in a virtual machine), bunny installs `sys-firmware/intel-microcode`, shown in the plan as "(from [hardware]: the processor's own updates)", unless `[system] licenses` is `["@FREE"]` (Intel's licence isn't free). Whenever that package is newer than a kernel's startup image, a switch rebuilds the image with dracut (the old one goes to the backup folder), so the microcode loads from the next start. AMD's microcode comes with `sys-kernel/linux-firmware`. `false` leaves the package out (and doesn't remove it if you list it in `packages`). See [Your processor's updates](../tasks/hardware.md#your-processors-updates-microcode). |

- Values are lowercase letters, digits and `_`; `bunny check` finds typos in
  that shape and names listed twice, not values Gentoo doesn't know.
- The lines go first in bunny's package.use file
  (`/etc/portage/package.use/zz-bunny`), so a package's own `[pkg]` flags
  (`video_cards_nvidia`, say) still win. make.conf isn't changed.
- A setting that's left out isn't managed: bunny writes no line for it, and
  lines of your own in package.use keep working (they're kept word for word
  in `00-bunny-kept`). Once `[hardware]` sets it, your line moves to the
  backup and bunny's replaces it. Taking a setting out of `[hardware]` again
  removes bunny's line, so Gentoo's defaults apply.
- In the host file, each setting wins over the main config's on its own:
  a host file with only `video_cards` keeps the main config's `cpu_flags`.
- `bunny plan` shows a change as
  `~ graphics cards (VIDEO_CARDS): nvidia → intel nvidia`; a list that adds
  to Gentoo's defaults reads `Gentoo's defaults + …`. `bunny diff` and
  `bunny status` count it too. The switch rebuilds what uses them
  (`emerge --newuse`), which can mean compiling packages that would otherwise
  be downloaded prebuilt.
- Video decoding's packages and flags are per package, not a global `vaapi`
  flag, so only those packages are rebuilt (most of Gentoo's prebuilt ones
  already have it).
- `bunny import` reads `*/* VIDEO_CARDS:` and `*/* CPU_FLAGS_X86:` lines into
  `[hardware]`, and suggests make.conf's `VIDEO_CARDS="…"` and
  `CPU_FLAGS_X86="…"` as comments.

## `[build]`

How packages are compiled: Gentoo's `MAKEOPTS`, `CFLAGS`, `RUSTFLAGS`,
global `USE` flags, languages (`L10N`) and Portage's `FEATURES`, which
otherwise live in `/etc/portage/make.conf`. Compile jobs and compiler options usually go in the
[host file](#host-files), since the right values depend on the computer;
global USE flags and languages usually go in the main config, the same
everywhere.

```toml
[build]
makeopts = "-j8"
cflags = "-march=native -O2 -pipe"
rustflags = "-C target-cpu=native"
use = ["wayland", "pipewire", "-X"]
languages = ["en-CA", "fr"]
features = ["getbinpkg", "binpkg-request-signature", "parallel-fetch"]
```

| Setting | Default | What it does |
|---|---|---|
| `makeopts` | not managed | Gentoo's `MAKEOPTS`: how many compile jobs run at once (`-j8` is eight). Gentoo suggests no more than the number of processor threads, and about 2 GB of memory per job. |
| `cflags` | not managed | The compiler's options, for C, C++ and Fortran alike (`COMMON_FLAGS`, `CFLAGS`, `CXXFLAGS`, `FCFLAGS` and `FFLAGS`). Gentoo's default is `-O2 -pipe`; `-march=native` adds "for exactly this processor". |
| `rustflags` | not managed | The Rust compiler's options (`RUSTFLAGS`), for packages written in Rust. `-C target-cpu=native` is Rust's "for exactly this processor". |
| `languages` | not managed | The languages packages install translations, spell-checkers and help for (make.conf's `L10N`), as codes like `"en"`, `"en-CA"`, `"fr"` or `"pt-BR"`. The whole list; order doesn't matter. Gentoo lists the codes in its [L10N page](https://wiki.gentoo.org/wiki/Localization/Guide#L10N). |
| `features` | not managed | Portage's features (make.conf's `FEATURES`): turned on (`"parallel-fetch"`) or off (`"-news"`), on top of Portage's defaults. The whole list, like make.conf's line, so **keep `"getbinpkg"`** to go on downloading prebuilt packages (and `"binpkg-request-signature"` to check them). Gentoo lists them in `man make.conf`. |
| `use` | not managed | Global USE flags (make.conf's `USE`): turned on (`"wayland"`) or off (`"-X"`) for every package that has them, on top of the profile's. The whole list, like make.conf's line. A package's own [`[pkg]` `use`](#pkgcategoryname) still wins. |

bunny keeps them in its own block at the end of make.conf, where they win
over earlier lines. The rest of the file stays word for word:

```text
# BEGIN bunny: how packages are compiled ([build] in bunny.toml)
COMMON_FLAGS="-march=native -O2 -pipe"
CFLAGS="${COMMON_FLAGS}"
CXXFLAGS="${COMMON_FLAGS}"
FCFLAGS="${COMMON_FLAGS}"
FFLAGS="${COMMON_FLAGS}"
MAKEOPTS="-j8"
USE="wayland pipewire -X"
L10N="en-CA fr"
RUSTFLAGS="-C target-cpu=native"
FEATURES="getbinpkg binpkg-request-signature parallel-fetch"
# END bunny: how packages are compiled
```

- **Compile jobs and compiler options (C and Rust): nothing is rebuilt.** They count for
  packages compiled from then on, starting with the same switch. Portage
  doesn't rebuild installed packages for them.
- **Prebuilt packages are still downloaded**, as Gentoo built them: Portage
  doesn't compare `CFLAGS` when it picks one. To have a package compiled with
  your options, set `prebuilt = false` in its
  [`[pkg]`](#pkgcategoryname) entry; that counts the next time it's
  installed or updated.
- **Global USE flags rebuild packages.** The switch rebuilds every installed
  package that has a flag whose setting changes (`emerge --newuse`), then
  removes what nothing needs any more, like a `[pkg] use` change. `bunny
  plan` says roughly how many and which:

  ```text
    ~ global USE flags (USE): X -wayland → -X pipewire wayland
      About 2 installed packages will be rebuilt to match: mpv, gtk+.
      Gentoo's prebuilt packages are built with its default flags, so any of
      these built with other flags compile on this computer instead of
      downloading, now and at every update.
  ```

  The number is an estimate from the flags each installed package was built
  with; the profile or a package's own `[pkg] use` can still decide
  otherwise. A flag taken out of the list goes back to each package's
  default. Because the switch runs `emerge --newuse`, emerge can also offer
  to rebuild packages whose own default flags changed since they were built
  (a newer ebuild or profile), even when your change rebuilds nothing. It
  lists them and asks first.
- **Languages rebuild packages too**, the ones that have a language that's
  added or taken out (like LibreOffice's or Firefox's translations, or a
  spell-checker). `bunny plan` says roughly how many and which, the same way.
- **Portage features rebuild nothing**; they count from the same switch on.
  But bunny's line replaces make.conf's, so a list without `"getbinpkg"`
  stops prebuilt packages: from then on everything compiles on the
  computer. `bunny plan` says so in capitals:

  ```text
    ~ Portage features (FEATURES): binpkg-request-signature getbinpkg → parallel-fetch
      Portage features count from this switch on; nothing is rebuilt for them.
      Prebuilt packages: OFF. The new list doesn't have "getbinpkg", and it
      replaces make.conf's, so from this switch on every package compiles on
      this computer instead of downloading (hours for big ones).
      To keep downloading them, add this line to /etc/bunny/bunny.toml, right
      after the `[` of `features` under [build]:

          "getbinpkg",
  ```

  Writing `"-getbinpkg"` turns them off on purpose, and the plan says it
  quietly. It also says when prebuilt packages start, and when they're no
  longer checked for Gentoo's signature. `bunny import` leaves out the line
  `bunny install` writes (`getbinpkg binpkg-request-signature`), since a new
  install writes it anyway; any other `FEATURES` goes into `[build]`.
- Global USE flags and features are compared as sets: another order, or a flag said
  twice, isn't a change. `"-*"` isn't allowed (it would turn off every flag
  the profile turns on), and graphics and CPU flags (`video_cards_…`,
  `cpu_flags_…`) go in [`[hardware]`](#hardware) instead. `"-*"` isn't
  allowed in `features` either (it would turn off the build sandbox).
- `bunny plan` shows a change as
  `~ compile jobs (MAKEOPTS): not set → -j8`, and `bunny diff` and `bunny
  status` count it too. When make.conf already says the same, there's nothing
  to change, and bunny doesn't write its block.
- A setting that's left out isn't managed. Taking one out of `[build]` again
  removes bunny's lines, so what the rest of make.conf says counts.
- In the host file, each setting wins over the main config's on its own.
- One line of options, starting with a dash; no quotes, `$`, `` ` `` or `\`
  inside (so `-j$(nproc)` doesn't work: write the number).
- If make.conf is a folder, the block goes in a file of its own there,
  `zz-bunny`. `source` lines in make.conf keep working, but bunny doesn't
  look inside the files they name.
- `bunny import` reads all three from make.conf into `[build]`, leaving out
  Gentoo's default `-O2 -pipe`, and keeps your order of USE flags. Options
  that differ between C, C++ and Fortran, or a USE line with `-*`, can't be
  written in `[build]`; import says so, and they stay in make.conf.

A config with `-march=` and a processor's name (not `native`) in the main
file would compile programs that don't run on a computer with another
processor. Put that in the host file.

## `[generations]`

How many generations bunny keeps after each switch.

```toml
[generations]
keep = 10   # the default; 0 = never remove any automatically
```

After a switch that worked, generations older than the newest `keep` are
removed (never the systems left behind by a rollback, and never the one
you're running). `bunny clean --keep N` still removes them by hand. See
[Free up space](../tasks/free-space.md).

## `[dev]`

Developer mode, for people testing Bunny Linux: records every command and sends
reports to the developers. Off unless you add it.

```toml
[dev]
report = "auto"   # false | true | "auto"
name = "laptop"
```

Every setting is explained in [Developer mode](developer-mode.md).

## `[security]`

Which tool gives admin rights, and who gets them. bunny only manages this if
the section is there; `bunny import` writes it commented out, with what it
found on your system.

```toml
[security]
privilege = "sudo"   # "sudo" (the default) or "doas"
persist = true       # remember your password for a few minutes
admins = ["you"]     # users who get admin rights
```

| Setting | Values | Default | Meaning |
|---|---|---|---|
| `privilege` | `"sudo"` / `"doas"` | `"sudo"` | The admin tool. bunny installs it. `"sudo-rs"` (sudo rewritten in Rust) is planned once Gentoo marks it stable; it's only a testing version there today. |
| `persist` | `true` / `false` | `true` | Remember your password for a few minutes after typing it. With doas this also turns on doas's `persist` USE flag (Gentoo's prebuilt doas is built without it, so doas is compiled; it takes under a minute). |
| `admins` | user names | none | Added to the `wheel` group, which is what gets admin rights. |

On a switch, bunny:

1. installs the tool (it's added to your packages automatically)
2. writes `/etc/sudoers.d/bunny` (sudo) or `/etc/doas.conf` (doas) giving the
   `wheel` group admin rights, **after checking it with the tool's own
   checker** (`visudo -c` or `doas -C`). doas keeps all its settings in that
   one file, so bunny writes its rule first and keeps every other line you
   had after it (the plan says how many); doas uses the last rule that
   matches, so your own rules, like `nopass` for one command, still apply.
   The old file is also saved in the backup folder.
3. adds `admins` to the `wheel` group

Only root can read those files, so `bunny plan` run as yourself says "Admin
rights: not checked" and suggests running it with doas or sudo to check them
too.

Safety:

- bunny **never removes anyone** from `wheel`.
- If nobody would be in `wheel`, or an admin's name isn't a real user, bunny
  stops before changing anything, because that could lock everyone out.
- If the checker rejects the file, it's not put in place, and no packages are
  removed, so the tool you have keeps working.
- Switching from doas to sudo (or back) installs and sets up the new one
  before the old one can be removed. Take the old one out of `packages` once
  you're happy.

With sudo, Bunny Linux also:

- builds sudo **without `sendmail`**, which would otherwise install a mail
  server just to email root about failed password attempts. To keep it, add
  your own `[pkg."app-admin/sudo"]` entry (yours always wins).
- turns off sudo's one-time "lecture" message.

`sudo-rs` (a memory-safe rewrite of sudo) is planned once Gentoo marks it
stable.

## `[files]`

System files you keep next to bunny.toml, copied into place on every
computer: a NetworkManager setting, a login screen's config, anything in
`/etc` that's yours.

```toml
[files]
"/etc/NetworkManager/conf.d/wifi-powersave.conf" = "files/wifi-powersave.conf"
"/etc/greetd/config.toml" = { source = "files/greetd.toml", mode = "0644" }
```

On the left, where the file goes; on the right, where it comes from,
relative to bunny.toml's folder (so `files/greetd.toml` is
`/etc/bunny/files/greetd.toml`, in the same git repository as your config).

| | |
|---|---|
| Where it can go | Only under `/etc` and `/usr/local`. Not the files bunny manages itself (`/etc/bunny`, make.conf, `package.use` and the like, `/etc/default/grub`, `doas.conf`, bunny's sudoers file): set those with bunny.toml's own settings. |
| `mode` | The file's permissions, like `"0644"` (everyone can read it; the default) or `"0600"` (only root). Owned by root. |
| `bunny plan` | Each file that's new (`+`), has other contents (`~`, with about how many lines differ) or another mode. Run as yourself, a file only root can read isn't compared (the plan says so; run with doas to compare it too). `bunny diff` shows them too. |
| `bunny switch` | The old file goes to the backup folder, then the new one is copied in (written beside it and moved in, so never half a file). A rollback takes it back with the rest of the system. |
| Taking a line out | The file stays as it is on the system. bunny never deletes it, since you may still need it. |
| A host file's `[files]` | Added to the main config's; for the same target, the host file's line wins. Sources are still next to the main config. |

Plain copies only: no folders, no templates, nothing in home folders
(your dotfiles keep their own repository).
## `[network]`

```toml
[network]
dns_cache = true
```

| Setting | Default | What it does |
|---|---|---|
| `dns_cache` | `false` | Answer repeat name lookups on this computer: faster, and much gentler on a Pi-hole or a router's DNS (a big download can make thousands of lookups a minute). NetworkManager runs its own small dnsmasq on 127.0.0.1 and asks it first (`[main] dns=dnsmasq` in `/etc/NetworkManager/conf.d/bunny-dns.conf`); bunny installs `net-dns/dnsmasq`, marked "(from [network]: DNS cache)", and leaves dnsmasq's own service off. It counts once NetworkManager restarts. Needs NetworkManager in `services` (`bunny check` says so otherwise); the minimal install's dhcpcd and iwd aren't covered yet. `false` removes bunny's file again. |

**With Tailscale's DNS on** (MagicDNS, or an exit node such as Mullvad),
Tailscale writes `/etc/resolv.conf` itself, so lookups go to Tailscale's
resolver (100.100.100.100) instead of the cache. That works, and with an
exit node it's what keeps your lookups private; `bunny plan` says so. To use
the cache instead, `tailscale set --accept-dns=false`, which also stops
Tailscale's names and sending lookups through the exit node.

## `[flatpak]`

```toml
[flatpak]
apps = ["org.videolan.VLC", "com.valvesoftware.Steam"]
# remotes = { flathub = "https://dl.flathub.org/repo/flathub.flatpakrepo" }   (the default)
```

Step by step: [Install desktop apps with Flatpak](../tasks/flatpak.md).

| Setting | Default | What it does |
|---|---|---|
| `apps` | `[]` | Flatpak apps to install system-wide (`/var/lib/flatpak`, for every user), by ID. `bunny check` checks each looks like an ID (three or more parts separated by dots, like `org.videolan.VLC`) and isn't listed twice. A non-empty list adds `sys-apps/flatpak` to the packages, marked "(from [flatpak]: installs the apps)". |
| `remotes` | Flathub | Where apps come from: name = address (a `.flatpakrepo` file or a repository, `https://` or `http://`). Setting it replaces Flathub. Apps install from `flathub` when it's listed, otherwise from the first remote by name. Remotes are added (`flatpak remote-add --system --if-not-exists`) only while `apps` has something in it; one taken out of the list stays on the system. |

| | |
|---|---|
| `bunny plan` | Remotes to add (`+`), apps to install (`+`), apps bunny installed that left the list (`-`), and system-wide apps it didn't install, as "left alone" (`·`). An app counts as installed when `/var/lib/flatpak/app/<ID>/current` exists. A warning when Flatpak itself would be removed while apps you installed yourself still need it. |
| `bunny switch` | After the packages are installed and before unused ones are removed: `flatpak remote-add`, then `flatpak install --system --noninteractive <remote> <ID>` for each app, then `flatpak uninstall --system --noninteractive <ID>` for each one leaving and `flatpak uninstall --system --noninteractive --unused` for runtimes nothing uses. A failure is a note at the end, never a stop; the next switch tries again. bunny keeps the IDs it installed in `/var/lib/bunny/flatpak-apps`. |
| Taking an app out | Removed only if bunny installed it (it's in `/var/lib/bunny/flatpak-apps`). Apps you installed yourself, and every `--user` app, are never touched. Settings in `~/.var/app` stay. |
| Undo | `/var/lib/flatpak` is inside each generation, so a rollback puts the apps back as they were. |

Not yet: `bunny update` updating them, their versions in `bunny.lock`,
`bunny import` and `bunny add --flatpak`, a warning when no portal is
installed, choosing a remote per app, permission overrides and per-user
apps (all planned).

## `[backup]`

```toml
[backup]
earlier_versions = true
drive = "<your drive's UUID>"
every = "hour"
leave_out = ["~/Downloads", "~/.cache"]
```

Step by step: [Get back an earlier version of a file](../tasks/earlier-versions.md)
and [Back up your files to another drive](../tasks/backup-to-a-drive.md).
New after bunny 0.3.0.

| Setting | Default | What it does |
|---|---|---|
| `earlier_versions` | `false` | Every hour, a read-only btrfs snapshot of `/home` in `/home/.earlier-versions/<YYYYMMDD-HHMMSS>` (UTC), taken by the `bunny-earlier-versions` service (OpenRC, watched by `supervise-daemon`; it writes only problems, to `/var/log/bunny/earlier-versions.log`). Kept: every one from the last day (one an hour, and any taken by hand), then the newest in each day (UTC) for 30 days, then in each week. With less than 2 GB or 5% free on the drive, none is taken and the oldest one goes each hour instead (the newest always stays). `.earlier-versions` is a subvolume of its own, so a snapshot doesn't hold the ones before it. Needs `/home` to be the top of its own btrfs subvolume (`@home`, as `bunny install` makes it): otherwise `bunny plan` says why and `bunny switch` stops before changing anything. `false` stops and removes the service; the versions already kept stay. |
| `drive` | not set | The drive `bunny backup` uses when you give no folder, by the UUID of its file system (`lsblk -o NAME,SIZE,FSTYPE,LABEL,UUID`). A switch changes nothing for it. `bunny check` says when it isn't a UUID. Backups go in `Bunny backups` at the top of the drive. `bunny import` can't know it, so copy this line over yourself. Not possible yet in a host file. |
| `every` | not set | `"hour"` or `"day"`: back up to `drive` by itself. The `bunny-backup` service (OpenRC, watched by `supervise-daemon`, at the lowest priority) looks once a minute: when the last backup was started that long ago and the drive is there, it does what `bunny backup` does. After a try that failed it waits as long again, or until the drive was unplugged and is back. It never makes the first backup to a drive: that one is yours to start. It reads the config the last switch used, each time, so only turning it on or off needs a switch. Problems go to `/var/log/bunny/backup.log`; a drive that isn't there isn't one. Stopped halfway (a shutdown), it unmounts the drive, and the next backup goes on from there. Needs `drive`: `bunny check` says so. `bunny import` can't know it. Not possible yet in a host file. |
| `leave_out` | `[]` | Folders and files in `/home` that `bunny backup` doesn't copy, with or without a folder on the command line. `~/<path>` is that path in every folder directly in `/home`; `/home/<user>/<path>` only that one. Each entry is one exact path with everything in it: no patterns (`*`, `?`, `[`, `\`), no `..`, nothing outside `/home`; `bunny check` and `bunny backup` say which entry is wrong, and the backup stops before it writes anything. Every backup lists what was left out, and warns about an entry that isn't on this computer. Backups made before keep what they have. Only `bunny backup` reads it: earlier versions are snapshots of all of `/home`. `bunny import` can't know it. Not possible yet in a host file. |

| | |
|---|---|
| `bunny plan` | `+ the bunny-earlier-versions service` with what's kept and where, or `- …` when turned off, or `✗ … can't be kept here` with why. |
| `bunny switch` | Writes `/etc/init.d/bunny-earlier-versions`, adds it to the `default` runlevel and (re)starts it, which takes the first one at once. Turned off: `rc-service bunny-earlier-versions stop`, then the service file and its runlevel link go. The same for `every` and `bunny-backup`. |
| `bunny rewind` | Lists and brings back a file's versions: [Every command](commands.md#looking-never-change-anything). |
| `bunny status` | `File versions`: how old the newest is and how many are kept; ⚠ when the newest is more than two hours and ten minutes old, or there's none. `Backup`: how long ago the last `bunny backup` was; with `drive` set, ⚠ when that's more than 7 days, there was none, or the last one by itself failed. |
| `bunny import` | Writes `earlier_versions = true` when the service is there, so the next switch leaves it on. |
| Undo | The service is part of the system, so a rollback can take it away or put it back; the earlier versions are in `/home` and a rollback never touches them. |

Not yet: a NAS, a schedule other than hourly for earlier versions, a space limit, and a right-click "Earlier versions" in
the file manager (all planned, in this order of the roadmap's "Your files,
back in time").

## Host files

A file named after a computer, in a `hosts/` folder next to `bunny.toml`,
holds what belongs to that computer only:

```
/etc/bunny/
├── bunny.toml          everything you choose, the same on every computer
├── bunny.lock
└── hosts/
    ├── laptop.toml     read only on the computer named laptop
    └── desktop.toml
```

When bunny runs on `laptop`, it reads `bunny.toml`, then
`hosts/laptop.toml` on top. `bunny check` says when it used one:
`✓ /etc/bunny/bunny.toml (with /etc/bunny/hosts/laptop.toml, for this computer) looks good.`
The computer's name comes from `/etc/conf.d/hostname`.

**A copy somewhere else** (say `~/test/bunny.toml`, to try a change with
`bunny plan ~/test/bunny.toml`) usually has no `hosts/` folder next to it.
Then bunny uses this computer's host file from `/etc/bunny/hosts/` and says
so:

```
✓ /home/you/test/bunny.toml (with this computer's /etc/bunny/hosts/laptop.toml, since there's no hosts/ folder next to it) looks good.
```

Without it, everything only this computer has (GRUB, the kernel, firmware)
would show as "would be removed", and a switch from that copy would remove
them. If the copy has its own `hosts/` folder, bunny uses only that folder;
when there's no file for this computer in it, it says this computer's host
file isn't included, and what that means:

```
  ⚠ This computer's host file (/etc/bunny/hosts/laptop.toml) isn't included: /home/you/test/hosts has no laptop.toml.
```

**A mistake says which file and line it's on.** bunny checks the two files
together, so each problem has a `Where:` line pointing at the file to open:

```
✗ Found 1 problem in /etc/bunny/bunny.toml (with /etc/bunny/hosts/laptop.toml, for this computer):

  • "" in `services` isn't a valid service name.
    Where: /etc/bunny/hosts/laptop.toml, line 20
    Fix: Use the plain service name, for example "sshd".
```

There's no `Where:` line when the problem isn't about one line you wrote:
a setting bunny adds by itself (a desktop's services, say). The same item
listed twice in one file shows both lines (`lines 4 and 9`). A file that
isn't valid TOML at all (a missing `]`, a stray quote, a misspelled
setting) stops before these checks. That message names the file, shows the
line with a pointer under the spot, and then says what it means and what
to change:

```
✗ /etc/bunny/bunny.toml has a mistake in it
  TOML parse error at line 5, column 1
  |
5 | services = ["sysklogd"]
  | ^
invalid array
expected `]`
In plain words: a list that opens with [ isn't closed, or two items have no
comma between them. The line shown is where the reader gave up; the mistake is
usually at the end of line 3.
Fix: add the missing ] at the end of the list, or the missing comma between two
     items.
```

The first lines are the TOML reader's own words; "In plain words" and "Fix"
are bunny's. For an unclosed list the reader points at the line *after* the
mistake, so bunny says which line to look at instead. A misspelled setting
or choice gets the closest real name ("The closest one is `undo_entry`").

A line longer than 200 characters is cut short in the message, with `…`
where it was cut, so one enormous line can't fill the screen.

**No config should make bunny crash.** Every day, GitHub's machines spend
an hour feeding bunny millions of broken and random configs and host files
(this is called *fuzzing*), and check that each one gets a message naming
the file instead of a crash. That makes a crash unlikely, but it can't
prove there are none. If a config ever does make bunny crash, that's a
bug: please report it, with the file. A config that ever made it crash is
kept and checked again by bunny's tests.

**What isn't covered yet:** bunny explains the slips it knows (an unclosed
list or quote, a missing comma or `=`, a value of the wrong kind, a setting
or section it doesn't know, the same section twice, brackets nested far too
deep). For a rarer one you get the reader's message and the line only.
Check any file yourself, without changing anything:

```sh
bunny check
```

A package name no repository has, and a USE flag its package doesn't have,
say where they are in the same way:

```
✗ 1 package in the config doesn't exist in your package repositories:
  • www-client/firefx: did you mean www-client/firefox, www-client/firefox-bin?
    Where: /etc/bunny/bunny.toml, line 12
```

A host file can have:

| Setting | What it does |
|---|---|
| `packages` | Added to the main list. A package in both is fine. |
| `services` | Added to the main list. |
| `[pkg."category/name"]` | USE flags for this computer. For a package in both files, the host file's entry wins. |
| `[hardware]` | Graphics cards and CPU features (see [`[hardware]`](#hardware)). Each setting here wins over the main config's. |
| `[build]` | Compile jobs, compiler options and global USE flags (see [`[build]`](#build)). Each setting here wins over the main config's. |
| `[machine]` | A record of how `bunny install` set up the disk: `disk`, `encrypted`, `efi_uuid`, `root_uuid`, `luks_uuid`, `home_disk`, `swap`, `hibernate`, `timezone`, `keymap`. bunny reads it but never changes disks from it. |

`bunny install` writes one with what the computer needs to start (the kernel,
firmware, GRUB, filesystem tools, `cryptsetup` for an encrypted disk) and the
`[machine]` record. `bunny add` and `bunny remove` change `bunny.toml`, not
the host file; edit the host file by hand.

Undo puts this computer's host file back too, along with `bunny.toml` and
`bunny.lock` (see [The config goes back too](generations.md#the-config-goes-back-too)).

## The TOML section trap

In TOML, **everything below a `[section]` header belongs to that section**.
So this is wrong:

```toml
[system]
init = "openrc"
packages = ["app-misc/tmux"]   # ✗ this is now [system].packages
```

Put `packages` and `services` **above** the first `[section]`. bunny spots this
mistake and tells you how to fix it.

## What bunny.toml doesn't cover yet

- Some settings in `/etc/portage/make.conf`, like `LINGUAS` and the Python
  and Lua versions (left as they are; the rest is in [`[build]`](#build),
  and graphics cards and CPU features in [`[hardware]`](#hardware))
- Flatpak updates, permission overrides and per-user Flatpak apps (the
  apps themselves are in [`[flatpak]`](#flatpak))

These are planned. Until then, manage them the usual Gentoo way.

*Last checked with bunny 0.2.0.*
