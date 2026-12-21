# The kernel

*For anyone who wants to know which kernel they have, or to change it.
Before this: [What to do first](../start/after-installing.md). After this:
[Update your system](update.md), which keeps it up to date.*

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
the boot menu. The new kernel is used from the **next restart**. bunny
reminds you at the end of the update, and `bunny status` says it too until
you restart, under **Last change**:

```
                ⚠ Restart to use the new kernel (6.18.68-gentoo-dist; this one
                  is 6.18.67-gentoo-dist):
                    doas reboot
```

The same goes for the NVIDIA driver: after it updates, the old one stays
loaded until a restart, and bunny says "Restart to use the new NVIDIA
driver". (If you picked an older kernel in the boot menu on purpose, the
reminder is expected; it goes away when you start the newest one again.)
The reminder counts only kernels that are installed: if you remove a newer
kernel to go back to an older one, its leftover drivers folder in
`/lib/modules` doesn't keep the reminder on. Check which kernels bunny
sees with `ls /lib/modules/*/vmlinuz /boot/vmlinuz-*`.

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

> **Not tested on Bunny Linux yet.** The ready-made kernel is what every
> Bunny install uses. These steps follow Gentoo's own, and they're here so
> you can try; tell us how it goes.

### Step 1: the same kernel, built on your computer

**`sys-kernel/gentoo-kernel`** is the same kernel as the ready-made one,
compiled on your computer with your compiler settings. It updates exactly
like the ready-made one, just slower (expect an hour or more each time).

Open this computer's host file (`sudo nano /etc/bunny/hosts/<computer name>.toml`)
and change one line in `packages`:

```toml
packages = [
    # "sys-kernel/gentoo-kernel-bin",   ← the ready-made one, take it out
    "sys-kernel/gentoo-kernel",         # ← built on this computer
    # …the rest stays…
]
```

Then `sudo bunny switch`. The plan shows the ready-made kernel going and the
other one being compiled. Restart when it's done.

### Step 2: change the kernel's settings

`gentoo-kernel` starts from Gentoo's settings and then adds **your own
pieces**: small files in `/etc/kernel/config.d/`, each with a few lines.
Every update applies them again, so your changes are never lost.

Keep them in your config with [`[files]`](files.md), so they come with you.
Say you want the kernel to always use the faster BBR network setting. Make
the file:

```sh
sudo mkdir -p /etc/bunny/files
sudo nano /etc/bunny/files/kernel-bbr.config
```

```text
CONFIG_TCP_CONG_BBR=y
CONFIG_DEFAULT_BBR=y
```

and tell bunny where it goes, in the host file:

```toml
[files]
"/etc/kernel/config.d/bbr.config" = "files/kernel-bbr.config"
```

Switch, and the kernel is rebuilt with it. To find setting names, search
Gentoo's wiki or the kernel's own help (`CONFIG_…` names are the same
everywhere).

> **The `savedconfig` way.** If you'd rather start from a whole kernel
> configuration of your own, `gentoo-kernel` can use one: add
> `use = ["savedconfig"]` to `[pkg."sys-kernel/gentoo-kernel"]` and keep the
> file at `/etc/portage/savedconfig/sys-kernel/gentoo-kernel` (with
> `[files]`, like above). Gentoo's
> [Distribution Kernel](https://wiki.gentoo.org/wiki/Project:Distribution_Kernel)
> page explains both ways.

### Step 3: configure everything yourself

**`sys-kernel/gentoo-sources`** with `make menuconfig` is the classic Gentoo
way: you pick every setting. It works on Bunny Linux, but bunny doesn't
manage your kernel then, and you'd build and install each new version
yourself, and make sure the start-up image and boot menu stay right. Only
for people who already know they want it. Gentoo's
[Kernel guide](https://wiki.gentoo.org/wiki/Kernel) covers it. Making this
path smoother is on the plan.

## If you see this

> **The computer starts, but the newest kernel doesn't (black screen,
> kernel panic)**
>
> Choose the previous version from the boot menu. Then tell us (on Fluxer
> or in an issue) which kernel version it was and what you saw.
