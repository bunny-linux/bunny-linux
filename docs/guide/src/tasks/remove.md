# Remove a program

*For anyone who wants a program gone. Before this: [Install a
program](install.md). After this: [Free up space](free-space.md), if you
want the disk space back now rather than later.*

```sh
bunny remove mpv
```

The short name works if it's in your `bunny.toml`; so does the full name
(`media-video/mpv`).

bunny removes it from `bunny.toml`, shows what will change and asks. Then it
lists everything that will be removed: the program **and anything it needed
that nothing else uses**:

```
These packages aren't needed anymore (nothing you asked for uses them):
  - media-libs/libass  0.17.3  (only media-video/mpv used it)
  - media-video/mpv    0.40.0
Remove them? [Y/n]
```

When a package goes only because another one in the list goes, bunny says
which. Exactly the packages listed are removed, nothing else.

That second question appears whenever the list has **more** than the plan
showed (here, libass, which the plan didn't know about), and always with
`--yes`, because removing packages is the one thing you want to see first.

When the list is exactly what the plan showed, you've already said yes to
it, so bunny doesn't ask again. Removing a program nothing else came with
asks once:

```
These packages aren't needed anymore (nothing you asked for uses them):
  - app-text/tree  2.2.1
  These are the packages the plan showed, so removing them now.
  ✓ Removed 1 package.
```

Like every change, removal saves a snapshot first, so it can be undone with
[`bunny rollback`](undo.md).

## Removing several

```sh
bunny remove mpv yt-dlp
```

## "It isn't in your config"

```
"vlc" isn't in /etc/bunny/bunny.toml, so there's nothing to remove.
```

bunny only removes what's in your config. If something is installed but not
in `bunny.toml`, it's a dependency of something else, or it was installed
outside bunny. `bunny plan` shows anything installed that isn't in your
config, under "Packages not in your config", with the lines to add to
`bunny.toml` if you want to keep it.

*Last checked with bunny 0.3.0.*
