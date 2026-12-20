# Free up space

*For anyone whose disk is filling up. Before this: [Undo a change](undo.md),
which explains the generations that use the space. After this: [Check that
everything is in order](status.md).*

Every generation keeps the files that changed since, so over time they use
disk space.

## bunny tidies up after each switch

After every switch that works, bunny keeps the newest 10 generations and
removes older ones, with one line saying so:

```
  Removed 2 old generation(s), keeping the newest 10 ([generations] keep in bunny.toml changes how many).
```

It only removes old generations. The systems left behind by a rollback stay
until you run `bunny clean` yourself, since those are yours to look through.

To keep a different number, add this to `/etc/bunny/bunny.toml`:

```toml
[generations]
keep = 20
```

`keep = 0` turns the automatic tidy-up off; then only `bunny clean` removes
generations.

## When the disk is nearly full

When the disk is 90% full or has less than 5 GB free, `bunny status` and
every switch end with a warning:

```
⚠ The disk is 96% full (8.5 GB free). Old generations usually take the most
  room: `bunny clean --keep 3` removes all but the newest 3. More ways in the
  Guide: Free up space.
```

`bunny status --check` exits 1 while that warning shows.

## When the disk is full

With less than 1 GB free (on `/`, or on `/var/tmp` where Portage builds),
`bunny apply` and `bunny update` stop before they change anything:

```
✗ The disk is full: only 180 MB free on /. Nothing was changed.
  A switch that runs out of room halfway can leave programs half-installed,
  so bunny stops before it starts.
  Free some space, then run `sudo bunny switch` again:
  `sudo bunny clean --keep 3` removes all but the newest 3 generations,
  which usually frees the most. More ways in the Guide: Free up space.
```

No snapshot is taken, emerge doesn't start, and your config and
`bunny.lock` stay as they were. Free some room (below), then run the same
command again.

A change that only **takes things away** (removing packages or a
repository) still goes ahead on a full disk, since that's one way to free
it.

> **If you see this:** `The disk filled up while emerge was working.`
>
> The disk ran out of room in the middle of a switch or an update (it had
> more than 1 GB when it started, but a big package needed more). Packages
> emerge had already finished stay installed; the one it was on wasn't.
> bunny took a snapshot first, so `bunny rollback` takes you back to how
> it was. Or free some space and run the same command again: it picks up
> where it stopped.

Check how much room you have:

```sh
df -h / /var/tmp
```

## Remove them yourself

`bunny clean` removes old generations, and the systems a rollback left
behind:

```sh
bunny clean
```

```
Old generations to remove (keeping the newest 5):
  - Nov 1, 10:00 AM   bunny-20261101-100000
Old systems left behind by rollbacks:
  - @replaced-20261116-212536   (with /srv inside it)

This can't be undone: you won't be able to roll back to these anymore.
Remove them? [y/N]
```

Type **`y`** to remove them. Here **Enter means no**, because this one can't
be undone.

### Keep more or fewer

```sh
bunny clean --keep 10
bunny clean --keep 2
```

If `/boot` is its own partition, `clean` also removes the kernel copies that
only the removed generations used.

bunny always keeps:

- at least the newest one
- the generation you're currently running a copy of (after a rollback)
- the system you're running right now (even before rebooting after a rollback)
