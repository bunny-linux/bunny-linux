# Install a program

*For anyone with Bunny Linux (or bunny on Gentoo) who wants a new program.
Before this: [Check that everything is in order](status.md). After this:
[Remove a program](remove.md), or [Undo a change](undo.md) if you change
your mind.*

In short, three commands:

```sh
bunny search video player
bunny add mpv
mpv --version
```

Find it, add it, check it's there. The rest of this page is what each step
shows and what to do when it asks something.

## Find it

```sh
bunny search video player
```

```
  media-video/mpv         Media player based on MPlayer and mplayer2
  media-video/vlc         Media player and framework with support for most multimedia files
  ...
To install one: bunny add <name>
```

Search looks at names **and** descriptions, so you can search for what a
program does. Installed ones are marked `(installed)`.

`bunny search` looks in every repository that's downloaded: Gentoo's tree,
Bunny Linux's own, and any you added. You can also look on
[packages.gentoo.org](https://packages.gentoo.org), Gentoo's package site,
which shows each package's versions, whether they're stable or testing, and
its USE flags.

If nothing matches a single word, bunny suggests close names:

```
$ bunny search firefx
Nothing matches "firefx".
  Did you mean: www-client/firefox, www-client/firefox-bin, www-client/firefox-l10n?
```

## Add it

```sh
bunny add mpv
```

bunny:

1. finds the full name (`media-video/mpv`)
2. adds it to `/etc/bunny/bunny.toml` (keeping your comments and layout)
3. shows what will change and asks
4. saves a snapshot of your system, so you can undo
5. installs it, and records the exact version in `bunny.lock`

Press **Enter** at "Apply these changes? [Y/n]".

Then bunny asks emerge for its full list and shows it: what you asked for
first, then anything it needs that you don't have yet:

```
emerge will install 3 packages, all prebuilt:
  + media-video/mpv     0.40.0

  And 2 packages it needs:
  + media-libs/libass   0.17.3
  + media-video/ffmpeg  7.1.1

Install these? [Y/n]
```

That question only appears when the list has more than you asked for. A long
list of dependencies is folded after the first 15 (`--verbose` shows them
all). `compile` marks packages that are built on your computer instead of
downloaded prebuilt. `ready-made` marks `-bin` packages (like
`games-util/heroic-bin`): the program's own download, unpacked as it is,
with nothing to compile.

Sometimes the list also has packages you already have, marked `~` and
installed again at the same version. bunny says why when emerge does:

```
  ~ net-misc/curl      8.16.0 (rebuild: USE +adns)
  ~ sys-devel/gettext  0.23.1 (rebuild: libunistring changed)
```

- `USE +adns`: a USE flag changed (`+` turned on, `-` turned off), so it's
  built with the new setting.
- `libunistring changed`: a library it uses got a new version that isn't
  compatible with the old one, so it has to be rebuilt against it. When
  bunny can't tell which library, it says `a library it uses changed`.
- Just `(rebuild)`: emerge didn't say why.

**Big programs:** some, like Firefox, take hours to compile. If a prebuilt
version exists (`www-client/firefox-bin`), bunny says so before anything
starts. Answer **n**, then `bunny add www-client/firefox-bin`. (Firefox also
comes in two kinds, the newest and a long-term one: see [Choose your
Firefox](firefox.md).)

While it installs you see one line that keeps moving:

```
  ⠹ [101/102] Compiling www-client/firefox 153.7.0  ·  37%  ·  24m 10s
```

The spinner turns as long as work is happening. The percentage appears when
the build reports how far it is; when it doesn't, bunny shows how long the
same package took last time, if it was installed on this computer before.
emerge's full output is saved in `/var/log/bunny/` (or run with `--verbose`
to watch it scroll by).

If you say **no** at either question, nothing is installed and `bunny.toml` is
put back exactly as it was.

