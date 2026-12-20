# Build programs for your processor (CPU features)

*For anyone who wants programs built to use everything their processor
can do, and knows that means compiling more. Before this: [How programs are
built](compiling.md). After this: [Check that everything is in
order](status.md).*

This page tells Gentoo which instructions your processor has (Gentoo calls
them `CPU_FLAGS_X86`: `aes`, `avx2`, `sha`…), so video codecs, encryption
and compression libraries can use them. It's build tuning, not a driver:
**skipping this page costs nothing but a little speed** in those libraries,
and keeps more packages downloading ready-made instead of compiling.

In short, as your user on your computer:

```sh
bunny hardware
```

```sh
doas nano /etc/bunny/hosts/$(hostname).toml
```

(paste the `cpu_flags = [...]` line under `[hardware]`, save with Ctrl+O,
Enter, close with Ctrl+X)

```sh
bunny plan
```

```sh
bunny switch
```

Use `sudo` instead of `doas` if that's what your system uses. The rest of
the page is each step in detail, and what it costs.

> **Warning:** CPU features make packages that use them **compile on your
> computer** instead of downloading Gentoo's prebuilt ones, because the
> prebuilt ones are built for every processor. On a fast computer that's
> minutes; on a small laptop, a big program like FFmpeg or a browser can
> take an hour or more. If you'd rather keep downloading, leave this page
> out.

## 1. Ask bunny what your processor has

On your computer, as your user:

```sh
bunny hardware
```

It changes nothing. It asks the processor which instructions it has (with
`cpuid2cpuflags`) and prints a block to paste. You should see something
like:

```
Ready to paste into this computer's host file, /etc/bunny/hosts/laptop.toml:

[hardware]
video_cards = ["intel", "nvidia"]
cpu_flags = ["aes", "avx", "avx2", "f16c", "fma3", "mmx", "mmxext", "pclmul", "popcnt", "rdrand", "sha", "sse", "sse2", "sse3", "sse4_1", "sse4_2", "ssse3"]

[build]   # if the file has a [build] already, put this line under it
makeopts = "-j8 -l8"   # 16 threads, 16 GB: about 2 GB per compile job
```

The block has three settings; only `cpu_flags` belongs to this page:

- **`cpu_flags`**: this page.
- **`video_cards`**: which graphics drivers to build. That's
  [Set up your graphics card](graphics-card.md).
- **`makeopts`**: how many compile jobs run at once. That's
  [How programs are built](compiling.md#what-to-pick-for-your-computer).

> **If you see this:** `CPU features: cpuid2cpuflags isn't installed, so
> they can't be read.`
>
> Install the small tool that reads them, then ask again:
>
> ```sh
> bunny add app-portage/cpuid2cpuflags
> ```
>
> ```sh
> bunny hardware
> ```

**On the live USB** (before installing), the USB has `cpuid2cpuflags`, and
`bunny hardware` says to paste into the config you'll install from instead
of a host file. The rest is the same.

## 2. Paste it into this computer's host file

CPU features belong to one computer, so they go in **this computer's host
file**, `/etc/bunny/hosts/<this computer's name>.toml`, not in the shared
`bunny.toml` (see [Host files](../reference/config.md#host-files)). The
command below opens it; `$(hostname)` fills in your computer's name for you:

```sh
doas nano /etc/bunny/hosts/$(hostname).toml
```

If the file already has a `[hardware]` section (from
[Set up your graphics card](graphics-card.md)), add the `cpu_flags` line
under it. If not, add both lines at the end:

```toml
[hardware]
cpu_flags = ["aes", "avx", "avx2"]   # paste your full list from bunny hardware
```

Paste **your** list, the one `bunny hardware` printed: the three flags
above are only an example, and a flag your processor doesn't have makes
programs crash with "Illegal instruction". Save (Ctrl+O, Enter) and close
(Ctrl+X).

**Why the host file:** if you copy your config to another computer (see
[Set up the same system on another computer](another-computer.md)), its
processor may lack some of these instructions. In the host file, each
computer keeps its own list. A shared `bunny.toml` can have a
`[hardware]` too, but the host file's wins.

## 3. See the change, then switch

```sh
bunny plan
```

The plan lists it, like:

```
Graphics cards and CPU features ([hardware]):
  ~ CPU features (CPU_FLAGS_X86): not set (Gentoo's defaults) → Gentoo's defaults + aes avx avx2
```

and a number of packages to rebuild: the ones that use any of these
flags. Then:

```sh
bunny switch
```

It asks first. Until you switch, `bunny status` counts the change among the
ones not applied yet.

## Check it worked

```sh
grep CPU_FLAGS_X86 /etc/portage/package.use/zz-bunny
```

You should see your list, in Gentoo's words:

```
*/* CPU_FLAGS_X86: aes avx avx2
```

Then:

```sh
bunny status
```

A good result ends with `Everything is in order.`, with
`✓ Config  the system matches your config`.

## What bunny writes, and why

`cpu_flags` **adds to** Gentoo's defaults, the way `cpuid2cpuflags` output
is meant to be used. bunny writes one line in its own file,
`/etc/portage/package.use/zz-bunny`:

```
*/* CPU_FLAGS_X86: aes avx avx2
```

`cpu_flags = []` writes nothing. Leaving `cpu_flags` out means bunny doesn't
manage it at all. The exact rules are in
[`[hardware]`](../reference/config.md#hardware).

## Already set up the Gentoo way?

If you followed Gentoo's guides, you may have a line like this in
`/etc/portage/package.use/`:

```
*/* CPU_FLAGS_X86: aes avx avx2 …
```

`bunny import` turns it into `cpu_flags` under `[hardware]`. A setting in
`/etc/portage/make.conf` (`CPU_FLAGS_X86="…"`) is suggested as a comment
instead: bunny leaves the lines in make.conf alone.

On a switch with `cpu_flags`, bunny writes the line itself (in `zz-bunny`)
and your old file is moved to the backup. A line `[hardware]` doesn't set
(say `[hardware]` has only `cpu_flags`, and you have a `VIDEO_CARDS` line) is
kept word for word in `00-bunny-kept`.

## What it can't do

- **Only x86 processors** (Intel and AMD): `cpu_flags` is Gentoo's
  `CPU_FLAGS_X86`. ARM computers have other names for these, which bunny
  doesn't handle yet.
- **It doesn't tune the compiler** (`-march=native` and friends); that's
  `[build]`, on [How programs are built](compiling.md#your-processors-exact-name-instead-of--marchnative).
- **It doesn't change Gentoo's prebuilt packages.** A package that uses
  none of these flags keeps downloading; one that uses any of them
  compiles. To see which would rebuild before you commit, read the plan
  (step 3), which changes nothing.
- **Changing processors** (moving a disk to a new computer): run
  `bunny hardware` again and replace the list, or programs may crash with
  "Illegal instruction".

*Last checked with bunny 0.2.0.*
