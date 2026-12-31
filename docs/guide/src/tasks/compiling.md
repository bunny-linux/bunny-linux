# How programs are built: make.conf, CPU and USE flags

*For anyone who wants to choose how programs are compiled: the CPU they're
tuned for, how many jobs at once, options for every program. Before this:
[Finding and using USE flags](use-flags.md). After this: [Build programs
for your processor](cpu-features.md), or [Check that everything is in
order](status.md).*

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
  You can add a second option, **`-l`** ("load"), like `makeopts = "-j8 -l8"`.
  It means: don't start another job while the computer is already this busy.
  It keeps the computer usable while it compiles (your browser and music
  don't stutter), at the cost of compiling a little slower. Set it to the
  same number as `-j`.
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

## What to pick for your computer

`bunny hardware` works it out for this computer and prints the line to
paste. By hand: find your **threads** (`nproc`) and **memory** (`free -g`,
the "total" under "Mem"). Then take whichever is **smaller**: the threads,
or the memory in GB divided by 2.

| Your computer | Example | `makeopts` |
|---|---|---|
| Older or small laptop | 4 threads, 8 GB | `"-j4 -l4"` |
| Typical laptop | 8 threads, 16 GB | `"-j8 -l8"` |
| Gaming laptop or desktop | 16 threads, 32 GB | `"-j16 -l16"` |
| Big desktop | 32 threads, 32 GB | `"-j16 -l16"` (memory is the limit) |
| Big desktop | 32 threads, 64 GB | `"-j32 -l32"` |

**On a low-end computer,** lean on prebuilt packages: leave `prebuilt`
alone, don't turn global USE flags on and off for fun (each change
recompiles things), and leave out `cpu_flags` (see
[Build programs for your processor](cpu-features.md)), which make more packages
compile. Firefox or LibreOffice from source can take most of a day on four
threads.

**On a high-end computer,** compiling is quick, so it's your call: compile
the things you care about with your own options (`prebuilt = false`), and
download the rest.

## Your processor's exact name instead of `-march=native`

`-march=native` asks the compiler to look at the processor at compile time.
That's usually what you want. You'd write the exact name instead when you
want the config to say which processor it's for, or when you'll build on
one computer for another one later.

To find the name the compiler uses for your processor:

```sh
gcc -march=native -Q --help=target | grep -- '-march='
```

You should see something like:

```text
  -march=                     	alderlake
```

Then write that name in this computer's host file:

```toml
[build]
cflags = "-march=alderlake -O2 -pipe"
```

Common names: `alderlake`, `raptorlake` (Intel 12th–14th gen), `znver3`
(Ryzen 5000), `znver4` (Ryzen 7000), `znver5` (Ryzen 9000), `x86-64-v3`
(any processor from the last ten years or so; slower than the exact name,
but runs almost anywhere). Gentoo's
[Safe CFLAGS](https://wiki.gentoo.org/wiki/Safe_CFLAGS) page lists them by
processor.

> **Stay with `-O2 -pipe`.** `-O3` and fancier options rarely make a
> difference you'd notice, and sometimes break programs.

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

## Optional: updates that plan a little faster

You can skip this one: the difference is small. Portage, Gentoo's package
manager, is written in Python. A Python built with **PGO** (*profile-guided
optimization*: it's built, watched while it works, then built again to suit
that work) runs a bit faster, so "Asking Portage what it needs to do…" takes
less time. Downloading and compiling don't get faster.

What to expect: on our laptop, planning an update went from 6.5 to 6.2 seconds,
about 5% less. On another computer it was 14%.

Add this at the end of `/etc/bunny/bunny.toml`:

```toml
[pkg."dev-lang/python"]
use = ["pgo"]
```

Then:

```sh
sudo bunny switch
```

The plan should list `dev-lang/python`. Gentoo has a ready-made copy with PGO,
so it's normally a download of about 10 MB. It compiles instead when you've
changed Python's other flags, when Gentoo doesn't have the ready-made copy of a
new version yet, or when you compile everything. That takes longer than an
ordinary Python, because it's built twice with a long test in between.

**Check it worked.** This should print a line ending in `pgo` for each Python
you have:

```sh
grep -H -o -w pgo /var/db/pkg/dev-lang/python-3*/USE
```

To go back, take the two lines out and switch again.

## CPU features and graphics cards

There are two more settings that depend on the hardware: which processor
instructions programs may use, and which graphics drivers to build.
`bunny hardware` looks at your computer and writes both for you. Each has
its own page:

- **Which instructions your processor has** (`cpu_flags`, build tuning):
  [Build programs for your processor](cpu-features.md).
- **Which graphics drivers to build** (`video_cards`):
  [Set up your graphics card](graphics-card.md).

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
