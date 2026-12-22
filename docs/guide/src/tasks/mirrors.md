# Pick faster download servers (mirrors)

*For anyone with Bunny Linux installed whose downloads are slow (an update
that crawls, a download that stops halfway), or who would rather use a
server in their own country. Before this: [Update your system](update.md).
After this: nothing you need; the next page under Keeping it healthy is [Undo a
change](undo.md).*

**What you'll have at the end:** source code and ready-made packages
coming from a server you chose, Gentoo's own address kept as the spare,
and a way to check it and to go back.

> **You can skip this whole page.** What it costs: nothing, for most
> people. A fresh install downloads from Gentoo's own address, which works
> everywhere. It only matters if that address is slow or unreliable where
> you live.

## What a mirror is

Gentoo's files are copied onto many servers around the world, run by
universities and companies. Each copy is a **mirror**. They all hold the
same files, so the only difference is how fast and how reliable each one is
from where you sit.

A Bunny Linux system downloads three kinds of things, from three settings:

| What | Used when | The setting |
|---|---|---|
| **Source code** (Gentoo calls these *distfiles*) | a program is compiled on your computer | `GENTOO_MIRRORS` in `/etc/portage/make.conf` |
| **Ready-made packages** (the *binhost*) | a program is installed already built, which is most of them on a default install | `sync-uri` in a file in `/etc/portage/binrepos.conf/` |
| **The package list** (the *tree*) | `bunny update` fetches the newest list, once a day at most | `sync-uri` for `[gentoo]` in `/etc/portage/repos.conf` |

Steps 1 to 4 set the first two, which is where the waiting is. Step 5 is
the package list, and most people never need it.

**Is it safe to use someone else's server?** Yes. A mirror can't hand you a
changed file. Ready-made packages are signed by Gentoo, and on a Bunny
Linux install Portage refuses one whose signature is wrong. Source code is
checked against the checksums in the package list, which is signed too. A
bad mirror can make a download fail; it can't make it lie.

The commands use `doas`. If your system was set up with sudo, type `sudo`
in its place.

## 1. Find a server near you

On any computer, in a browser, open Gentoo's list:
<https://www.gentoo.org/downloads/mirrors/>

It's sorted by part of the world, then by country. Find your country (or
the nearest one), and copy an address that starts with `https://`. They
look like `https://mirror.example.org/gentoo/`, and the part after the
name differs from server to server, so copy the whole thing.

## 2. Tell your terminal which one

**On your Bunny Linux system, as your user.** Put your address between the
quotes in the first line; the other lines are pasted as they are:

```sh
MIRROR="https://mirror.example.org/gentoo/"
MIRROR="${MIRROR%/}/"
wget -q --spider "${MIRROR}releases/amd64/autobuilds/latest-stage3-amd64-openrc.txt" && echo "This server answers and has Gentoo's files."
```

What they do: the first line remembers your address as `$MIRROR` for the
rest of this terminal window, so the next steps can be pasted without
editing. The second makes sure it ends in exactly one `/`. The third asks
the server for one small file that every complete mirror has, without
downloading it.

You should see:

```text
This server answers and has Gentoo's files.
```

> **If you see nothing at all**
>
> The server didn't answer, or it isn't a complete copy. Nothing has been
> changed yet. Check the address for typos, or pick another server from the
> list and do this step again.

Keep this terminal window open for steps 3 and 4: `$MIRROR` is forgotten
when you close it.

## 3. Source code

**On your Bunny Linux system, as your user,** in the same window:

```sh
echo "GENTOO_MIRRORS=\"${MIRROR} https://distfiles.gentoo.org/\"" | doas tee -a /etc/portage/make.conf
```

This adds one line to the end of `/etc/portage/make.conf`, Portage's main
settings file. The line lists two servers, tried in that order: yours,
then Gentoo's own address as the spare, for the day yours is down or
doesn't have a brand-new file yet.

Check it:

```sh
portageq envvar GENTOO_MIRRORS
```

You should see your address, then `https://distfiles.gentoo.org/`.

## 4. Ready-made packages

On a default install most programs arrive already built, so this is the
step that speeds up most updates.

> **Compiling everything?** If you chose "compile everything" when
> installing, your system doesn't download ready-made packages, and this
> step changes nothing for you. It's harmless either way.

**On your Bunny Linux system, as your user,** in the same window:

```sh
doas sed -i "s|^sync-uri *= *.*/releases/|sync-uri = ${MIRROR}releases/|" /etc/portage/binrepos.conf/*.conf
```

The folder `/etc/portage/binrepos.conf/` holds one small file that says
where ready-made packages come from. Its `sync-uri` line holds a long
address, and this command replaces only the front of it (the server) and
keeps the end (which set of packages fits your system).

