# Your first five minutes

*For anyone with bunny on a Gentoo system they already had. Before this:
[Getting bunny](getting-bunny.md). After this: [Check that everything is in
order](../tasks/status.md), then [Install a program](../tasks/install.md).*

You already have a working Gentoo system. These steps turn it into one that
bunny manages, **without changing anything** until the last step.

## 1. Write down your current system

```sh
sudo bunny import -o /etc/bunny/bunny.toml
```

bunny looks at what's installed, which services start at boot and your USE
flags, and writes them into `/etc/bunny/bunny.toml` (creating the
`/etc/bunny` folder first, and saying so). `/etc/bunny/bunny.toml` is
where every bunny command looks by default, so you won't need to type the path.

It tells you if it found anything it couldn't bring over (they're listed at
the end of the file as comments, and keep working where they are).

## 2. Have a look

```sh
less /etc/bunny/bunny.toml
```

It's your whole system: a list of packages, a list of services, and USE
flags per package. Delete things you don't recognise later, not now.

## 3. Check it

```sh
bunny check
```

This catches mistakes in the file and tells you how to fix each one,
including package names that don't exist (with close names to pick from):

```
✗ 1 package in the config doesn't exist in your package repositories:
  • www-client/firefx: did you mean www-client/firefox, www-client/firefox-bin?
  Fix the names in your config, or find them with: bunny search <name>
```

Other mistakes say which file and line to open (`Where:`), since a config
can be two files (this one and your computer's host file, explained in
[bunny.toml, every setting](../reference/config.md)):

```
  • "" in `services` isn't a valid service name.
    Where: /etc/bunny/hosts/laptop.toml, line 20
    Fix: Use the plain service name, for example "sshd".
```

## 4. See what bunny would do

```sh
bunny plan
```

Right after `import` this should say:

```
✓ This system already matches your config. Nothing to do.
```

`plan` never changes anything. Use it whenever you're unsure.

## 5. Let bunny take over

```sh
bunny switch
```

Since your config matches the system, there's nothing to install. bunny
creates `bunny.lock` (the exact versions you have now) and from then on keeps
your packages at those versions until you choose to update.

> The first real switch also **takes over your USE flag files** in
> `/etc/portage/package.use/`: they're moved to a backup and replaced by one
> file generated from `bunny.toml`. Nothing is lost, since the flags were
> imported in step 1. Lines bunny can't manage yet are kept word for word.
> Details: [What bunny changes on your system](../reference/what-bunny-changes.md).

## Done

Check on things any time with:

```sh
bunny status
```

```
✓ Config        the system matches your config
✓ Versions      all 812 packages match bunny.lock
· Last change   a switch, Nov 17, 9:15 AM (3 hours ago)
✓ Undo          1 generation saved, newest Nov 17, 9:15 AM
                `bunny rollback list` shows them.
✓ Updates       package list from 2 days ago

Everything is in order.
```

Anything marked ⚠ or ✗ has a line underneath saying what to do.

From now on:

- [Install a program](../tasks/install.md) with `bunny add`
- [Update](../tasks/update.md) with `bunny update`
- [Undo](../tasks/undo.md) with `bunny rollback`
