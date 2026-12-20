# Software that isn't in Gentoo

*For anyone who needs a program with no Gentoo package: a download, an
AppImage, an SDK. Before this: [Install a program](install.md) (look in
Gentoo first) and [Install desktop apps with Flatpak](flatpak.md). After
this: [Check that everything is in order](status.md).*

Sooner or later you'll want a program that has no Gentoo package: a game
launcher a company ships as a download, an AppImage from a project's
website, an SDK, a tool that only has instructions for Ubuntu or Arch.

Good news first. On NixOS these are often painful, because NixOS keeps
its files in unusual places (`/nix/store/…`) and a program built for
"normal Linux" can't find the libraries it expects. **Bunny Linux keeps the
normal Linux file layout** (`/usr/lib`, `/usr/bin`, `/opt`), the same one
Ubuntu, Fedora and Arch use, so downloaded programs usually just run.

The catch is the other half of what makes Bunny Bunny: **only what's in
`bunny.toml` comes along to another computer.** Everything on this page
except the first recipe lives outside it. Each recipe says what that means
and how to keep track.

Try them in this order; the first one that works is the best one:

1. [It may be in Gentoo after all](#1-first-check-it-really-isnt-a-package)
   (or in another repository)
2. [Flatpak](#2-a-flatpak) for desktop apps
3. [An AppImage](#3-an-appimage), a single file you download
4. [A vendor download in /opt](#4-a-vendors-download-or-installer-in-opt)
   (a tarball or installer)
5. [distrobox](#5-ubuntu-only-or-arch-only-tools-distrobox): a little
   Ubuntu or Arch inside Bunny
6. [Python and Node tools](#6-python-and-node-tools-pipx-a-venv-npm) with
   pipx or npm, in your home folder

| Recipe | In `bunny.toml`? | Survives `bunny rollback`? | Tested on Bunny |
|---|---|---|---|
| 1. A package | yes | it's part of the system | yes |
| 2. Flatpak | yes, in `[flatpak]` (system-wide) | yes: undo puts the apps back as they were | bunny's tests and the test VM |
| 3. AppImage | no (FUSE is) | yes (home folder) | steps 1–5, on a fresh install |
| 4. `/opt` | no | **no**: rolling back to before you installed it removes it | not yet |
| 5. distrobox | no (the `podman` package is) | the boxes yes (home folder) | not yet |
| 6. pipx, npm | no (`pipx` and `nodejs` are) | yes (home folder) | not yet |

"Not yet" means it's written from the Gentoo Wiki and the tools' own
documentation and hasn't been tried on a Bunny install yet. If a step
doesn't match what you see, please
[tell us](../start/helping-test.md).

## 1. First, check it really isn't a package

A package is always the best way: bunny installs it, updates it with
everything else, rolls it back, and puts it on your next computer too.

**Search Gentoo's tree** (and any repository you've added):

```sh
bunny search heroic
```

```
  games-util/heroic-bin   GOG and Epic Games launcher
To install one: bunny add <name>
```

Look out for names ending in **`-bin`**: those are the company's own
download, packaged for Gentoo. You get the vendor's program *and* bunny
looking after it. `bunny add games-util/heroic-bin` and you're done. (Like
many `-bin` packages, Heroic is only in Gentoo's *testing* branch: bunny
says so, lists it, and asks before accepting the testing version. Press
Enter.)

**Search the other repositories.** If `bunny search` finds nothing, look
the program up on [gpo.zugaina.org](https://gpo.zugaina.org), which searches
every repository on Gentoo's list. If it's in one (often **GURU**, Gentoo's
user-run repository), add that repository:

```sh
bunny repo add guru
```

bunny checks the name is on Gentoo's list, shows what the repository is
and who runs it, and asks before changing anything. Press Enter. It adds
the line to `bunny.toml` and downloads the repository. Now `bunny add`
finds the package. Read the trust warning on
[Add a repository](repositories.md) before you add one; that page also
shows how to write the line yourself, and how to take a repository away
again (`bunny repo remove guru`).

## 2. A Flatpak

For desktop apps (Discord, Spotify, OBS, Bottles…), a Flatpak from
[Flathub](https://flathub.org) is the next best thing: no compiling, it
runs in a sandbox, and it updates itself with `flatpak update`. Many
companies publish their app there themselves.

List them in `bunny.toml` and bunny installs them for every user, and
they come back on another computer:

```toml
[flatpak]
apps = ["org.videolan.VLC"]
```

The step-by-step recipe is on
[Install desktop apps with Flatpak](flatpak.md).

Apps you installed with `--user` (in your home folder) aren't in
`bunny.toml`. To keep a list of those you can copy:

```sh
flatpak list --user --app --columns=application
```

prints the ID of every one, one per line (like `org.videolan.VLC`). Add
them to `[flatpak] apps` instead, or paste the list into a note (see
[Keep a note of what's outside bunny.toml](#keep-a-note-of-whats-outside-bunnytoml)).

## 3. An AppImage

*Steps 1 to 5 are tested on a fresh Bunny install (the automated VM
test runs them); the launcher entry in step 6 isn't tested yet.*

An **AppImage** is a whole program in one file: download it, make it
runnable, run it. Nothing is installed; deleting the file removes it.

**1. Make a folder for them.** `~/Applications` is the usual place (`~`
means your home folder). Keeping them in one place makes them easy to
find, update and back up.

```sh
mkdir -p ~/Applications
```

**2. Download the AppImage into it.** From the program's website or its
GitHub "Releases" page, pick the file ending in `.AppImage` (or
`.appimage`) for **x86_64**. This example uses Neovim's, which also works
on a text console, so you can try it without a desktop:

```sh
cd ~/Applications
```

```sh
curl -LO https://github.com/neovim/neovim/releases/latest/download/nvim-linux-x86_64.appimage
```

You should see a progress bar, then your prompt again. `ls` shows
`nvim-linux-x86_64.appimage`.

**3. Make it runnable.** Downloaded files aren't allowed to run until you
say so:

```sh
chmod +x nvim-linux-x86_64.appimage
```

Nothing is printed when it works.

**4. Install FUSE, once.** An AppImage mounts itself like a little disk
to run, using **FUSE** (*Filesystem in Userspace*, the kernel feature
that lets programs provide a filesystem). A fresh Bunny install doesn't
have FUSE's tools, so the first try fails. On a fresh install in the
test VM, Neovim's AppImage says:

```
Error: No suitable fusermount binary found on the $PATH
Error: $FUSERMOUNT_PROG not set
```

Older AppImages say `dlopen(): error loading libfuse.so.2` instead.
Both have the same fix. Gentoo keeps FUSE version 2 as `sys-fs/fuse` in
*slot* `0` (a slot lets two versions of one package be installed side by
side; slot `3` is FUSE 3). Slot `0` has both things AppImages look for:
the `fusermount` helper that new AppImages need, and the `libfuse.so.2`
library that older ones need:

```sh
bunny add sys-fs/fuse:0
```

bunny shows the plan and asks; press Enter. It then asks a second time,
"Install these?", with emerge's full list (FUSE brings a small package it
needs, `sys-fs/fuse-common`); press Enter again. This one *is* in `bunny.toml`, so your other
computers get it too.

> **If you see this:** `Nothing was changed.` after `bunny add`. One of
> the two questions got a "no" (or no answer), so bunny put everything
> back. Run the `bunny add` line again and press Enter at both.

**5. Run it:**

```sh
./nvim-linux-x86_64.appimage --version
```

You should see `NVIM v0.…` and a few more lines. (For a desktop app,
leave out `--version` and its window opens.)

> **If you see this:** `No suitable fusermount binary found`, or
>
> ```
> dlopen(): error loading libfuse.so.2
>
> AppImages require FUSE to run.
> ```
>
> FUSE isn't installed yet: do step 4. If you can't install it, the
> AppImage can unpack itself into a folder instead, which needs no FUSE:
> `./nvim-linux-x86_64.appimage --appimage-extract` makes
> `squashfs-root/`, and `squashfs-root/AppRun` starts the program.

> **If you see this:** `bash: ./nvim-linux-x86_64.appimage: Permission
> denied`. Step 3 was missed: run the `chmod +x` line.

**6. Put it in your app launcher (optional).** Desktop launchers (rofi,
fuzzel, KDE's menu) list programs from small text files called *desktop
entries*. Yours go in `~/.local/share/applications`:

```sh
mkdir -p ~/.local/share/applications
```

```sh
nano ~/.local/share/applications/nvim-appimage.desktop
```

Paste this, changing the name and file to yours:

```ini
[Desktop Entry]
Type=Application
Name=Neovim (AppImage)
Exec=/home/you/Applications/nvim-linux-x86_64.appimage %F
Terminal=true
Categories=Utility;
```

Change `you` to your user name (`whoami` prints it). `Terminal=true` is
only for programs that run in a terminal, like Neovim; for a program
with its own window, use `Terminal=false`. Save and close. It shows up in
the launcher straight away (on some, after you log out and in again).

For an icon, add a line `Icon=/home/you/Applications/name.png` pointing
at any picture. Many AppImages carry their own: `--appimage-extract`
(above) unpacks it, and the `.png` or `.svg` at the top of
`squashfs-root/` is the one.

**Updating:** download the new version, `chmod +x` it, and delete the
old file (and fix the `Exec=` line if the name changed).

**On another computer:** AppImages live in your home folder, so they come
along when you copy your home folder, not with `bunny.toml`. `sys-fs/fuse:0`
does come along.

## 4. A vendor's download or installer in /opt

*Not tested on Bunny yet.*

Some programs only come as a `.tar.gz` (a "tarball", a compressed folder)
or a `.sh` installer from the company: an IDE, a game launcher, a
printer driver, an SDK. `/opt` is the traditional place for them (*opt*
for "optional": one folder per program, kept apart from the system's
own).

First, check again for a `-bin` package (recipe 1): many of these exist
in Gentoo, and then bunny looks after updates for you.

**A tarball.** For a program called *example* (put your file's name
in):

```sh
sudo tar -xf ~/Downloads/example-1.2.tar.gz -C /opt
```

Nothing is printed. `ls /opt` shows the new folder, often with a version
in its name. Many vendors' instructions say exactly what to run next;
usually it's a program inside a `bin` folder:

```sh
/opt/example-1.2/bin/example
```

To type just `example`, link it into `/usr/local/bin` (the folder for
programs you install yourself; it's already on your `PATH`, the list of
folders your shell looks in):

```sh
sudo ln -s /opt/example-1.2/bin/example /usr/local/bin/example
```

**An installer (`.sh` or `.run`).** Make it runnable and start it. When
it asks where to install, choose `/opt/<name>`:

```sh
chmod +x ~/Downloads/example-installer.sh
```

```sh
sudo ~/Downloads/example-installer.sh
```

Many of these also offer to install just for you, in your home folder
(no `sudo`). That's often the better choice on Bunny: see "Rollback"
below.

**Why it works.** The program looks for its libraries in `/usr/lib` and
`/usr/lib64`, and they're there, like on any other distro. If one is
missing, it says so:

> **If you see this:** `error while loading shared libraries:
> libsomething.so.1: cannot open shared object file: No such file or
> directory`. The program needs a library you don't have. List every
> missing one:
>
> ```sh
> ldd /opt/example-1.2/bin/example | grep "not found"
> ```
>
> Then find which Gentoo package has it. Searching the file's name
> without the numbers usually works (`bunny search libsomething`). If
> not, `e-file` asks Gentoo's online file list (`bunny add app-portage/pfl`
> installs it):
>
> ```sh
> e-file libsomething.so.1
> ```
>
> `bunny add` the package it names, then try again.

**What to know:**

- **It isn't in `bunny.toml`**, so it won't come along to another
  computer, and `bunny update` doesn't update it (the program's own
  updater, or a new download, does).
- **Rollback.** `/opt` is part of the system, so it's in each saved
  generation. Rolling back to a generation from *before* you installed
  it takes it away again (install it again afterwards). Things in your
  home folder are never rolled back.
- **Removing it:** `sudo rm -r /opt/example-1.2` and
  `sudo rm /usr/local/bin/example`.

## 5. Ubuntu-only or Arch-only tools: distrobox

*Not tested on Bunny yet.*

Some tools only ship a `.deb` for Ubuntu, or live in Arch's AUR, and
nothing else. **distrobox** runs a small Ubuntu, Arch or Fedora *inside*
Bunny, as a container (a separate set of system files sharing your
kernel). It shares your home folder, your screen and your sound, so an
app inside it feels like any other: you can even put it in your app
menu.

It runs containers with **podman**, which needs no background service
and works as your normal user.

**1. Install distrobox and podman:**

```sh
bunny add app-containers/podman app-containers/distrobox
```

Press Enter at the plan. If bunny says one is only available as a
testing version, it lists it and asks; press Enter to accept.

**2. Check your user can have a container.** A container needs a range
of spare user IDs set aside for you, listed in `/etc/subuid` and
`/etc/subgid`:

```sh
grep "^$(whoami):" /etc/subuid /etc/subgid
```

You should see two lines like `/etc/subuid:you:100000:65536`. If nothing
is printed, give yourself a range (put your user name in place of `you`):

```sh
sudo usermod --add-subuids 100000-165535 --add-subgids 100000-165535 you
```

and run the `grep` again.

**3. Make a box.** For Ubuntu (it downloads about 30 MB the first time):

```sh
distrobox create --name ubuntu --image ubuntu:24.04
```

You should see it pull the image and end with
`Distrobox 'ubuntu' successfully created.` For Arch, use
`--name arch --image archlinux:latest`.

**4. Go into it:**

```sh
distrobox enter ubuntu
```

The first time takes a minute while it sets the box up. Then your prompt
changes to something like `you@ubuntu`. You're in Ubuntu now, in your own
home folder:

```sh
cat /etc/os-release
```

should say `Ubuntu`. Install things with Ubuntu's tools here
(`sudo apt install …`, or `sudo apt install ./something.deb` for a
downloaded `.deb`). Inside the box, `sudo` needs no password. In an Arch
box, `sudo pacman -S …`, and an AUR helper like `yay` works as on Arch.

**5. Make it show up outside the box.** Still inside the box, for an app
with a window (put its name in place of `example`):

```sh
distrobox-export --app example
```

It now appears in your app launcher, marked with the box's name. For a
command-line tool, export its program into `~/.local/bin` instead:

```sh
distrobox-export --bin /usr/bin/example --export-path ~/.local/bin
```

Type `exit` to leave the box. The exported app or command starts the box
by itself when you use it.

> **If you see this:** `there might not be enough IDs available in the
> namespace` (from podman). Step 2 is missing: add the ID range, then run
> `podman system migrate` and try again.

> **If you see this:** a warning that `The cgroupv2 manager is set to
> systemd but there is no systemd user session available`. Bunny uses
> OpenRC, not systemd, so tell podman to manage containers itself. Make
> `~/.config/containers/containers.conf` (`mkdir -p ~/.config/containers`
> first) with these two lines:
>
> ```toml
> [engine]
> cgroup_manager = "cgroupfs"
> ```

**What to know:**

- The boxes live in your home folder (`~/.local/share/containers`), so
  rollbacks don't touch them, and `bunny.toml` doesn't know about them.
  On another computer, run `distrobox create` again. `distrobox list`
  shows the ones you have.
- Update a box from inside it the box's own way (`sudo apt upgrade`).
- Remove one with `distrobox rm ubuntu`.

## 6. Python and Node tools: pipx, a venv, npm

*Not tested on Bunny yet.*

Many command-line tools install with `pip install …` or
`npm install -g …`. On Bunny, they go in **your home folder**, never in
the system:

> **Never `sudo pip install`.** Gentoo blocks it on purpose: Gentoo's
> packages own the system's Python, and pip writing in between would break
> them in ways that are hard to find. You'll see:
>
> ```
> error: externally-managed-environment
>
> × This environment is externally managed
> ```
>
> That's not a bug to work around (please don't use
> `--break-system-packages`). Use one of the ways below.

**A Python program you run (pipx).** pipx gives each program its own
private Python folder (a *virtual environment*, or venv), so they never
clash. pipx isn't in Gentoo's own repository but in **GURU** (see
[recipe 1](#1-first-check-it-really-isnt-a-package) and
[Add a repository](repositories.md)), so add that first if you haven't:

```sh
bunny repo add guru
```

```sh
bunny add dev-python/pipx
```

It's a testing version there, so bunny asks before accepting it; press
Enter.

```sh
pipx ensurepath
```

This adds `~/.local/bin`, where pipx puts programs, to your `PATH`. Close
the terminal and open a new one (or log out and in) for it to take
effect. Then install the tool, for example:

```sh
pipx install yt-dlp
```

You should see `installed package yt-dlp …` and `done! ✨ 🌟 ✨`.
`yt-dlp --version` now works. Update everything with `pipx upgrade-all`;
remove one with `pipx uninstall yt-dlp`.

(Before reaching for pipx, `bunny search` it: `yt-dlp`, for one, is also
a Gentoo package.)

**Python libraries for your own code (a venv).** In your project's
folder:

```sh
python -m venv .venv
```

```sh
. .venv/bin/activate
```

Your prompt now starts with `(.venv)`. Inside it, plain `pip install …`
works and only touches `.venv`. `deactivate` leaves it.

**Node tools (npm).** Install Node first, then tell npm to put "global"
tools in your home folder instead of the system's:

```sh
bunny add net-libs/nodejs
```

```sh
npm config set prefix ~/.local
```

Now `npm install -g something` (no `sudo`) puts the tool in
`~/.local/bin`, the same folder pipx uses. If the command isn't found
afterwards, run `pipx ensurepath` from above (if you use pipx), or add
this line to the end of `~/.bashrc` and open a new terminal:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

**What to know:** pipx, `nodejs`, the GURU line and anything you
`bunny add` are in `bunny.toml`. The tools you install with them are in your home folder,
so they're not, and rollbacks leave them alone.

## Keep a note of what's outside bunny.toml

Everything from recipes 2 to 6 is on this computer only. The simplest way
to not forget it is a comment at the end of `bunny.toml`. bunny keeps your
comments when it changes the file, and if your config is in git (see
[Keep your config in git](../start/after-installing.md#keep-your-config-in-git)),
the note goes everywhere your config does:

```sh
sudo nano /etc/bunny/bunny.toml
```

```toml
# Outside bunny.toml (install these by hand on a new computer):
#   Flatpak:   org.videolan.VLC, com.discordapp.Discord
#   AppImage:  ~/Applications/nvim-linux-x86_64.appimage (from neovim's GitHub releases)
#   /opt:      example 1.2, from example.com/download
#   distrobox: ubuntu (ubuntu:24.04): has the vendor's .deb for the printer
#   pipx:      yt-dlp
```

Lines starting with `#` are only notes; bunny reads past them. When you
set up [another computer](another-computer.md), this list is your
checklist.