Some packages leave a message after installing (a setup step, a tip). bunny
shows those at the end under **Messages from installed packages**. A message
that only says to turn on a service bunny turned on in the same change (like
elogind's "not started from any runlevel … `rc-update add elogind boot`") is
left out; it's still in the log in `/var/log/bunny/`.

**Not found anywhere?** It may be in another repository (GURU, say). Look it
up on [gpo.zugaina.org](https://gpo.zugaina.org), which searches every
repository on Gentoo's list, then see
[Where programs come from](../start/after-installing.md#where-programs-come-from).
Or it may be a Flatpak (below).

## Check it worked

The program is now on the system like any other:

```sh
mpv --version
```

You should see its version. (A program with windows only opens inside a
desktop; from the text console, asking for its version is the check.)

```sh
grep mpv /etc/bunny/bunny.toml
```

shows the line bunny added, `"media-video/mpv",`, so the same program comes
along to any computer you install from this config. And `bunny status`
should say everything is applied.

## Several at once

```sh
bunny add mpv yt-dlp
```

## When the name isn't clear

A typo (a letter missing, extra, changed, or two swapped):

```
✗ There's no package called "mvp".
  Did you mean: media-video/mpv, media-sound/mup?
```

The right name in the wrong category comes first (`tree` is in `app-text`):

```
✗ There's no package called "app-misc/tree".
  Did you mean: app-text/tree, dev-cpp/tree, app-misc/ytree?
```

Several packages with the same name:

```
✗ Several packages are called "git". Pick one:
    bunny add dev-ruby/git
    bunny add dev-vcs/git
```

Gentoo's helper packages don't count here: `acct-user/…` and `acct-group/…`
(system accounts some programs need) and `virtual/…`. So `bunny add openssh`
means `net-misc/openssh`, not `virtual/openssh`.

Use the full name it suggests.

## With specific features (USE flags)

`bunny add` installs with the default features. To change them, edit
`bunny.toml` and add a section for the package:

```toml
[pkg."media-video/mpv"]
use = ["vaapi", "-lua"]
```

then run `bunny switch`. A word on its own turns a feature on; with `-` in
front it's turned off. To see what a package's flags mean, look it up on
[packages.gentoo.org](https://packages.gentoo.org).

## When emerge needs settings changed

Bigger programs often need a few settings first: a USE flag on one of the
libraries they use, a testing version of something, or a licence that isn't
accepted by default (programs that aren't free software, like Spotify). On
Gentoo you'd run emerge, add what it asks for, run it again, and repeat. bunny does those
rounds for you, on a copy of the settings (nothing changes while it works),
and shows everything at once:

```text
A few settings have to change first. Finding them (a minute or two)…

To install this, these settings need to change:

  USE flags
    dev-qt/qtbase         opengl vulkan wayland  needed by dev-qt/qtwayland
    dev-qt/qtdeclarative  opengl vulkan wayland  to match dev-qt/qtbase
    xfce-base/libxfce4ui  wayland                needs one of wayland X

  Testing versions
    dev-cpp/cpptrace  ~amd64  needed by gui-apps/quickshell

As lines in /etc/bunny/bunny.toml:

    [pkg."dev-cpp/cpptrace"]
    keywords = ["~amd64"]

    [pkg."dev-qt/qtbase"]
    use = ["opengl", "vulkan", "wayland"]

    [pkg."dev-qt/qtdeclarative"]
    use = ["opengl", "vulkan", "wayland"]

    [pkg."xfce-base/libxfce4ui"]
    use = ["wayland"]

Should bunny write them for you and continue? (n: write them yourself) [Y/n]
```

The first part says what has to change and why. The second is the same thing
the way it's written in `bunny.toml`, for the first five packages.

"What you asked for" means the packages in your config (Portage calls them
`@selected`). For the odd setting that would surprise anyone, bunny adds why
in brackets, like Firefox needing `xvfb` on the X server: its optimised build
trains itself on an invisible screen.

- **Yes** (or just Enter): bunny writes them into your `bunny.toml` (into each
  package's existing `[pkg]` section, if it has one) and the install carries
  on.
- **No**: nothing changes. bunny shows every line again, with the file they go
  in, and stops. Write them in and run the same command again. A package that
  already has a `[pkg]` section is shown apart, as the section should become:
  change that one, because a second section for the same package is a mistake.

> **Rather not be asked?** Put this in `bunny.toml`, and bunny only shows the
> lines and stops, as after a no:
>
> ```toml
> [system]
> needed_settings = "show"
> ```
>
> If there's a `[system]` section already, add only the second line to it.
> `--yes` still counts as a yes for that one command. To check that it worked,
> run `bunny check`: it should find no problems.

Sometimes the full install, which also checks everything already on the
system, finds a few more USE flags than the first search did. bunny then asks
again with just those, up to four rounds, and only stops if emerge still wants
more after that. If you say no at any round, nothing changes and the settings
added in earlier rounds are taken back out of `bunny.toml`. The lines bunny
then shows are those of every round, so nothing is missing.

How it chooses, so you know what you're agreeing to:

- **"Needs one of A or B"** (or exactly one of them): Wayland first, then
  whichever turns a feature on rather than off.
- **"Needs this one flag"**, e.g. a program that only works with one Python
  version (`python_targets_python3_13`): that flag is turned on for it.
- **A flag you set yourself is never flipped back.** When something else
  wants it the other way, it's usually a prebuilt package built without it:
  that package gets the same flag, so a prebuilt copy that matches is used
  (Gentoo builds most big packages several ways). If none matches, it's
  compiled instead, marked `prebuilt = false`.
- **Testing versions** only for the packages that have no stable one.
- **Licences** only for the packages emerge says need one. Accepting a
  licence means you agree to its terms, so bunny always asks (like the rest);
  the list ends with where to read them.

For Spotify it looks like this:

```text
  Licences
    media-sound/spotify  Spotify  licence not accepted by default, needed by what you asked for
    Accepting a licence means you agree to its terms. Gentoo keeps the text in
    /var/db/repos/gentoo/licenses/ (for example: less /var/db/repos/gentoo/licenses/Spotify).
```

Saying yes adds `license = ["Spotify"]` to `[pkg."media-sound/spotify"]`
(see [`license`](../reference/config.md#pkgcategoryname)).

If emerge still can't work it out, bunny says what's in the way and how to
fix it, and changes nothing. For a message it doesn't know yet, it shows the
end of emerge's own.

## Software that needs systemd

**systemd** is the program that starts most Linux systems and their
services. Bunny Linux starts with OpenRC instead, and the two can't be
installed together. Many programs can use systemd but don't need it: for
those it's a USE flag called `systemd`, which is off here.

> **If you see this:**
>
> ```text
> ✗ tmux's USE flag `systemd` needs systemd, which this system doesn't use.
>   Bunny Linux starts with OpenRC, and the two can't be installed together.
>   The flag is optional: tmux installs without it.
>   Fix: take "systemd" out of `use` in your bunny.toml: under app-misc/tmux
>        or under [build]. If it's in neither, turn it off:
>        [pkg."app-misc/tmux"]
>        use = ["-systemd"]
> ```
>
> Nothing was changed. Open your `bunny.toml`, look for `systemd` under that
> package (or under `[build]`), and take it out. If it isn't in there, add
> the two lines at the end of the message.

Then install it again:

```sh
bunny add <package>
```

It worked when the end says `✓ This system now matches` and your config's
name.

> **If you see this:** `✗ <package> needs systemd, which this system doesn't
> use.` with nothing about a USE flag: the program only works with systemd,
> so it can't be installed on Bunny Linux. Nothing was changed. `bunny search
> <what it does>` may find another program for the same job, or the program
> may exist as a [Flatpak](flatpak.md).

What this can't do yet: when you add several programs at once and one of
them needs systemd, none is installed. Leave that one out and add the others
again. The big example is GNOME, which leans on systemd throughout, so it
isn't offered as a desktop.

## When bunny.lock holds back something it needs

A program can need a newer version of something you already have, most
often a newer **slot** (a version that installs beside the old one, like
LLVM 23 next to LLVM 22). [bunny.lock](../reference/lock-and-pins.md)
keeps every package at the version you have, so emerge can't use the newer
one. bunny asks what you'd like, instead of showing emerge's "have been
masked" message:

```text
✗ bunny.lock is holding back lld 23, which firefox needs.
  bunny.lock keeps every package at the version you have: lld 22.1.3 (slot 22).
  Anything newer counts as an update, and updates wait for `bunny update`.
  firefox picked the newer one by itself, with its USE flag llvm_slot_23.

  What would you like to do?
    1) Keep lld 22: firefox uses the one you have. Adds to bunny.toml:
       [pkg."www-client/firefox"]
       use = ["llvm_slot_22", "-llvm_slot_23"]
    2) Let lld 23 in for this switch, beside lld 22. Only lld is let through;
       everything else stays as bunny.lock says, and the lock then records both.
    3) Stop here. Nothing is changed.
  Choose 1, 2 or 3 [1]:
```

Type a number and press Enter (Enter alone picks the number in brackets).

- **1, keep what you have:** the program is told to use the version you
  already have, with the USE flag that picks it (here Firefox's
  `llvm_slot_22`), written into its `[pkg]` section. Nothing new comes in.
  This is offered only when the program has a flag for the version you have.
- **2, let it in:** for this one switch, lld's pin covers only the slot you
  have (22), so lld 23 installs beside it. Every other package stays pinned.
  Afterwards bunny.lock lists both slots. When the newer version is in the
  *same* slot (or bunny can't tell), lld's pin is left out for this switch
  instead, so lld itself may move to its newest version.
- **3, stop:** nothing changes, and settings added earlier in this switch
  are taken back out of `bunny.toml`.

Then the switch goes on by itself. After answer 2 it goes straight to the
install list, because nothing you said yes to has changed. Answer 1 changes
`bunny.toml`, so the plan is shown again. If the program needs settings too
(the section above), bunny asks about those next.

**When it holds back several,** you get one list and one question. emerge
only ever names the first, so bunny looks for the rest before it asks. That
can take a minute or two:

```text
  bunny.lock is in the way. Looking for everything it holds back…

✗ bunny.lock is holding back 3 packages:
    a newer nspr, which firefox needs (you have 4.38.2)
    a newer nss, which firefox needs (you have 3.120)
    a newer libaom, which firefox needs (you have 3.13.1)
  bunny.lock keeps every package at the version you have. Anything newer
  counts as an update, and updates wait for `bunny update`.

  What would you like to do?
    1) Let all 3 in for this switch. Only these are let through; everything
       else stays as bunny.lock says, and the lock then records the new versions.
    2) Stop here. Nothing is changed.
  Choose 1 or 2 [2]:
```

When some of them can stay at the slot you have, "Keep" is the first answer
here too. It names what stays, and bunny asks again if something else is
still held back after that.

**To check that it worked:** the switch ends with `✓ This system now matches
/etc/bunny/bunny.toml.`, and `bunny status` shows ✓ next to Versions.

The same works for any choice of version a program makes with a flag:
`llvm_slot_*`, `python_single_target_*`, `lua_single_target_*`.

> **If you see this:** `bunny didn't ask, because of --yes. Nothing was
> changed.` With `--yes` bunny can't ask, so it stops and prints the
> `[pkg]` lines for option 1. Add them to `bunny.toml` and run it again, or
> run the command without `--yes` to choose option 2, or update everything
> on purpose with `doas bunny update`.

What this can't do yet: you can't let in some packages of a list and not the
others, it doesn't pick an option for you, and with
`--yes` there's no way to say "let it in" (only by running without
`--yes`). To check whether your lock is holding something back right now,
run the switch without `--yes`: the question above is the check.

## Big programs with Flatpak

Some big desktop programs are easier as **Flatpaks**: ready-made bundles from
[Flathub](https://flathub.org), the main Flatpak store, that download in
minutes instead of compiling, run in a sandbox, and update on their own
schedule. Steam, Spotify, Discord and OBS are common examples.

**The usual way on Bunny Linux is to list them in `bunny.toml`**, so they
come back after an undo and on another computer:
[Install desktop apps with Flatpak](flatpak.md).

The steps below are the other way: apps just for you, in your home folder,
installed with the `flatpak` command. bunny doesn't track these, and on
another computer you install them again.

**1. Install Flatpak:**

```sh
bunny add sys-apps/flatpak
```

**2. Add Flathub, once.** Flatpak apps can go in your home folder, just
for you, with **no sudo** (`--user`). That's what this page uses:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

Nothing is printed when it works. `flatpak remotes` should list `flathub`
with `user` next to it.

**3. Find and install an app.** Search, then install by the app's ID (the
long name in the "Application ID" column):

```sh
flatpak search vlc
```

```sh
flatpak install --user flathub org.videolan.VLC
```

It lists what it will download (the app and the *runtime*, the shared base
many Flatpaks use) and asks; press Enter or type `y`.

**4. Run it:**

```sh
flatpak run org.videolan.VLC
```

After you next log in, it's also in your desktop's launcher. Flatpak apps need
a desktop, and for file pickers and links a *portal*: see
[Make apps look right on a Wayland desktop](gtk-apps.md).

Keep them up to date with:

```sh
flatpak update --user
```

To remove one: `flatpak uninstall --user org.videolan.VLC`.

> **For everyone on the computer instead?** List the app in `[flatpak]`
> in `bunny.toml` ([Install desktop apps with Flatpak](flatpak.md)): bunny
> installs it system-wide (`/var/lib/flatpak`), and every user sees it.

(`bunny update` doesn't update Flatpaks yet.)

Last checked with bunny 0.3.0.