> **The file's name depends on when your system was installed.** Installs
> from late 2026 call it `gentoo.conf`; older ones call it
> `gentoobinhost.conf`, which is the name
> [Gentoo's wiki](https://wiki.gentoo.org/wiki/Binary_package_quickstart)
> still uses. The command above works for both, and leaves alone any other
> file there that doesn't point at Gentoo's packages (a builder of your
> own, say).

Look at the result:

```sh
grep -h "^sync-uri" /etc/portage/binrepos.conf/*.conf
```

You should see your server's address, then
`releases/amd64/binpackages/` and a few more words, like:

```text
sync-uri = https://mirror.example.org/gentoo/releases/amd64/binpackages/23.0/x86-64
```

Then check that your server really has them:

```sh
wget -q --spider "$(grep -h '^sync-uri.*/releases/' /etc/portage/binrepos.conf/*.conf | head -n 1 | sed 's|^sync-uri *= *||; s|/*$||')/Packages" && echo "Ready-made packages: found on your server."
```

You should see:

```text
Ready-made packages: found on your server.
```

> **If you see nothing at all**
>
> Your server doesn't have the ready-made packages where Portage will
> look for them. Put Gentoo's own address back for this one setting, and
> keep your server for source code:
>
> ```sh
> doas sed -i "s|^sync-uri *= *.*/releases/|sync-uri = https://distfiles.gentoo.org/releases/|" /etc/portage/binrepos.conf/*.conf
> ```

> **If you see this: `No such file or directory`**
>
> Your system has no file for ready-made packages. That happens when bunny
> was added to a Gentoo system that never used them. There's nothing to
> change here; you're done with this step.

> **If you see this: `Not a directory`**
>
> On some older installs `/etc/portage/binrepos.conf` is one file, not a
> folder. Run the same commands with `/etc/portage/binrepos.conf` at the
> end, in place of `/etc/portage/binrepos.conf/*.conf`.

That's it. The next `bunny update` or `bunny add` downloads from your
server. Nothing needs restarting.

## 5. The package list (most people skip this)

> **Skipping this costs nothing** unless `bunny update` often stops at
> "syncing the package list" with a timeout. The list is small, bunny
> fetches it once a day at most, and Gentoo's default address already
> shares the work between many servers.

The package list comes over a different kind of connection (rsync), from a
different set of servers, named by country. Put your country's two-letter
code in the first line (`de` for Germany, `br` for Brazil, `jp` for
Japan), then paste the rest.

**On your Bunny Linux system, as your user:**

```sh
CC="de"
getent hosts "rsync.${CC}.gentoo.org" && echo "Gentoo has package-list servers for this country."
```

> **If you see nothing at all**
>
> There are none under that code. Stop here and keep the default, or look
> for the nearest country on <https://www.gentoo.org/support/rsync-mirrors/>.

Then make sure Portage's repository folder is there, and look inside:

```sh
doas mkdir -p /etc/portage/repos.conf
ls /etc/portage/repos.conf/
```

On a fresh Bunny Linux install the folder didn't exist yet (Portage uses
its built-in settings until there is one), so `ls` prints nothing, or only
files whose names start with `bunny-`.

> **Warning:** if `ls` shows a file called `gentoo.conf`, don't run the
> next command, which would replace it. Open yours instead
> (`doas nano /etc/portage/repos.conf/gentoo.conf`) and change its
> `sync-uri` line to `rsync://rsync.de.gentoo.org/gentoo-portage`, with
> your own two letters. The same goes if `mkdir` said `File exists`: then
> `/etc/portage/repos.conf` is one file, and the line to change is in it,
> under `[gentoo]`.

```sh
printf '[gentoo]\nsync-uri = rsync://rsync.%s.gentoo.org/gentoo-portage\n' "$CC" | doas tee /etc/portage/repos.conf/gentoo.conf
```

This writes a two-line file that changes one setting of the main Gentoo
repository: where its list is fetched from. Everything else about it
(where it's kept, how it's checked against Gentoo's signature) stays as
Portage ships it.

Check it:

```sh
portageq repos_config / | grep "sync-uri = rsync"
```

You should see `sync-uri = rsync://rsync.de.gentoo.org/gentoo-portage`,
with your two letters.

## Changing your mind

Each setting goes back to Gentoo's default by itself.

**On your Bunny Linux system, as your user:**

Source code (removes the line you added):

```sh
doas sed -i '/^GENTOO_MIRRORS=/d' /etc/portage/make.conf
```

Ready-made packages:

```sh
doas sed -i "s|^sync-uri *= *.*/releases/|sync-uri = https://distfiles.gentoo.org/releases/|" /etc/portage/binrepos.conf/*.conf
```

The package list (only if you made the file in step 5):

```sh
doas rm /etc/portage/repos.conf/gentoo.conf
```

To move to a different server, do steps 2 to 4 again with the new address.
Remove the old `GENTOO_MIRRORS` line first (the first command above), or
the file ends up with two; the last one wins, but it's confusing to read
later.

## What bunny does with these, and what this page can't do

- **bunny leaves all three alone.** `bunny switch` and `bunny update` keep
  your line in make.conf word for word (bunny only writes its own marked
  block there), and they never touch `binrepos.conf` or a `gentoo.conf`
  you wrote. `bunny plan` shows nothing new after this page. Check with:

  ```sh
  bunny plan
  ```

- **It isn't in `bunny.toml` yet**, so it doesn't come along when you
  [set up the same system on another computer](another-computer.md): do
  this page again there. (A `mirrors` setting in the config is planned.)
- **bunny doesn't measure which server is fastest.** Gentoo has a tool for
  that, [mirrorselect](https://wiki.gentoo.org/wiki/Mirrorselect). It isn't
  part of a Bunny Linux install, it rewrites make.conf itself, and this
  Guide hasn't tested it on Bunny Linux yet, so it isn't used here. A
  server in your own country is nearly always a good choice.
- **Going back with "Undo the last change" takes these lines with it** if
  the system you go back to is older than them. Do the page again.
- **Other repositories aren't affected.** GURU, hyproverlay and Bunny's
  own come from one git server each; there's no mirror to choose.
- **Flatpak apps aren't affected.** They come from Flathub, which picks a
  server for you.
- **The installer can't use your choice.** `bunny install` on the live USB
  downloads from Gentoo's own address; picking a server during the install
  isn't possible yet.

Gentoo's own pages on this: the
[Handbook's mirror step](https://wiki.gentoo.org/wiki/Handbook:AMD64/Installation/Base#Optional:_Selecting_mirrors),
[GENTOO_MIRRORS](https://wiki.gentoo.org/wiki/GENTOO_MIRRORS) and the
[ready-made packages quickstart](https://wiki.gentoo.org/wiki/Binary_package_quickstart).
