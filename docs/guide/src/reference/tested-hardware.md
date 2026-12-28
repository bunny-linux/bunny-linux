# Tested on

Every computer Bunny Linux has been installed or tested on so far, and what
happened. It's a short list: Bunny Linux is alpha, and each line here is a
real install, not a guess from a spec sheet. If your computer isn't listed,
it may well work. Nobody has tried it yet, that's all.

**Works** means someone used it on that machine and it did what the Guide
says. **Doesn't work yet** lists what failed or hasn't been tried, so you
know what to expect.

| Machine | CPU and graphics | Works | Doesn't work yet | Last tested |
|---|---|---|---|---|
| **QEMU/KVM VM** (`tools/bunny-vm.sh`: UEFI, Secure Boot in setup mode, TPM 2.0, 3D graphics) | The host's CPU; virtio graphics | Terminal installs from the live USB (three clean installs in a row, December 5 and 6), encrypted and not; `switch`, `update`, undo from bunny and from the boot menu, `clean`; the lockfile; the laptop-shaped VM (LUKS2, `/boot` on the EFI partition); GRUB updates with `grub-install` re-run | Hardware a VM doesn't have (real Wi-Fi, NVIDIA, a laptop's screen and touchpad). A VM uses the host's CPU, so a bunny built for one CPU can still crash on other computers (see [Testing in a VM](testing-in-a-vm.md)) | December 12, 2026 |
| **[ASUS ROG Zephyrus G16 (GU605CM)](../hardware/asus-rog-zephyrus-g16-gu605cm.md)**: the maintainer's daily computer | Intel Core Ultra 9 285H with Intel Arc 140T graphics, plus an NVIDIA GeForce RTX 5060 Laptop | Encrypted install from the live USB (booted through Ventoy), by hand following the Guide too; Wi-Fi with iwd and `bunny wifi`; Hyprland (with `[build] use = ["wayland"]`, see [Hyprland](../desktops/hyprland.md)) and Mango with a Quickshell bar; Intel video decoding (`video_cards = ["intel"]`); Steam and Heroic; doas; `bunny report`; NVIDIA's driver, and [Fortnite](../tasks/fortnite.md) on it (experimental, December 27); screen brightness and the keyboard light, with [two fixes](../hardware/asus-rog-zephyrus-g16-gu605cm.md) | **The console font didn't load at boot** ("setfont: ERROR … Unable to load such font with such kernel version", "consolefont failed to start"): fixed in the next release, see ["consolefont failed to start"](../tasks/when-things-go-wrong.md#consolefont-failed-to-start-at-boot). Secure Boot (turn it off first). The graphical installer couldn't join Wi-Fi, so it's off the USB for now | December 28, 2026 |
| **An older Dell laptop**: the home test machine | Intel Core i7-8650U (4 cores), Intel UHD 620 graphics only, 16 GB RAM | Terminal install from the live USB over Wi-Fi (not encrypted, so it can restart by itself); runs GitHub's test jobs every night (a read-only check of services, network, disk, snapshots and battery); `bunny import`, `check`, `plan` on its own config | Once, after changing firmware settings, it only came back online after a second restart (not seen again). NVIDIA isn't tested here (no NVIDIA card) | November 28, 2026 |

**bunny on an existing Gentoo** (not a Bunny Linux install): `bunny import`,
`check` and `plan` were first tested on a desktop PC running Gentoo
(phase 1, November 2026). Nothing there was reinstalled.

## Add your computer

Installed Bunny Linux (or tried it in a VM) on something that isn't here?
Tell us, whether it worked or not. A failed install is just as useful.

1. Turn on developer mode and send a report, so we see exactly what your
   computer said:

   ```sh
   bunny report
   ```

   It asks before sending anything and swaps personal details for
   placeholders first. [Developer mode](developer-mode.md) says how to turn
   it on and what's in a report. `bunny report --dry-run` shows the report
   without sending it.

2. Then tell us about the machine, either way you like:

   - on the **[Bunny Linux server on Fluxer](https://fluxer.gg/lsOH4EAo)**,
     in the help channel, or
   - in a **[GitHub issue](https://github.com/bunny-linux/bunny-linux/issues)**.

   Say what it is (the model, or "a desktop I built"), its CPU and graphics
   (`lspci | grep -iE 'vga|3d'` lists the graphics), what worked, what
   didn't, and the date. You don't need to share your computer's name or
   your user name.

A maintainer adds the line here, so the next person with the same computer
knows what to expect.
