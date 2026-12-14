# The kernel

The **kernel** is the core of Linux: the part that talks to your hardware.
On Gentoo you can compile your own, tuned to the last detail. Bunny Linux
starts you somewhere easier.

## What you have

A Bunny Linux install uses **`sys-kernel/gentoo-kernel-bin`**: Gentoo's
ready-made kernel, built with settings that work on almost any computer.
It's in this computer's host file, next to the firmware and GRUB.

To see which version is running:

```sh
uname -r
```

You should see something like `6.12.58-gentoo-dist`. The `-dist` means
it's Gentoo's ready-made ("distribution") kernel.

## Updating it

You don't do anything special. `bunny update` updates the kernel along with
everything else, builds the small start-up image it needs, and adds it to
the boot menu. The new kernel is used from the **next restart**.

Every update saves the system first, kernel included, so if a new kernel
gives you trouble, pick the earlier version in the boot menu. See
[Undo a change](undo.md).

> **NVIDIA, VirtualBox, ZFS and other kernel add-ons** have to be rebuilt
> for each new kernel. That's what the `dist-kernel` USE flag does: see
> [Set up your graphics card](graphics-card.md#nvidia).

## Kernel options

Some hardware needs an option at boot, like a fix for a laptop's
backlight. On plain Gentoo you'd edit `/etc/default/grub`. On Bunny Linux,
put it in your config so it's remembered and comes with you:

```toml
[boot]
kernel_options = ["i915.enable_psr=0"]
```

Switch, and it counts from the next restart. Options for one computer only
go under `[boot]` in that computer's host file.

To see which options the running kernel started with:

```sh
cat /proc/cmdline
```

## Compiling your own

There are two steps up from the ready-made kernel, if you want them:

- **`sys-kernel/gentoo-kernel`** builds the same kernel on your computer
  instead of downloading it, so your compiler settings apply. It updates
  exactly like the ready-made one, just slower (expect an hour or more).
  Swap `gentoo-kernel-bin` for `gentoo-kernel` in the host file and switch.
- **Configuring a kernel yourself** (`gentoo-sources` and `make
  menuconfig`) is the classic Gentoo way. It works on Bunny Linux, but
  bunny doesn't manage your kernel's configuration, and you'd have to make
  sure the start-up image and boot menu stay right yourself. Only for
  people who already know they want it. Gentoo's
  [Kernel guide](https://wiki.gentoo.org/wiki/Kernel) covers it.

> **Not tested on Bunny Linux yet:** switching to `gentoo-kernel` or
> `gentoo-sources`. The ready-made kernel is what every Bunny install uses
> and what's been tested.

## If you see this

> **The computer starts, but the newest kernel doesn't (black screen,
> kernel panic)**
>
> Choose the previous version from the boot menu. Then tell us (on Fluxer
> or in an issue) which kernel version it was and what you saw.
