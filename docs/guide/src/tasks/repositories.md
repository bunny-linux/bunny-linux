# Add a repository (GURU, hyproverlay and others)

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

## The easy way: let bunny offer it

For a few well-known packages, bunny already knows where they live: Mango
and its effects library (GURU), Hyprland and Hyprshot (hyproverlay), and
Howdy, face unlock (kcning). Ask for one with `bunny add` as usual:

```sh
bunny add hyprland
```

What it does: looks for Hyprland, finds it isn't in Gentoo's tree, and tells
you where it is. You should see:

```text
· gui-wm/hyprland isn't in Gentoo's own package tree. It's in the hyproverlay repository.
  It's run by people outside Gentoo, and Gentoo doesn't check its packages.
  Packages run their build steps as root, so only add repositories you trust.
  It only has testing versions there, so bunny also accepts those for:
    gui-wm/hyprland
Add the hyproverlay repository to your config, and install gui-wm/hyprland from it? [y/n]
```

Type `y` and press Enter. (Enter on its own doesn't count here: adding a
repository is your decision, so bunny waits for `y` or `n`.)

bunny then writes two things into `/etc/bunny/bunny.toml`. The repository's
name goes into the `repositories` list near the top:

```toml
repositories = ["bunny", "hyproverlay"]
```

and a line that accepts the package's *testing versions* (explained below)
goes at the end:

```toml
[pkg."gui-wm/hyprland"]
keywords = ["~amd64"]
```

Then it shows the plan, which starts with:

```text
Repositories to add:
  + hyproverlay

  · Repositories besides Gentoo's own aren't checked by Gentoo's developers,
    and their packages run build steps as root. Only add ones you trust.
```

and asks again before changing anything. Say yes, and bunny downloads the
repository first (`✓ Downloaded hyproverlay · …`), then installs the package
from it.

## Testing versions, and why you accept them

Every package version in Gentoo is marked either **stable** (Gentoo has
tried it for a while and calls it ready) or **testing** (newer, works for
most people, not declared ready yet). By default you only get stable
versions. Gentoo's word for "testing on a normal 64-bit PC" is `~amd64`.

Packages in other repositories often have only testing versions, so without
saying you accept them there's nothing to install. The line for that, one
block per package, goes at the **end** of `bunny.toml`:

```toml
[pkg."gui-wm/mangowm"]
keywords = ["~amd64"]
```

You only need it for packages that have no stable version. If you forget one,
bunny notices before installing anything and offers to add it for you:

```text
To install this, these settings need to change:

  Testing versions
    gui-libs/hyprutils  ~amd64  needed by gui-wm/hyprland

Add them to /etc/bunny/bunny.toml and continue? [Y/n]
```

Press Enter to accept. (Hyprland needs several of its own libraries this way,
so expect a short list the first time.) More on this in
[When emerge needs settings changed](install.md#when-emerge-needs-settings-changed).

## Add GURU by hand

Do this when you want a package from GURU that bunny doesn't offer by itself.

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

(For Hyprland itself, `bunny add hyprland` does all of this for you, as
above.)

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
lists it as "Also set up, but not in your config's repositories". The catch:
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

> **"Couldn't download the … repository"**: bunny shows the end of git's
> message and where the full log is (`/var/log/bunny/…-download-<name>.log`).
> Usually the network: check you're online (`ping -c 3 gentoo.org`) and try
> again.

Every setting on this page, exactly: [`repositories`](../reference/config.md#repositories)
and [`[pkg]`](../reference/config.md#pkgcategoryname).
