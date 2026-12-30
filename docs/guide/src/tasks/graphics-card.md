# Set up your graphics card

*For anyone with Bunny Linux installed who wants desktops, games and video
to use the graphics card. Before this: [What to do
first](../start/after-installing.md). After this: a desktop: [KDE
Plasma](../desktops/plasma.md), [Hyprland](../desktops/hyprland.md),
[Mango](../desktops/mango.md) or [Sway](../desktops/sway.md).*

A fresh Bunny Linux install shows a picture on almost any computer, using
whatever the kernel has built in. To get smooth desktops, games and video
that plays on the graphics card instead of the processor, you tell bunny
which card you have. This page has one recipe per kind of card. Find yours
and follow only that one.

**Not sure what you have?** Ask bunny. It only looks; nothing changes:

```sh
bunny hardware
```

You should see something like:

```text
Graphics found on this computer:
  · Intel: VGA compatible controller [0300]: Intel Corporation … [8086:7d67]
  · NVIDIA: VGA compatible controller [0300]: NVIDIA Corporation … [10de:2c59]
```

followed by a `[hardware]` block, ready to paste. Keep that window open;
the recipes use it.

> **Where the settings go.** Graphics settings belong to *this* computer,
> not every computer that shares your config, so they go in its **host
> file**: `/etc/bunny/hosts/<computer name>.toml` (`bunny hardware` prints
> the exact path). More on host files:
> [Set up the same system on another computer](another-computer.md).

## Intel (most laptops)

Open the host file (use the path `bunny hardware` printed):

```sh
sudo nano /etc/bunny/hosts/laptop.toml
```

Paste the `[hardware]` block at the end. For Intel alone it starts:

```toml
[hardware]
video_cards = ["intel"]
```

Save, close, and switch:

```sh
sudo bunny switch
```

The plan shows `graphics cards (VIDEO_CARDS): … → intel`, and some
packages marked "(from [hardware]: video decoding)": that's bunny adding
Intel's video decoder so videos play on the graphics chip. Press Enter.
Mesa (the graphics library) may be rebuilt; that's normal.

