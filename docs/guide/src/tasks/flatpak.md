# Install desktop apps with Flatpak

*For: anyone with a desktop who wants big apps (Steam, Discord, OBS, VLC…)
ready-made from Flathub. Before this: a working desktop (see
[Desktops](../desktops/plasma.md)). After this: the app is in your launcher,
listed in `bunny.toml`, so it comes back after an undo and on another
computer.*

**What you'll have at the end:** the apps you list under `[flatpak]` in
`bunny.toml` are installed for every user on the computer, `bunny plan`
shows them like packages, and taking one out of the list removes it.

In short, on your new system, add this to `/etc/bunny/bunny.toml` (the ID
comes from the app's page on [flathub.org](https://flathub.org)):

```toml
[flatpak]
apps = ["org.videolan.VLC"]
```

then:

```sh
bunny switch
```

The rest of this page is each step, what you should see, and what this
can't do yet.

## What Flatpak is, and why it's in bunny.toml

A **Flatpak** is a desktop app packaged with everything it needs, from
[Flathub](https://flathub.org), the main Flatpak store. It downloads in
minutes instead of compiling, and runs in a *sandbox* (it only sees the
files and devices it asks for). Each app is built on a **runtime**: a shared
base, like a small system of its own, downloaded once and shared by the
apps that use it.

Gentoo packages come first on Bunny Linux; Flatpak is for big desktop apps
that are easier this way. Listing them in `bunny.toml` means:

- **They're part of the system.** bunny installs them system-wide (in
  `/var/lib/flatpak`, for every user), and that folder is in each
  generation, so [undo](undo.md) brings back the apps as they were.
- **They come back.** On [another computer](another-computer.md), the same
  `bunny.toml` installs the same apps.
- **Nothing is removed by surprise.** bunny only removes apps *it*
  installed, once you take them out of the list. Apps you installed
  yourself are left alone.

## 1. Find the app's ID

On your computer's browser, open [flathub.org](https://flathub.org) and
search for the app. Its page has an **Install** button; next to it (or
under it) is the install command, which ends with the app's **ID**, like:

```text
flatpak install flathub org.videolan.VLC
```

The ID is the last word: `org.videolan.VLC`. It's the app maker's web
address backwards, plus the app's name. Copy it exactly: capitals count.

## 2. List it in bunny.toml

On your new system, open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

(Or `doas nano …` if you chose doas at install.) Add a `[flatpak]` section
at the **end** of the file (a `[section]` takes every line below it, so
keep it below the top-level `packages = […]` and `services = […]` lines):

```toml
[flatpak]
apps = ["org.videolan.VLC"]
```

More than one app: `apps = ["org.videolan.VLC", "com.discordapp.Discord"]`.
Save and close (Ctrl+O, Enter, Ctrl+X in nano).

Check it:

```sh
bunny check
```

You should see `✓ /etc/bunny/bunny.toml looks good.`

> **If you see this:**
>
> ```text
> • "vlc" in [flatpak] apps isn't a Flatpak app ID.
>   Fix: Use the app's ID: the last word of the install command on the app's page at https://flathub.org, like "org.videolan.VLC" (three or more parts separated by dots, no spaces).
> ```
>
> The list has a name instead of an ID. Replace it with the ID from step 1.

## 3. Apply it

```sh
bunny switch
```

bunny asks for your password (it runs itself with sudo or doas). The plan
shows Flatpak itself, Flathub, and the app:

```text
Packages to install:
  + sys-apps/flatpak   (from [flatpak]: installs the apps)

Flatpak remotes to add ([flatpak]):
  + flathub (https://dl.flathub.org/repo/flathub.flatpakrepo)

Flatpak apps to install ([flatpak] apps, from flathub, for every user):
  + org.videolan.VLC
  The first app also downloads the runtime it's built on (often a few
  hundred MB).
```

- **`sys-apps/flatpak`** is the Flatpak program itself. bunny adds it
  because the list isn't empty; you don't need it in `packages`.
- **Flathub** is added once, as a *remote* (a place Flatpak downloads apps
  from). After that, the plan doesn't show it again.

Press **Enter** at "Apply these changes? [Y/n]". bunny takes a snapshot,
installs Flatpak with the other packages, then the apps. You should see,
near the end:

```text
Flatpak apps…
  ✓ Flatpak can now install apps from flathub.
  ✓ Installed org.videolan.VLC (Flatpak).
```

The first app takes a while: it downloads its runtime too. Later apps on
the same runtime are quick.

## 4. Start it

Log out and back in once after the first Flatpak app: that's when your
desktop learns where Flatpak apps keep their launcher entries. Then it's in
your launcher like any other app. From a terminal:

```sh
flatpak run org.videolan.VLC
```

To check what's installed system-wide:

```sh
flatpak list --system --app --columns=application,origin
```

Each line is an app ID and where it came from (`flathub`).

## Removing one

Take its ID out of `apps`, save, and run `bunny switch`. The plan shows:

```text
Flatpak apps to remove (no longer in [flatpak] apps):
  - org.videolan.VLC
  bunny installed them, so it removes them. Their settings in your home
  folder (~/.var/app) are kept.
```

bunny removes the app, then any runtime no other app uses. If you empty the
list completely, Flatpak itself is removed too, like any package that
leaves your config. When apps you installed yourself still need it, the
plan warns first:

```text
⚠ Flatpak itself (sys-apps/flatpak) leaves with the last app in [flatpak]
  apps, but these Flatpak apps you installed yourself still need it:
  com.example.App
  To keep them working, add "sys-apps/flatpak" to `packages`.
```

## Apps you installed yourself

bunny never removes a Flatpak app it didn't install. System-wide apps that
aren't in your list are shown at the end of the plan:

```text
Also installed, but not in your config's [flatpak] apps (left alone):
  · com.example.App
  Add them to [flatpak] apps to keep track of them in your config.
```

Adding one to `apps` is enough: it's already installed, so nothing is
downloaded. (bunny still treats it as yours: if you take it out of the list
later, it stays installed.)

Apps installed with `--user` (in your home folder, see
[Install a program](install.md#big-programs-with-flatpak)) are outside
bunny entirely: not in the plan, not in a generation, never touched.

## Apps from somewhere other than Flathub

`remotes` sets where apps come from. Without it, it's Flathub:

```toml
[flatpak]
apps = ["org.example.App"]
remotes = { example = "https://example.org/repo/example.flatpakrepo" }
```

Setting `remotes` replaces the default, so list Flathub too if you still
want it. Apps are installed from Flathub when it's in the list, otherwise
from the first remote by name; choosing a remote per app isn't possible
yet. Only add remotes you trust: an app from them runs on your computer.

## What it costs

Disk space. Runtimes are big (often several hundred MB each), and because
`/var/lib/flatpak` is in each generation, an old generation keeps the
runtimes it had until it's cleaned. [`[generations] keep`](../reference/config.md#generations)
(10 by default) bounds that; [Free up space](free-space.md) says more.

## What doesn't work yet

- **Updates.** `bunny update` doesn't update Flatpak apps yet (planned
  next). Until then, update them by hand:

  ```sh
  sudo flatpak update --system
  ```

  The app's version isn't recorded in `bunny.lock` yet either, so another
  computer gets the newest version from Flathub, not the same one.
- **`bunny import` and `bunny add`** don't know about Flatpaks yet
  (planned): you edit `[flatpak]` by hand.
- **File pickers and screen sharing** inside Flatpak apps need a *portal*
  for your desktop. bunny doesn't check for one yet (planned); see
  [Make apps look right on a Wayland desktop](gtk-apps.md).
- **Taking a remote out of `remotes`** doesn't remove it from the system;
  `sudo flatpak remote-delete <name>` does.
- **Per-app permissions** (`flatpak override`) and **per-user apps** in
  `bunny.toml` aren't possible yet.

Exactly what `[flatpak]` accepts is in
[bunny.toml, every setting](../reference/config.md#flatpak).

*Tested so far by bunny's own tests and an automated install in the test
VM; not yet on a full desktop. If a step doesn't match what you see,
please [tell us](../start/helping-test.md).*
