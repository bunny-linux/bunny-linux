# Graphics drivers and processor updates, in detail

*For anyone who has set up their graphics card and wants the detail: two
cards in one laptop, NVIDIA's driver, video decoding, and the processor's
own updates. Before this: [Set up your graphics card](graphics-card.md).
After this: [Sound](sound.md), or [Check that everything is in
order](status.md).*

Gentoo builds graphics drivers for the cards you say you have (Gentoo calls
them `VIDEO_CARDS`: `intel`, `nvidia`, `amdgpu`, `radeonsi`…). You say it
with `video_cards` in a `[hardware]` section. It differs from one computer
to the next, so put it in **this computer's host file**,
`/etc/bunny/hosts/<this computer's name>.toml` (the one `bunny install`
wrote; see [Host files](../reference/config.md#host-files)). A shared
`bunny.toml` can have one too; the host file's wins.

[Set up your graphics card](graphics-card.md) has one short recipe per kind
of card; this page is the detail underneath. The processor's instructions
(`cpu_flags`, in the same `[hardware]` section) are build tuning, not a
driver: they have their own page,
[Build programs for your processor](cpu-features.md).

## 1. Ask bunny what this computer has

```sh
bunny hardware
```

It changes nothing. It looks at the graphics chips (with `lspci`, or
`/sys/class/drm` when lspci isn't installed) and the processor, and prints a
block to paste. On a laptop with Intel and
NVIDIA graphics it looks like this:

```
Graphics found on this computer:
  · Intel: VGA compatible controller [0300]: Intel Corporation … [8086:7d67]
  · NVIDIA: VGA compatible controller [0300]: NVIDIA Corporation … [10de:2c59]

Ready to paste into this computer's host file, /etc/bunny/hosts/laptop.toml:

[hardware]
video_cards = ["intel", "nvidia"]
cpu_flags = ["aes", "avx", "avx2", "f16c", "fma3", "mmx", "mmxext", "pclmul", "popcnt", "rdrand", "sha", "sse", "sse2", "sse3", "sse4_1", "sse4_2", "ssse3"]

[build]   # if the file has a [build] already, put this line under it
makeopts = "-j8 -l8"   # 16 threads, 16 GB: about 2 GB per compile job
```

Only `video_cards` is about drivers. The other two lines are build tuning:
`cpu_flags` (which instructions the processor has) is
[Build programs for your processor](cpu-features.md), and the `[build]`
part (how many programs compile at once) is
[How programs are built](compiling.md). Paste them too if you want them, or
leave them out: the drivers work the same either way. (If it says
`cpuid2cpuflags isn't installed`, that only affects `cpu_flags`.)

**On the live USB** (before installing), `bunny hardware` says to paste into
*the config you'll install from*, the file `bunny install --new-config`
made, instead of a host file, and ends with the install's dry run
(`bunny install --dry-run --config <that file>`).

## 2. Paste it into the host file

```sh
doas nano /etc/bunny/hosts/$(hostname).toml
```

(`$(hostname)` fills in your computer's name, the one `bunny hardware`
prints. Use `sudo` instead of `doas` if that's what your system uses.)

**Two graphics chips?** Keep both. On a laptop the built-in one (Intel or
AMD) drives the screen and saves power; the NVIDIA one is used for games and
heavy work.

**Graphics cards can mean compiling.** The packages that use them (Mesa,
mostly) may no longer match Gentoo's prebuilt packages, and are compiled on
your computer instead of downloaded.

## 3. Check and switch

```sh
bunny plan
```

It lists the change, like:

```
Graphics cards and CPU features ([hardware]):
  ~ graphics cards (VIDEO_CARDS): not set (Gentoo's defaults) → intel nvidia
```

Then:

```sh
bunny switch
```

`bunny status` counts it among the changes not applied yet until you do.
After the switch, **restart once** so the new driver is the one in use.
Then check it worked: `bunny status` should end with `Everything is in
order.`, and [Set up your graphics card](graphics-card.md#check-it-works)
shows how to see which driver is in use.

## Example: an NVIDIA laptop

For NVIDIA's own driver, add `x11-drivers/nvidia-drivers` to the host file
too. A whole host file for an Intel laptop with an NVIDIA card:

```toml
packages = [
    # …what bunny install put here (the kernel, firmware, GRUB) stays…
    "x11-drivers/nvidia-drivers",
]

[pkg."x11-drivers/nvidia-drivers"]
use = ["kernel-open"]

[hardware]
video_cards = ["intel", "nvidia"]
```

- **`kernel-open`** builds NVIDIA's open-source kernel module. At the time of
  writing (November 2026), Gentoo's description of the flag on
  [packages.gentoo.org](https://packages.gentoo.org/useflags/kernel-open)
  says it's for Turing (RTX 20-series) and newer cards, that RTX 50-series
  (Blackwell) and newer **need** it, and that drivers from version 595 use
  it whether the flag is on or not. Older cards (GTX 10-series and before)
  leave it out.
- **`dist-kernel`** (bunny adds it for you) rebuilds the driver whenever
  Gentoo's ready-made kernel (the one Bunny Linux installs) is updated.
  Without it, a kernel update can leave you with no NVIDIA driver after the
  next restart. The plan shows it as "(dist-kernel: rebuilt with each kernel
  update)". bunny does the same for other drivers that live outside the
  kernel (ZFS, VirtualBox's modules, Broadcom Wi-Fi). To turn it off, put
  `"-dist-kernel"` in the package's `use`.

Check the current flags on the package's page,
<https://packages.gentoo.org/packages/x11-drivers/nvidia-drivers>, before you
switch. Gentoo's NVIDIA guide,
<https://wiki.gentoo.org/wiki/NVIDIA/nvidia-drivers>, covers the rest,
including kernel options such as `nvidia_drm.modeset=1`. Put those in
bunny.toml rather than in `/etc/default/grub`:

```toml
[boot]
kernel_options = ["nvidia_drm.modeset=1"]
```

They take effect at the next restart. See [`[boot]`](../reference/config.md#boot).

## Video decoding

With `video_cards` set, bunny also sets up video decoding on the graphics
card (VA-API), so videos (Firefox, mpv, the desktop's video wallpaper) play
on the card instead of the processor. The plan marks these
"(from [hardware]: video decoding)". After the switch, check it works:

```sh
vainfo
```

It lists the video formats the card decodes (`VAProfileH264…`,
`VAProfileHEVC…`). If it says it can't find a driver, restart once.

**Two cards (an Intel laptop with NVIDIA):** apps use the Intel card's
driver, the one drawing the screen. That's usually what you want.

**NVIDIA only:** its driver is still a testing version in Gentoo, so add it
yourself:

```toml
packages = ["media-libs/nvidia-vaapi-driver"]

[pkg."media-libs/nvidia-vaapi-driver"]
keywords = ["~amd64"]
```

and set `LIBVA_DRIVER_NAME=nvidia` in your environment.

**Don't want it:** `video_decoding = false` under `[hardware]`.

## Your processor's updates (microcode)

On an Intel computer, bunny keeps the processor's own updates (microcode)
current. Nothing to set up: check it's working, as your user:

```sh
doas dmesg | grep microcode
```

You should see two lines:

```
microcode: Current revision: 0x00000122
microcode: Updated early from: 0x0000011b
```

"Updated early from" means Linux loaded a newer microcode than the one the
computer started with. Only "Current revision"? Run `doas bunny switch`
and restart.

**What microcode is.** A processor runs small programs of its own, from
Intel, that fix its mistakes: crashes, wrong results, security holes. The
computer's firmware (BIOS) loads the version it shipped with, often months
old. Linux can load a newer one at the very start, but only from the
**startup image** (the small file the kernel starts from, before your disk
is even unlocked), and only if the image was built after the microcode was
installed.

**What bunny does.** On an Intel computer (not a virtual machine, where the
host does this), bunny installs Intel's package,
`sys-firmware/intel-microcode`. The plan marks it "(from [hardware]: the
processor's own updates)". `bunny install` puts it in before the kernel, so
the first startup image has it. Whenever the package is newer than a
kernel's startup image (it was installed or updated after the image was
built), the switch rebuilds the image, and the plan lists it:

```
Startup image, rebuilt so the processor's newest microcode loads at start:
  ~ kernel 6.18.9-gentoo-dist
```

The old image goes to the backup folder first. The new microcode loads from
the next start.

**Why it matters.** Without it, a laptop with a new Intel processor (Core
Ultra 200, "Arrow Lake") crashed with "KERNEL PANIC! … Timeout: Not all
CPUs entered broadcast exception handler" when the charger was pulled; with
Intel's newest microcode loaded, it didn't. See
[When something goes wrong](when-things-go-wrong.md#kernel-panic--not-all-cpus-entered-broadcast-exception-handler).

**AMD.** AMD's microcode is in `sys-kernel/linux-firmware`, which bunny
installs unless you chose free software only. Check it the same way
(`doas dmesg | grep microcode`).

**What it can't do.**

- **Free software only** (`licenses = ["@FREE"]`): Intel's licence lets
  anyone share the microcode but not see its source, so it isn't installed.
  Allow it for this one package with `"intel-ucode"` in `licenses`, and add
  `"sys-firmware/intel-microcode"` to `packages`.
- **Startup images bunny doesn't build.** bunny rebuilds images with dracut,
  Bunny Linux's own. With another tool (ugrd, a kernel you build yourself),
  rebuild yours after the microcode updates, or the processor keeps the old
  one.
- **The firmware's own updates.** Some fixes only come in a BIOS update from
  the laptop's maker; bunny doesn't update the BIOS. `doas dmesg | grep
  microcode` only shows what Linux loaded.

**Don't want it:** `microcode = false` under `[hardware]`.

## Already set up the Gentoo way?

If you followed Gentoo's guides, you may have a line like this in
`/etc/portage/package.use/`:

```
*/* VIDEO_CARDS: -* nvidia
```

`bunny import` turns them into a `[hardware]` section. Settings in
`/etc/portage/make.conf` (`VIDEO_CARDS="…"`) are suggested as comments
instead: bunny leaves those lines in make.conf alone.

On a switch with `[hardware]`, bunny writes the lines itself (in its own
file, `zz-bunny`) and your old file is moved to the backup. A line that sets
something `[hardware]` doesn't (say `[hardware]` has only `video_cards`, and
you have a CPU features line) is kept word for word in `00-bunny-kept`. The
CPU features line works the same way: see
[Build programs for your processor](cpu-features.md#already-set-up-the-gentoo-way).

## What bunny writes

In `/etc/portage/package.use/zz-bunny`:

```
*/* VIDEO_CARDS: -* intel nvidia
```

`video_cards` is the whole list (`-*` turns off Gentoo's defaults first, as
Gentoo's NVIDIA guide does). The exact rules are in
[`[hardware]`](../reference/config.md#hardware).

## What it can't do

- **Pick the driver for you.** `bunny hardware` suggests `video_cards`; you
  paste it. Choosing a whole desktop with its drivers in one line is
  planned.
- **NVIDIA's video decoding driver** is a testing version in Gentoo, so
  bunny doesn't add it by itself (see [Video decoding](#video-decoding)).
- **Startup images bunny doesn't build** and **the BIOS's own updates**: see
  the microcode section's limits above.

*Last checked with bunny 0.2.0.*
