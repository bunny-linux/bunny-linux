# Install desktop apps with Flatpak

*For anyone with a desktop who wants big apps (Steam, Discord, OBS, VLC…)
ready-made from Flathub. Before this: a working desktop: [KDE
Plasma](../desktops/plasma.md), [Hyprland](../desktops/hyprland.md),
[Mango](../desktops/mango.md) or [Sway](../desktops/sway.md). After this:
the app is in your launcher, listed in `bunny.toml`, so it comes back after
an undo and on another computer.*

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
  To keep them working, add this line to /etc/bunny/bunny.toml, right after the
  `[` of `packages`:

    "sys-apps/flatpak",
```

## Apps you installed yourself

An app you installed outside bunny (from the COSMIC Store or another app
store, with `flatpak install`, or from a file) works as usual, and bunny
never removes it. To have it in your config too, so it comes back on
another computer, ask bunny where it came from.

On your new system, as your user:

```sh
bunny status
```

If any system-wide app isn't in your `[flatpak] apps`, you'll see a
**Flatpak** line like this:

```text
· Flatpak       2 apps not in your config (installed outside bunny)
                From flathub: org.gnome.Calculator
                To keep it in your config:
                  bunny add --flatpak org.gnome.Calculator
                org.example.Tool was installed from a file. It won't update
                unless its maker set up a repository, and installing from your
                config won't bring it back. Keep the file, or ask the maker
                whether they have a repository.
```

The `·` means it's information, not a problem. bunny looks at where each
app came from (the *remote* Flatpak installed it from) and tells three kinds
apart:

- **From Flathub** (or whichever remote your config installs apps from):
  the line under it is one command that keeps them all. Copy it whole
  (with several apps it can go on over more lines, each but the last
  ending in ` \`: copy all of them, and the shell reads one command):

  ```sh
  bunny add --flatpak org.gnome.Calculator
  ```

  bunny asks for your password, adds the ID to `[flatpak] apps` in your
  config (making the section if it isn't there), and runs a switch. You
  should see first:

  ```text
  org.gnome.Calculator is already installed, so nothing is downloaded. From now on
  your config keeps it, so it comes back on your next computer. bunny still never
  removes it: you installed it, not bunny.
  ```

  The plan that follows has nothing to download for it. Press **Enter** at
  "Apply these changes? [Y/n]". Afterwards, `bunny status` no longer lists
  it. bunny still treats the app as yours: if you take it out of the list
  later, it stays installed (`sudo flatpak uninstall --system <ID>` removes
  it).
- **From a file** (a *bundle*, `something.flatpak`): see the next section.
- **From the developer's own repository**: see the next section too.

The plan shows the same apps at its end, without the explanations:

```text
Also installed, but not in your config's [flatpak] apps (left alone):
  · org.gnome.Calculator
  `bunny status` says where each came from, and how to keep it in your
  config.
```

`bunny add --flatpak` also works for an app that isn't installed yet: it
adds the ID and the switch installs it from Flathub, like editing the file
by hand in step 2.

Apps installed with `--user` (in your home folder, see
[Install a program](install.md#big-programs-with-flatpak)) are outside
bunny entirely: not in the plan, not in `bunny status`, not in a
generation, never touched.

## Flatpaks from a developer's website

Some apps aren't on Flathub: their maker offers a Flatpak on their own
website instead. It comes in one of two shapes, and they behave very
differently:

- **A `.flatpakref` or `.flatpakrepo` file.** Opening it (or `flatpak
  install https://…/app.flatpakref`) adds the maker's *repository* as a
  remote, then installs the app from it. The app updates from there like
  one from Flathub.
- **A `.flatpak` file** (a *bundle*). Installing it (`flatpak install
  something.flatpak`) copies the app out of the file. Usually there's no
  repository behind it, so nothing updates it, and the file sitting in your
  Downloads is the only copy.

What bunny can do with each today:

- **A bundle can't be kept in the config**, and that isn't something bunny
  can fix: there's nothing to download it from on another computer. Keep
  the file somewhere you back up, and ask the maker whether they have a
  repository (or a Flathub listing).
- **An app from a maker's repository can't be kept in the config yet**
  (planned): bunny installs every app from one remote for now (Flathub,
  unless `remotes` says otherwise), so it can't yet say "this app comes
  from that remote". The app keeps working and is never removed; it just
  won't come along to your next computer on its own.

To see the remote each system-wide app came from, and every remote's
address:

```sh
flatpak list --system --app --columns=application,origin
flatpak remotes --system --columns=name,url
```

A remote whose address is empty, often named after the file with
`-origin` at the end, is a bundle's.

> **If you see this** (after `bunny add --flatpak`):
>
> ```text
> ✗ org.example.Tool was installed from a file. It won't update unless its maker
>   set up a repository, and installing from your config won't bring it back. Keep
>   the file, or ask the maker whether they have a repository.
> Nothing was changed.
> ```
>
> The app came from a bundle file, so it can't go into `[flatpak] apps`:
> another computer would have nowhere to get it from. Nothing was changed;
> the app is still installed. If the maker has it on Flathub, uninstall the
> file's copy (`sudo flatpak uninstall --system org.example.Tool`) and run
> `bunny add --flatpak org.example.Tool` to get Flathub's.

> **If you see this** (after `bunny add --flatpak`):
>
> ```text
> ✗ org.example.Tool comes from example-origin
>   (https://flatpak.example.org/repo/), its maker's own repository, which your
>   config doesn't list. bunny installs every app from flathub for now, so it
>   can't keep this one in [flatpak] apps yet (planned), and it won't come to your
>   next computer. It keeps working, and it isn't removed.
> Nothing was changed.
> ```
>
> Not possible yet, as the message says. Nothing was changed.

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
- **`bunny import`** doesn't write your Flatpak apps into `[flatpak]` yet,
  and `bunny remove` doesn't take them out (both planned): take an ID out
  of `apps` by hand. `bunny add --flatpak` works (above).
- **Apps from a developer's own repository** can't be kept in the config
  yet, and apps from a file never can (see
  [Flatpaks from a developer's website](#flatpaks-from-a-developers-website)).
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
