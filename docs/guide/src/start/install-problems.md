# If the install goes wrong

*For anyone whose Bunny Linux install didn't start, stopped, or showed a
message they didn't expect. Before this: [Install Bunny Linux](installing.md),
at the step where it happened. After this: back to that step.*

Find the message you see (or what happens) below; each box says what it
means and what to do. They're in the order of the install's steps. **In
short:** almost every problem leaves your disk as it was or ready for
another try, and the fix ends with running `bunny install` again.

Something that isn't here? Please [send a report](helping-test.md), with
the exact message. The install keeps a log of everything the disk tools
printed in `/var/log/bunny/` on the live USB (`ls /var/log/bunny/` lists
them); attach the newest one.

## Starting from the USB drive

> **If you see this:** the computer starts its old system (or says no
> bootable device), not the USB drive's menu. Open the computer's boot menu
> again (often F12, F11, F8 or Esc, shown briefly at start-up) and pick the
> USB entry that starts with **UEFI**. Still nothing: check that
> **Secure Boot is off** in the firmware settings
> ([step 2](installing.md#2-start-the-computer-from-the-usb-drive)). The USB
> isn't signed by Microsoft yet, so with Secure Boot on the firmware skips it,
> often without saying why. If the drive isn't in the boot menu at all, write it
> again ([Make the install USB drive](making-the-usb.md)); with Rufus, use
> **DD image mode**.

> **If you see this:** a menu entry cut off at the edge of the screen, ending
> in the middle of a word. That's the run-from-memory entry on earlier USB
> images, 0.1 and 0.2 (it was called "load everything into memory, then the
> USB can be removed"); it works the same, only its name didn't fit the
> screen. To check which image you have, look at `bunny-live.txt` on the USB
> drive, or run `cat /etc/bunny-live` on the live USB.

> **If you see this:** `Not enough memory to run Bunny Linux from memory.`
> after picking **run from memory**. The copy needs the image (about 900 MB)
> plus 1 GB to run, and this computer has less. Hold the power button to
> restart, then pick **Install Bunny Linux**: it runs from the USB, so keep
> the USB plugged in until the install is done.

> **If you see this:** `The copy hasn't moved for a minute` after picking
> **run from memory**. The USB stick is reading very slowly or not at all.
> Wait a little longer (some sticks pause and then go on: the line comes
> back when it moves), or restart and pick **Install Bunny Linux**. If it
> happens every time, write the USB again
> ([Make the install USB drive](making-the-usb.md)), or try another stick.
> USB images from before the end of December 2026 showed a blank screen
> here instead of this line: the copy was running, with nothing on the
> screen, so give those five minutes before restarting.

> **If you see this:** `✗ The USB drive was removed.` Bunny Linux runs from
> the USB drive (unless you picked **run from memory**), so it can't carry
> on without it; if an install was running, it stopped, and nothing was
> finished. Put the USB drive back, then restart the computer (hold the
> power button) and start again from step 2.

> **If you see this:** `This computer started the USB in the old BIOS mode,
> but Bunny Linux needs UEFI.` Restart, open the boot menu and pick the USB
> entry that starts with **UEFI**. If there's no such entry, look in the
> firmware settings for "CSM", "Legacy boot" or "Boot mode" and set it to
> UEFI only.

## Getting online

> **If you see this:** `This computer isn't online, and bunny install
> downloads the system, so nothing was changed.` The install checks the
> connection before asking anything. Plug in a cable, or run `bunny wifi`
> ([step 3](installing.md#3-get-online)), check with `welcome` that it ends
> with "✓ You're online.", then run `bunny install` again.

> **If you see this:** `✗ Connected to a network, but it doesn't reach the
> internet.` Often a network that wants a sign-in page first (a hotel or a
> café), which the live USB can't show. Use another network, or a phone's
> hotspot.

> **If you see this:** `⚠ Online, but names don't work.` The internet
> answers, but names like `distfiles.gentoo.org` can't be looked up (DNS), so
> downloads would fail. It's often just a few seconds late: run `welcome`
> again. If it stays, the message shows a line that uses a public name
> server; run it, then `welcome`.

> **If you see this:** `⚠ Joined <network>, but the router hasn't given this
> computer an address yet, so nothing online works.` `bunny wifi` joined the
> network, but waited 20 seconds without getting an address from the router.
> Run `bunny wifi` again in a minute. If it keeps happening, restart the
> router, or try another network or a phone's hotspot.

> **If you see this:** `⚠ Joined <network> and got an address, but the router
> gave no way out to the internet`. The router handed out an address but not
> a gateway (the computer that leads out to the internet), so only computers
> on this network can be reached. Some guest or device-only networks are set
> up like that. Run `bunny wifi` again in a minute; if it stays, try another
> network or a phone's hotspot.

> **If you see this:** `⚠ Joined <network> and got an address, but names
> don't look up yet (DNS: distfiles.gentoo.org didn't answer)`. The network
> works, but looking up names (DNS) doesn't yet, so downloads would fail.
> Wait a minute and run `welcome`: if it ends with "✓ You're online.", go
> on. If it doesn't, run `bunny wifi` again, or check the DNS setting in
> your router.

> **If you see this:** `✗ Couldn't connect to <network>: the password may be
> wrong, or the network is too far away.` Usually a typo in the password.
> Answer Enter to `Type the password again, showing it this time? [Y/n]`
> and type it again where you can see it.

## Choosing the disk

> **If you see this:**
>
> ```text
> ✗ There's no disk Bunny Linux can be installed on.
>   The USB drive you started from is left out on purpose, and no other
>   disk was found.
> ```
>
> Nothing was changed. Linux can't see the computer's own disk. On Intel
> laptops (Asus ones especially) the usual cause is **VMD** or **Intel
> RST**: in the firmware settings, turn off "VMD Controller", or set the
> storage mode ("SATA Operation") to **AHCI**, not RAID or Intel RST. Also
> check the disk is fitted and turned on there. Then start from the USB drive
> again and run `lsblk`: the computer's disk (like `nvme0n1` or `sda`)
> should be in the list.

> **Warning:** Windows on the same disk may stop starting after the storage
> mode changes, until its storage driver is changed first. Look that up
> before switching VMD or RST off on a computer you dual-boot.

> **If you see this:** `it's in use (mounted at /mnt/bunny/boot)` next to
> your disk in the list, after an install that was stopped. USB images from
> before December 18, 2026 left the new system mounted after Ctrl+C. **On
> the live USB**, run the two commands in the next section (or restart),
> then `bunny install` again.

## While it installs

> **If you see this:** a step ends in ✗ with a reason. bunny says which step
> and why, puts the disk back to a state where you can simply run
> `bunny install` again, and changes nothing else. The most common cause is
> the network dropping: check with `welcome`, then run the same
> `bunny install` again. It starts from the beginning.

**Stopping it yourself:** press **Ctrl+C once**. bunny stops what's running
in the new system, unmounts it and locks the disk again (this takes a few
seconds; pressing Ctrl+C again doesn't hurry it), then says:

```text
✗ Stopped with Ctrl+C. The install isn't finished, so the new system won't start yet.
  bunny unmounted it and locked the disk again, so nothing is left in use. To
  carry on, run the same bunny install command again: it starts from the
  beginning.
```

What that costs: the install starts over, so what was downloaded and
compiled so far is done again. Nothing on the disk is worth keeping from a
stopped install, and the USB itself is unchanged.

> **If you see this:** `Something is still using the new system, so bunny
> couldn't put all of it away.` A program in the new system didn't stop in
> time. **On the live USB**, either restart the computer (that clears it),
> or wait a minute and run the commands the message lists, then
> `bunny install` again:
>
> ```sh
> umount --recursive /mnt/bunny
> ```
>
> ```sh
> cryptsetup close bunny-root
> ```
>
> The first prints nothing when it worked; the second prints nothing too
> (or says the device doesn't exist, if you chose not to encrypt: that's
> fine).

> **If you see this:** `didn't pass Gentoo's signature check, so it wasn't
> used.` Under "Checking the download", bunny checks that Gentoo's base
> system is exactly what Gentoo signed (`Signed by Gentoo's release key
> 13EB BDBE …` when it is). This download wasn't, so nothing was unpacked.
> Run `bunny install` again; it downloads a fresh copy. If it happens again,
> the line under it says why (an old USB image with expired keys is the
> likeliest: [make a new USB drive](making-the-usb.md) from the latest
> image). How it works, and what each refusal means:
> [Gentoo's signature](../reference/install.md#gentoos-signature).

> **If you see this:** `dracut[E]: Module 'btrfs' cannot be installed.`,
> then `Kernel install failed, please fix the problems and run emerge
> --config`, near the end of a "compile everything" install. USB images
> from before December 16, 2026 could install the kernel before the btrfs
> tools its startup image needs. [Make a new USB drive](making-the-usb.md)
> from the latest image and run `bunny install` again. The disk is set up
> from the start, so the compiling starts over too.

## After restarting

> **If you see this:** the computer starts the USB drive again instead of
> the new system. Take the USB drive out and restart. If it then says no
> bootable device, the firmware's boot order may not have picked up the new
> system: open the boot menu and pick the entry for the computer's own disk.

## Check that it worked

Once the problem is fixed and the install has finished, restart into the
new system and, as your user:

```sh
bunny status
```

No line should start with ✗ (see
[Check that everything is in order](../tasks/status.md) for what each line
means).

*Last checked with bunny 0.2.0.*
