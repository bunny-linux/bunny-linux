# How programs are built: make.conf, CPU and USE flags

On Gentoo, and so on Bunny Linux, a lot of programs can be **compiled** on
your own computer from their source code, with the options you choose. That's
where Gentoo's speed and flexibility come from. On plain Gentoo those
options live in one file, `/etc/portage/make.conf`. On Bunny Linux they live
in your `bunny.toml`, under `[build]`, so they come with you to your next
computer and can be undone like everything else.

You don't *have* to touch any of this. A fresh install downloads Gentoo's
prebuilt packages wherever it can, which is quick and works well. This page
is for when you want to tune things.

## The settings, in plain words

```toml
[build]
makeopts = "-j8"
cflags = "-march=native -O2 -pipe"
use = ["wayland", "pipewire", "-X"]
languages = ["en-CA"]
```

- **`makeopts`: how many things compile at once.** `-j8` means eight. A
  good starting point is the number of threads your processor has (`nproc`
  prints it), but each job can use about 2 GB of memory, so on a computer
  with 16 GB, stay at `-j8` or below. Too high, and big programs run out of
  memory halfway through.
- **`cflags`: how the compiler optimises.** `-O2 -pipe` is Gentoo's safe
  default. Adding `-march=native` means "build for exactly this processor",
  which can make programs a little faster, and means they may not run on a
  different processor.
- **`use`: features, turned on or off for every program.** `wayland` turns
  on Wayland support wherever a program has it; `-X` (with the minus) turns
  off the older X11. These are global **USE flags**; there's a whole page on
  them: [Finding and using USE flags](use-flags.md).
- **`languages`: which translations to install.** Codes like `en-CA`, `fr`,
  `pt-BR`.

Change them, then `sudo bunny switch`. The plan shows each change, like
`~ compile jobs (MAKEOPTS): not set → -j8`, before anything happens.

## What gets rebuilt (and what doesn't)

This is the part that surprises people, so here it is plainly:

- **Changing `makeopts` or `cflags` rebuilds nothing.** They count for
  programs compiled from now on.
- **Changing `use` or `languages` rebuilds the programs it affects.** The
  plan tells you roughly how many and which, before you say yes:

  ```text
    ~ global USE flags (USE): not set → wayland
      About 14 installed packages will be rebuilt to match: mesa, gtk+, …
  ```

  On a fresh install this can be a lot. It's normal; let it run.

## Computer-specific settings go in the host file

`-march=native` and `-j8` depend on the computer. If you share one config
between a laptop and a desktop, put those in each computer's **host file**
(`/etc/bunny/hosts/<computer name>.toml`), and keep `use` and `languages`,
which you want the same everywhere, in `bunny.toml`:

```toml
# /etc/bunny/hosts/laptop.toml
[build]
makeopts = "-j8"
cflags = "-march=native -O2 -pipe"
```

More on host files: [Set up the same system on another computer](another-computer.md).

## "My settings don't seem to apply to everything"

Gentoo's prebuilt packages were built by Gentoo, with its default options,
so they ignore your `cflags`. That's on purpose: downloading is much faster
than compiling. If you want one program compiled with your options, say so
for that program:

```toml
[pkg."www-client/firefox"]
prebuilt = false
```

It counts the next time that program is installed or updated. (Big programs
like Firefox take a long time to compile; that's the trade.)

## CPU features and graphics cards

There's one more kind of setting that depends on the hardware: which
processor features programs may use, and which graphics drivers to build.
bunny can look at your computer and write those for you:

```sh
bunny hardware
```

That's its own page: [Graphics cards and CPU features](hardware.md).

## If you see this

> **The plan says `Prebuilt packages: OFF`**
>
> You set `features` in `[build]` without `"getbinpkg"`. bunny's list
> replaces make.conf's, so leaving it out means *everything* compiles from
> now on, which takes hours for big programs. Add `"getbinpkg"` (and
> `"binpkg-request-signature"`) back to `features`, unless compiling
> everything is what you want.

> **A big compile dies with `Killed` or `out of memory`**
>
> Too many jobs at once for your memory. Lower `makeopts` (try half) and
> switch again.

Every setting and its exact behaviour: [`[build]`](../reference/config.md#build).
