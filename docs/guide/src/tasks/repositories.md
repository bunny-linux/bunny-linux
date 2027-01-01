# Add a repository (GURU, hyproverlay and others)

*For anyone whose program lives outside Gentoo's own package tree (Mango in
GURU, Hyprland in hyproverlay). Before this: [Install a
program](install.md). After this: back to [Install a program](install.md) to
add it.*

Most programs come from Gentoo's own package tree, but some live somewhere
else: Mango in **GURU**, Hyprland in **hyproverlay**. This page shows how to
add one of those places to your system, how to check it worked, and how to
take it away again.

## First, two words

- A **package repository** is a collection of recipes for building
  programs. Gentoo calls each recipe an *ebuild*. Gentoo's own repository
  (its *package tree*, about 20,000 programs) is always there.
- Any other repository is called an **overlay** in Gentoo's words: it lies
  "over" Gentoo's tree and adds packages that aren't in it. bunny says
  *repository*; the Gentoo Wiki and forums say *overlay*. They mean the same.

Gentoo keeps a [list of known repositories](https://repos.gentoo.org) (a few
hundred). bunny can add any repository on that list by its name.

> **Only add repositories you trust.** Gentoo's developers check the
> packages in Gentoo's own tree. They don't check the ones in other
> repositories, and installing a package runs its build steps as root, with
> full power over your computer.
>
> - **GURU** is run by a Gentoo project: Gentoo users look after it
>   together, and Gentoo developers keep an eye on it.
> - **hyproverlay** and most others are run by people outside Gentoo. They're
>   usually fine (hyproverlay is where Gentoo itself sends people for
>   Hyprland), but you're trusting those people.

## bunny never adds one by itself

Adding a repository means trusting the people who run it, so bunny leaves
it to you: it never adds one on its own guess. If `bunny add` can't find a
package, it says so, suggests `bunny search`, and points here. The sections
below show how to add one by hand; it's a line or two in `bunny.toml`.

