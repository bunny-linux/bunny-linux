# Getting bunny

*For anyone adding bunny to a Gentoo system they already have (to install
Bunny Linux from scratch, go to [Install Bunny Linux](installing.md)
instead). Before this: [The big idea](the-big-idea.md). After this: [What to do
first](after-installing.md#on-a-gentoo-you-already-had-hand-your-system-to-bunny).*

## What you need

- **Gentoo with OpenRC.**
- **Root (`/`) on btrfs**, with a `/.snapshots` folder that's its own btrfs
  subvolume. That's what lets bunny undo changes. Without it bunny still
  works, but switches can't be rolled back (it warns you each time). The
  recommended layout is in [The disk layout](../reference/disk-layout.md).
- **sudo** or **doas** set up for your user. bunny asks for your password
  through whichever one you have when it needs to change the system. If no
  password is given (a wrong one, or Ctrl+C at the question), bunny says nothing was changed; run the
  command again. (bunny can also manage this for you: see [`[security]`](../reference/config.md#security).)

> **Try it in a virtual machine first.** The repository has a script that
> sets one up with the right layout. See
> [Testing Bunny Linux in a virtual machine](../reference/testing-in-a-vm.md).

> **The project moved.** On GitHub, Bunny Linux is now
> [bunny-linux/bunny-linux](https://github.com/bunny-linux/bunny-linux) (it
> was bunnyos-dev/bunnyos). Old GitHub links, including the overlay's git
> address, redirect to the new place. This Guide moved too, to
> <https://bunnylinux.org/guide/> (December 19, 2026). Its
> `bunny-linux.github.io` address forwards there; the one before that
> (under bunnyos-dev) doesn't, so update your bookmark. If you added the overlay with the old
> address, the next `bunny switch` updates it for you (the plan shows it
> first).

## Add the Bunny Linux overlay

An overlay is an extra package repository that sits next to Gentoo's own.
Bunny Linux's is called `bunny`. It's downloaded with git, so install that
first:

```sh
sudo emerge --ask dev-vcs/git
```

Then tell Portage where the overlay is. That's one small file in
`/etc/portage/repos.conf/` (this is all `eselect repository` would do, so you
don't need it):

```sh
sudo mkdir -p /etc/portage/repos.conf
printf '[bunny]\nlocation = /var/db/repos/bunny\nsync-type = git\nsync-uri = https://github.com/bunny-linux/bunny-overlay.git\nauto-sync = yes\n' | sudo tee /etc/portage/repos.conf/bunny.conf
sudo emaint sync -r bunny
```

The last command downloads it; it ends with `=== Sync completed for bunny`.
Once bunny is installed, it manages repositories itself, so you won't need to
write these files again.

## Install bunny

```sh
sudo emerge --ask app-admin/bunny-bin
```

That's the latest release, already built, so it installs in seconds. Check
it works:

```sh
bunny --version
```

## Update bunny itself

bunny updates with the rest of your system. `bunny update` syncs every
repository, the overlay included, and installs the newest release. It syncs
at most once a day; to get a release that came out since, run
`bunny update --sync`.

**On a preview install** (from a preview USB), bunny is built from its
newest code, not a release, and `bunny update` keeps that up to date too.
Before it asks, it says where yours stands:

```
bunny itself is a preview build (made from its newest code, not a release).
Newer code is out (yours: 1a2b3c4, newest: 9f8e7d6), so bunny is rebuilt too,
after everything else: a few minutes of compiling.
```

and ends with `✓ bunny itself: rebuilt from the newest code (1a2b3c4 →
9f8e7d6).` When yours is already the newest, it says so and leaves it. The
rebuild happens inside the update's snapshot, so `bunny rollback` undoes it
with the rest.

Why it needs saying: this bunny has no version number (its package is
`app-admin/bunny-9999`), so to Portage nothing ever looks newer. bunny asks
the repository itself which commit is newest (`git ls-remote`, which only
reads) and compares it with the one yours was built from.

What it can't do: without a network (or without git) it can't ask, says
so, and leaves bunny as it is. If the rebuild fails, the bunny you have
stays and keeps working; the rest of the update is still done. To rebuild by
hand:

```sh
doas emerge --oneshot =app-admin/bunny-9999
```

> **If you see this:** `⚠ bunny  not a package, so it doesn't get updates`
> in `bunny status`. Bunny Linux 0.1 alpha's installer copied bunny to
> `/usr/local/bin` instead of installing its package, so updates never
> reach it. Install the package:
>
> ```sh
> sudo bunny add app-admin/bunny-bin
> ```
>
> The switch shows "bunny itself: - /usr/local/bin/bunny" in its plan and
> removes the old copy (keeping a backup) once the package's bunny is in
> place. `bunny --version` then shows the newest release.

## Coming from Bunny Linux 0.1

*Only for a system installed from the 0.1 alpha USB. Everyone else:
`bunny update` is enough.*

The 0.1 installer copied bunny to `/usr/local/bin` instead of installing its
package, so updates never reach it. You put the new bunny there once, by
hand; after that, `bunny update` keeps it up to date.

**On your 0.1 system, as your user:**

```sh
curl -LO https://github.com/bunny-linux/bunny-linux/releases/latest/download/bunny-x86_64-linux
curl -LO https://github.com/bunny-linux/bunny-linux/releases/latest/download/bunny-x86_64-linux.sha256
sha256sum -c bunny-x86_64-linux.sha256
```

The last line should say `bunny-x86_64-linux: OK`. If it says `FAILED`,
download both files again.

```sh
sudo install -m 755 bunny-x86_64-linux /usr/local/bin/bunny
bunny --version
```

You should see `bunny 0.3.0` or newer. Now let it bring your system up to
date with your config. It shows the plan and asks first:

```sh
bunny switch
```

Last, install bunny's package, so from now on it updates by itself:

```sh
bunny add app-admin/bunny-bin
```

The plan says `bunny itself: - /usr/local/bin/bunny`: that's the copy you
just put there, no longer needed.

**Check it worked:** `bunny status` has no "not a package" line, and
`bunny --version` still says 0.3.0 or newer.

## Other ways to get bunny

**The same release, compiled on your computer** (needs Rust, which Portage
installs; a minute or two to build):

```sh
sudo emerge --ask app-admin/bunny
```

It builds from the release's source tarball, which has the Rust crates bunny
needs inside it, so nothing else is downloaded while it builds. Like the
ready-made one, `bunny update` updates it.

**The newest code, not yet released** (builds from git, needs Rust; for
testing what's coming):

```sh
echo "app-admin/bunny **" | sudo tee /etc/portage/package.accept_keywords/bunny
sudo emerge --ask app-admin/bunny
```

`app-admin/bunny` and `app-admin/bunny-bin` can't be installed together;
emerge swaps one for the other. To switch for good, put the one you want in
`packages` in `bunny.toml` instead of the other.

**Without the overlay**, download the release yourself:

```sh
curl -LO https://github.com/bunny-linux/bunny-linux/releases/latest/download/bunny-x86_64-linux
curl -LO https://github.com/bunny-linux/bunny-linux/releases/latest/download/bunny-x86_64-linux.sha256
sha256sum -c bunny-x86_64-linux.sha256
gh attestation verify bunny-x86_64-linux --repo bunny-linux/bunny-linux
sudo install -m 755 bunny-x86_64-linux /usr/local/bin/bunny
```

The `gh attestation verify` line checks the file's **signature**: that it was
built by Bunny Linux's own release workflow, not only that it downloaded
whole. It should print `✓ Verification succeeded!`; if it doesn't, don't
install it. It needs GitHub's `gh` tool (`dev-util/github-cli`), and works for
releases from 0.2 on. [Make the install USB drive](making-the-usb.md#3-check-it-really-comes-from-bunny-linux-recommended)
explains it in more detail.

Next: [What to do first](after-installing.md#on-a-gentoo-you-already-had-hand-your-system-to-bunny),
starting with handing your system to bunny (about five minutes).