**Check it worked:** see [Check it works](#check-it-works) below.

## AMD

The same as Intel, with AMD's names:

```toml
[hardware]
video_cards = ["amdgpu", "radeonsi"]
```

**Why two names?** They're two halves of the same driver, not "integrated"
and "dedicated":

- **`amdgpu`** is the part in the kernel that talks to the hardware.
- **`radeonsi`** is the part in Mesa that draws 3D (OpenGL) for programs.

Every AMD graphics chip from about 2012 on needs both, whether it's built
into a Ryzen processor (the graphics in most AMD laptops and many
desktops) or a separate Radeon card. So it's the same two names either way.

- **A Ryzen laptop with only its built-in graphics:** `["amdgpu", "radeonsi"]`.
- **A desktop with a Radeon card:** the same.
- **A Ryzen processor with built-in graphics *and* a Radeon card:** still the
  same two names, once. They cover both chips.
- **AMD built-in graphics with an NVIDIA card:** `["amdgpu", "radeonsi", "nvidia"]`,
  then follow the NVIDIA recipe below for the NVIDIA part.

(Much older Radeon cards, from before 2012, use other drivers. Bunny Linux
doesn't cover those.)

Switch, and check. On Gentoo's ready-made kernel (the one Bunny installs)
there's nothing else to do: AMD's driver is part of the kernel, and its
firmware comes with `linux-firmware`, which a Bunny install already has.

> **Laptop with AMD and another AMD or NVIDIA card?** Keep both names that
> `bunny hardware` prints. To run one program on the bigger card, start it
> with `DRI_PRIME=1 program-name`.

## NVIDIA

**For a GTX 16 or RTX 20 series card, or anything newer.** Anything before
those (GTX 10 series, GTX 900, GTX 750…) → [An older NVIDIA
card](#an-older-nvidia-card) first. `bunny hardware` tells you if yours is one.

NVIDIA takes a few more lines, because its driver isn't part of the
kernel. You need two things: the driver package, and the card in
`[hardware]`.

Open the host file and add:

```toml
packages = [
    # …keep what's already here (the kernel, firmware, GRUB)…
    "x11-drivers/nvidia-drivers",
]

[hardware]
video_cards = ["intel", "nvidia"]   # paste what bunny hardware printed
```

Two flags you may read about elsewhere, and why they aren't here:

- **`kernel-open`** (NVIDIA's open-source kernel module): there's nothing to
  choose any more. From version 595 on, the driver always uses it, and
  Gentoo took the flag out of those versions. If it's still in your config
  from before, it does nothing: take it out.
- **`dist-kernel`** (rebuild the driver every time the kernel updates):
  bunny adds it by itself with the kernel Bunny installs. Without it, a
  kernel update could leave you with no NVIDIA driver after the next
  restart: a black screen or no desktop.

NVIDIA's driver also has its own licence, which Bunny's default settings
don't accept on their own. If the plan stops and says the licence isn't
accepted, add this too and switch again:

```toml
[pkg."x11-drivers/nvidia-drivers"]
license = ["NVIDIA-r2"]
```

Then:

```sh
sudo bunny switch
```

The driver compiles a small kernel module, so this takes a few minutes.
**Restart** when it's done. NVIDIA's driver only fully loads after a
restart, and after every update of the driver too.

> **A laptop with Intel and NVIDIA** keeps both in `video_cards`. The Intel
> chip draws the screen and saves battery; the NVIDIA card is there for
> games and heavy work.

## An older NVIDIA card

> **Not tested on a real card with Bunny Linux yet.** It follows NVIDIA's
> list of supported cards and Gentoo's packages; try it and tell us how it
> went.

NVIDIA's newer drivers stopped working with older cards. Which one is yours?

| Your card | What works |
|---|---|
| GTX 16 series, RTX 20 series and newer | The newest driver: the [NVIDIA](#nvidia) recipe above, nothing else |
| GTX 750, GTX 900 series, GTX 10 series, TITAN V | Version **580**, the last one that knows these cards: the steps below |
| Most GTX 700 and older | None of the drivers Gentoo still offers: see [below](#too-old-for-580) |

NVIDIA used some names for two kinds of card (a few 800M and 900M
laptop chips are really older ones), so trust what `bunny hardware` says
over the name.

### Stay on version 580

Gentoo installs the newest driver unless you say so first. **On your new
system, before you add the driver**, tell Gentoo never to go to 590 or past it:

```sh
doas mkdir -p /etc/portage/package.mask
```

```sh
echo '>=x11-drivers/nvidia-drivers-590' | doas tee /etc/portage/package.mask/nvidia-older-card
```

The second one prints the line back. This file isn't part of `bunny.toml`:
bunny leaves it alone, and on another computer with an older card you do
this step again.

**Check it worked:**

```sh
ACCEPT_LICENSE='*' portageq best_visible / x11-drivers/nvidia-drivers
```

This asks Gentoo which version it would install (the first part only skips
the question about the licence, for this one command). You should see one
line that starts with `x11-drivers/nvidia-drivers-580`.

Now follow the [NVIDIA](#nvidia) recipe above.

> **Already installed a newer driver?** Do the two commands above, then
> move only the driver back, and tell bunny about it:
>
> ```sh
> doas emerge --ask --oneshot x11-drivers/nvidia-drivers
> ```
>
> ```sh
> doas bunny lock
> ```
>
> Then restart. Don't skip `bunny lock`: `bunny.lock` still names the newer
> version.

**What skipping this costs:** the newer driver installs without a
complaint, and doesn't find your card after the restart.

### Too old for 580

NVIDIA stopped updating the driver for these cards, and Gentoo blocks it for
that reason. Use **nouveau** instead, the open driver that's already in the
kernel. Leave `x11-drivers/nvidia-drivers` out, and write `nouveau` where
`bunny hardware` printed `nvidia` (keep any other names it printed):

```toml
[hardware]
video_cards = ["nouveau"]
```

Then `doas bunny switch`, and restart. It draws a desktop, but it's slow in
games, and CUDA doesn't work with it.

## CUDA (NVIDIA, for AI tools, Blender and video work)

> **Not tested on Bunny Linux yet.** This follows Gentoo's packages; try it
> and tell us how it went.

**CUDA** lets programs use an NVIDIA card for heavy maths: rendering in
Blender, running AI models, some video tools. Games don't need it. It's a
big download (several GB), so only add it if a program you use asks for it.

Two parts. The toolkit itself, in `packages`:

```toml
packages = [
    # …
    "dev-util/nvidia-cuda-toolkit",
]
```

and the `cuda` USE flag, so programs that can use it are built with it.
For just one program (Blender here), in that program's entry:

```toml
[pkg."media-gfx/blender"]
use = ["cuda"]
```

or for every program that has it, in `[build]`:

```toml
[build]
use = ["cuda"]
```

CUDA has its own licence too. If the plan says it isn't accepted, add it
to the toolkit's entry:

```toml
[pkg."dev-util/nvidia-cuda-toolkit"]
license = ["NVIDIA-CUDA"]
```

> **Recording or streaming with OBS?** That's a different feature,
> **NVENC** (the card's video encoder), and it doesn't need CUDA's toolkit.
> Add `nvenc` to the `use` list of `media-video/obs-studio` or `media-video/ffmpeg`.

## Check it works

Install two small checking tools once:

```sh
bunny add x11-apps/mesa-progs dev-util/vulkan-tools
```

Then, from inside your desktop:

```sh
glxinfo -B | grep -i "renderer"
```

You should see your card's name (Intel, AMD Radeon, or NVIDIA GeForce),
**not** `llvmpipe`. llvmpipe means the processor is drawing everything,
which is slow.

```sh
vulkaninfo --summary
```

This lists your card under "Devices". Games through Steam and Proton use
Vulkan, so this matters for gaming.

For videos:

```sh
vainfo
```

This lists the video formats the card can decode (`VAProfileH264…`). If it
says it can't find a driver, restart once and try again.

## If you see this

> **NVIDIA: `API mismatch` or `Failed to initialize NVML`**
>
> The driver was updated, but the old one is still loaded. Restart.

> **A black screen after a kernel update (NVIDIA)**
>
> The driver wasn't rebuilt for the new kernel. Pick the previous version
> in the boot menu ("Undo the last change" or "Earlier versions"), then
> check that nothing in your config turns `dist-kernel` off
> (`"-dist-kernel"`) and switch again.

> **Intel: the screen flickers**
>
> Some Intel laptops flicker because of a power-saving feature (PSR). Turn
> it off with a kernel option:
>
> ```toml
> [boot]
> kernel_options = ["i915.enable_psr=0"]
> ```
>
> It counts from the next restart.

> **AMD: flickering or a white screen on some laptops**
>
> Try the kernel option `amdgpu.sg_display=0` the same way.

> **`glxinfo` says `llvmpipe`**
>
> The card's driver isn't being used. Check `video_cards` matches what
> `bunny hardware` printed, that you switched, and that you restarted. On
> NVIDIA, `lspci -k | grep -A3 -i nvidia` should say
> `Kernel driver in use: nvidia`.

More detail on `[hardware]`, two cards, video decoding and the
processor's own updates: [Graphics drivers and processor
updates](hardware.md). Building programs for your processor's instructions
is build tuning, not a driver: [Build programs for your
processor](cpu-features.md). Gentoo's own guides go
deeper: [NVIDIA](https://wiki.gentoo.org/wiki/NVIDIA/nvidia-drivers),
[Intel](https://wiki.gentoo.org/wiki/Intel),
[AMDGPU](https://wiki.gentoo.org/wiki/AMDGPU).

*Last checked with bunny 0.3.0.*