When you then add a package from it, bunny still helps with one thing: if
the package needs testing versions of other packages from the same
repository, it lists them under "Testing versions" and asks once. Press
Enter to accept. More on this in
[When emerge needs settings changed](install.md#when-emerge-needs-settings-changed).

## What it needs: git, and nothing else

bunny downloads repositories with **git**, Bunny Linux's own `bunny`
repository included. That's why your starter `bunny.toml` lists
`dev-vcs/git` in `packages`, with a comment saying so. Keep it there while
you have any repositories: if it goes, `bunny check` and `bunny plan` warn
you (`⚠ repositories lists …, but git isn't in packages`), since the next
switch would remove git and your repositories would stop updating.

**You don't need `eselect repository`.** On plain Gentoo that tool writes a
small file in `/etc/portage/repos.conf/` that tells Portage where a
repository is. bunny writes the same file itself
(`/etc/portage/repos.conf/bunny-<name>.conf`) when you add a repository.

You can still use it: Gentoo's own tools always work on Bunny Linux. A
repository added with `eselect repository` works like any other, but it isn't
in your `bunny.toml`, so it won't come to your next computer. `bunny status`
points it out:

```
· Repositories  not in your config: hyproverlay (added outside bunny)
                They work, but won't come to your next computer. To keep it:
                  bunny repo add hyproverlay
```

## Add GURU by hand

Do this when you want a package from GURU (Mango, for example).

**1. Check the package really is in GURU.** Look it up on
[gpo.zugaina.org](https://gpo.zugaina.org), which searches every repository on
Gentoo's list. The page for a package shows which repositories have it
(`guru` in the list), and the versions, with `~amd64` meaning testing.

**2. Open your config:**

```sh
sudo nano /etc/bunny/bunny.toml
```

**3. Find the `repositories` line.** It's near the top, above the first line
in square brackets (`[system]`). On a fresh install it says:

```toml
repositories = ["bunny"]
```

Add `"guru"` inside the brackets, with a comma:

```toml
repositories = ["bunny", "guru"]
```

It has to stay **above** the first `[section]` line: everything below a
`[section]` line belongs to that section (see
[the TOML section trap](../reference/config.md#the-toml-section-trap)).

**4. If the package only has testing versions** (step 1 told you), add this
at the very end of the file, with the package's full name:

```toml
[pkg."category/name"]
keywords = ["~amd64"]
```

**5. Save and close:** Ctrl+O, Enter, then Ctrl+X.

**6. Download the repository and install the package:**

```sh
bunny add category/name
```

Use the full name (`category/name`) the first time: a repository that isn't
downloaded yet can't be searched, so bunny can't look up a short name in it.
It says so:

```text
· category/name isn't in the repositories downloaded so far. guru is in your config but not downloaded yet; the switch downloads it first and checks the name before installing anything.
```

Then the plan shows `Repositories to add: + guru`, and after you say yes:

```text
==> Adding the guru repository: Gentoo User Repository, …
  ✓ Downloaded guru · 17.5 MB
```

followed by the install as usual.

## Add hyproverlay by hand

The same steps, with the name `hyproverlay`. If you already added GURU, the
line holds both, in any order:

```toml
repositories = ["bunny", "guru", "hyproverlay"]
```

Then `bunny add` the package with its full name, for example:

```sh
bunny add gui-apps/hypridle
```

(For Hyprland, see [its page](../desktops/hyprland.md): the same steps with
hyproverlay.)

## Just download it, without installing anything yet

After editing `repositories`, run:

```sh
sudo bunny switch
```

It shows `Repositories to add: + guru` and the trust note, and asks. Say yes:
it downloads the repository and changes nothing else (if nothing else in
your config changed). Now `bunny search` finds its packages, and short names
work with `bunny add`.

## Check it worked

```sh
ls /var/db/repos
```

You should see the repository's folder next to `gentoo` and `bunny`:

```text
bunny  gentoo  guru
```

Search inside it:

```sh
bunny search mango
```

You should see `gui-wm/mangowm` in the results (a package from GURU). And
`bunny plan` should end without any "Repositories to add" section: the
config and the system agree.

## A repository that isn't on Gentoo's list

**Planned.** Today bunny only adds repositories by the name Gentoo's list
gives them (plus Bunny Linux's own, `bunny`). Giving bunny a repository's
web address yourself, so it's set up the same way on every computer, is
later work.

Until then, Portage's own way works, and bunny leaves it alone. You write
the repository's settings file yourself, once on each computer:

```sh
sudo nano /etc/portage/repos.conf/myrepo.conf
```

with these lines (the name in brackets and the address are the
repository's own; its page usually gives them):

```ini
[myrepo]
location = /var/db/repos/myrepo
sync-type = git
sync-uri = https://example.org/someone/myrepo.git
auto-sync = yes
```

Save, close, then download it:

```sh
sudo emaint sync --repo myrepo
```

You should see git's download lines, then `=== Sync completed for myrepo`.
Then add `"myrepo"` to `repositories` in `bunny.toml` too. bunny sees the
repository is already set up and uses it as it is; without that, `bunny plan`
lists it as "Also set up, but not in your config's repositories", and shows
the line to add and where it goes. The catch:
this file isn't part of `bunny.toml`, so on another computer you write it
again by hand.

## Remove a repository

**1.** Remove the programs you installed from it first, if you don't want
them any more (they stay installed otherwise, but get no more updates):

```sh
bunny remove gui-wm/mangowm
```

**2.** Open `bunny.toml` (`sudo nano /etc/bunny/bunny.toml`), take the name
out of `repositories`, and delete the `[pkg."…"]` blocks you added for its
packages (they do no harm, but they're clutter). Save and close.

**3.** Apply it:

```sh
sudo bunny switch
```

The plan shows:

```text
Repositories no longer in your config (bunny stops using them):
  - guru
  Packages you installed from them stay installed, but get no more updates.
```

Say yes. bunny removes its settings file for the repository
(`/etc/portage/repos.conf/bunny-guru.conf`, kept in the switch's backup).
The downloaded files stay in `/var/db/repos/guru`; at the end bunny says the
exact command to delete them if you want the space back. As with every
switch, `bunny rollback` undoes it.

## If you see this

> **"There's no package called …"** after adding a repository by hand: the
> repository isn't downloaded yet, so short names can't be found. Use the
> full `category/name`, or run `sudo bunny switch` first to download it.

> **"… only available as a testing version"** or a "Testing versions" list:
> the package has no stable version. Accept the list bunny offers, or add
> `keywords = ["~amd64"]` for it yourself (above).

> **"There's no repository called "…" in Gentoo's list of repositories"**:
> the name is misspelled, or the repository isn't on Gentoo's list. Check it
> at [repos.gentoo.org](https://repos.gentoo.org) and fix `repositories`.
> Nothing was installed.

> **"Repositories are downloaded with git, which isn't installed."** git
> isn't in your `packages`. Run `bunny add dev-vcs/git`, then the command
> again. (When `dev-vcs/git` *is* in your `packages` but not installed yet,
> the switch installs it first by itself: "==> Installing git first".)

> **"Couldn't download the … repository"**: bunny shows the end of git's
> message and where the full log is (`/var/log/bunny/…-download-<name>.log`).
> Usually the network: check you're online (`ping -c 3 gentoo.org`) and try
> again. Running the same command again downloads it again, even when the
> failed try left an empty folder in `/var/db/repos/<name>`.
>
> When the repository's server answers with an error (git says `The
> requested URL returned error: 502`, `503` or `504`), the server is busy or
> down for a moment. bunny says "The server of hyproverlay answered with an
> error (504). Trying again in 30 seconds (1 of 3)…" and tries three times
> in all. If it still fails, the message ends "the problem is on the
> server's side, not this computer's connection. Wait a while, then run
> this again." Your connection is fine; nothing was installed. Codeberg,
> where some repositories live (hyproverlay, for Hyprland), has days like
> this: wait an hour and run the same command. A `404` is different: the
> address is wrong or the repository moved, and trying again won't help.

Every setting on this page, exactly: [`repositories`](../reference/config.md#repositories)
and [`[pkg]`](../reference/config.md#pkgcategoryname).

*Last checked with bunny 0.3.0.*
