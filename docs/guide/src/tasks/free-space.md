# Free up space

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
