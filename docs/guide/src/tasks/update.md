# Update your system

```sh
bunny update
```

This is the **only** command that moves your packages to newer versions.
Everything else (`switch`, `add`, `remove`) keeps installed packages at the
versions in `bunny.lock`.

`bunny update`:

1. syncs the Gentoo package tree (downloads the latest list of packages)
2. saves a snapshot of your system
3. updates Portage on its own first, when a new version of it is available
   (see below)
4. updates everything else
5. writes the new versions to `bunny.lock`, and shows what changed:

```
✓ Updated.
  The system before this update is saved in /.snapshots/bunny-20261117-091500.
  Updated /etc/bunny/bunny.lock:
    ~ www-client/firefox: 133.0 → 134.0
    ~ gentoo package tree: Mon, 16 Nov 2026 00:45:00 +0000 → Tue, 17 Nov 2026 06:45:00 +0000
```

## When Portage itself has an update

Portage is the tool that installs Gentoo's packages. When a new version of
it comes out, Gentoo asks you to update it on its own before anything else,
because the new version can fix problems that would break the rest of the
update. On plain Gentoo you'd see "An update to Portage is available" and
run `emerge --oneshot sys-apps/portage` yourself.

`bunny update` does that step for you. After the sync, it checks, and if
there's a new Portage it says so and updates it first:

```
Portage itself has an update (3.0.70 → 3.0.72). Gentoo recommends updating it
on its own first, so bunny does that now, then works out the rest of
the update with the new version.
  ✓ Portage is now 3.0.72.
```

Then the rest of the update is planned by the new Portage and goes on as
usual. If updating Portage fails, bunny stops there, before anything else is
updated, and explains what went wrong. `switch`, `add` and `remove` don't do
this step; they don't sync the package tree, so Portage doesn't change
under them.

## How long it takes

Most packages come prebuilt from Gentoo, so an update is usually a few
minutes. Packages you've given custom USE flags have to be compiled, and big
ones (browsers, compilers) can take a while.

## When a package has a new version of a config file

Sometimes an update brings a new version of a file in `/etc`. bunny sorts
them out at the end, so you don't need Gentoo's `dispatch-conf`:

- **Files bunny writes into** (like `/etc/default/grub` or `doas.conf`):
  bunny keeps its own, since its lines are in it, and says so.
- **Files you never changed:** bunny takes the new version and says so.
- **Files you changed:** bunny asks about each one:

  ```text
  1 config file you changed has a new version from its package:

    /etc/ssh/sshd_config
    [k] keep yours (the new one is dropped), [u] use the new one (yours goes to the backup folder), [s] show both:
  ```

  `s` shows the two side by side (yours marked `-`, the new one `+`) and
  asks again.

A replaced file goes to the backup folder first, and undoing the update puts
everything back. With `--yes` (or not in a terminal), bunny only lists the
files; run `doas bunny switch` later to go through them.

## Didn't like the update?

It's one command to go back to the system from before it: see
[Undo a change](undo.md).

## How often?

Once a week is a good rhythm. Security fixes arrive through updates, so
don't leave it for months.
