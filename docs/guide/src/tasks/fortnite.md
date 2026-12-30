# Play Fortnite (NVIDIA, by hand)

*For anyone with an NVIDIA card (GTX 16 or RTX 20 series, or newer) who
wants to play Fortnite on Bunny Linux and doesn't mind doing it by hand.
Before this: [Set up your graphics card](graphics-card.md). After this:
nothing you need.*

> **Experimental, at your own risk.** This works: on December 27, 2026 we
> followed it on one laptop and played Fortnite. But that's one computer,
> and one evening.
>
> - Epic doesn't list Bunny Linux. This can stop working any day.
> - Your Epic account is your own risk. Try it with a spare one first.
> - It's more fiddly than the rest of the Guide. If you only want to play,
>   use a system Epic has tested.

**Where it has worked:**

| Computer | Graphics | Normal start | Result | Date |
|---|---|---|---|---|
| ASUS ROG Zephyrus G16 (GU605CM), encrypted disk | NVIDIA GeForce RTX 5060 Laptop, driver 620.85.02 | Limine | Every check passed, and the game runs well. Secure Boot stays on for both starts (step 9). Leaving a match crashed it until we [raised a memory limit](#raise-the-memory-limit) | December 27 to 29, 2026 |

Not tried yet: a desktop computer, GRUB as the normal start, a fresh
install without Steam, and **ugrd** as the tool that builds your startup image.
It worked with dracut, which is what `bunny install` sets up. If you switched
to ugrd yourself, expect surprises.

**What you'll have at the end:** a second way to start the same computer,
called **Gentoo EAC**. Same files, same programs, same desktop, but with a
kernel Fortnite accepts. Your normal Bunny Linux start stays as it is, and
you use it for everything else.

Set aside an evening. You'll restart about five times, and one or two of
those go into the firmware's settings.

## How it works

Fortnite is guarded by **Easy Anti-Cheat** (EAC), a program that refuses to
start the game on a computer it can't check. On Linux it wants proof that
nothing was swapped while the computer started:

- **Secure Boot** is on: the firmware (the program on the mainboard that
  runs before Linux) starts only signed files.
- The kernel is signed by someone Epic trusts. A kernel you build yourself
  doesn't count, however you sign it. Neither does Bunny Linux's own.
- There's a **TPM 2.0**: a small security chip that writes down what was
  started.
- The **IOMMU** is on: the part of the processor that stops devices from
  reading memory they shouldn't.

[CachyOS](https://cachyos.org), another Linux distribution, publishes a
kernel signed for this. A project by firesand,
[Gentoo-EAC-v2-Fortnite](https://github.com/firesand/Gentoo-EAC-v2-Fortnite),
puts that kernel next to a normal Gentoo system, and has a small helper that
runs Epic's anti-cheat service on OpenRC. Bunny Linux is Gentoo underneath,
so this page uses their scripts.

## Where Bunny Linux stands on anti-cheat

**We don't get around it, and we never will.** We won't hide anything from
it, change what it checks, or touch the game. Fortnite already runs on Linux.
All we want is for that to work on a system with OpenRC too.

So the game sees a kernel that really is signed and Epic's own service,
unchanged, and every check runs in full. If a check fails, the answer is to
fix the computer or not to play. The only thing adapted is how Epic's service
is *started*, because Epic wrote that part for systemd and Bunny Linux uses
OpenRC.

To do that, the helper answers when Epic's setup program looks for systemd's
commands, and gives it a systemd version number. Only Epic's setup and
service can see those answers, and as far as we can tell they are about
starting the service, not about anything the anti-cheat checks. You should
know it's there.

## What to know before you start

| | |
|---|---|
| Epic's support | Epic doesn't list Gentoo or Bunny Linux. It can change its rules any day, and then this stops working. We can't promise what Epic does about accounts on systems it doesn't list. |
| Tournaments | Not on Linux, for anyone, for now. |
| AMD and Intel graphics | Not on this page. The scripts have a route for them that nobody has reported testing. It gets its own page once we have. |
| Your NVIDIA driver | It must be exactly the version CachyOS built for, in your normal start too. You wait for CachyOS before you move to a newer one. |
| Secure Boot | On to play. With **Limine** as your boot menu, it can stay on for your normal start too: that's [step 9](#9-leave-secure-boot-on-limine-only). With **GRUB**, you turn it off for your normal start. |
| In the Fortnite start | Hibernation doesn't work, and neither do drivers you added yourself (VirtualBox, xpadneo). |

> **Warning: this replaces your computer's Secure Boot keys**, for every
> system on it, not only Bunny Linux.
>
> - **Windows with BitLocker** will ask for its recovery key. Find it
>   first: `aka.ms/myrecoverykey` in a browser.
> - A disk that unlocks **by itself through the TPM** will ask for its
>   password once. (Bunny Linux doesn't set this up, so this is only about
>   other systems, or if you did it yourself.)
> - The firmware also forgets its list of files known to be unsafe. The
>   steps here don't put it back; "restore factory keys" does.
>
> If the computer ever won't start afterwards, turn Secure Boot off in the
> firmware: your normal system starts again. Changing keys never touches
> what's on the disk.

## 1. Check your computer

All commands on this page run on your Bunny Linux system, as your own user.
If you use `sudo`, type `sudo` wherever the page says `doas`.

```sh
cat /sys/class/tpm/tpm0/tpm_version_major
```

You should see `2`. If you see `No such file or directory`, turn on "TPM",
"PTT" or "Security Device" in the firmware's settings.

```sh
df -h /boot
```

Under `Avail` you need at least `400M`. If there's less, see
[Free up space](free-space.md).

```sh
cat /proc/driver/nvidia/version
```

The first line has your driver's version, a number like `595.112.13`. If the
file doesn't exist, the NVIDIA driver isn't running yet: do
[Set up your graphics card](graphics-card.md) first.

While you're in the firmware's settings for any reason, also turn on **VT-d**
(Intel) or **IOMMU / AMD-Vi** (AMD processors). Many computers have it on
already; step 6 checks it.

## 2. Install the tools

```sh
bunny add app-crypt/sbctl app-crypt/sbsigntools app-crypt/tpm2-tools app-arch/libarchive sys-fs/fuse:0
```

Or write them in yourself. In `/etc/bunny/bunny.toml`, add these to your
`packages` list, then run `bunny switch`:

```toml
"app-crypt/sbctl",
"app-crypt/sbsigntools",
"app-crypt/tpm2-tools",
"app-arch/libarchive",
"sys-fs/fuse:0",
```

It's the same thing: `bunny add` writes those lines for you. Press Enter at
the questions. What they're for: `sbctl` manages Secure Boot
keys, `sbsigntools` checks signatures, `tpm2-tools` reads what the TPM wrote
down, `libarchive` unpacks CachyOS's files, and `fuse` runs Epic's launcher
(an [AppImage](outside-software.md#3-an-appimage)).

Check:

```sh
sbctl --version
```

You should see a version number.

### Raise the memory limit

Without this, Fortnite can close without a message when you leave a match
for the lobby. Linux limits how many separate pieces of memory one program
may use. The kernel's own number, 65530, is from long before games like this
one, and Gentoo leaves it as it is. Fedora, Ubuntu and Arch Linux raised it
to the number below. It's only a limit: programs that don't need more never
notice.

Make a small file with the new number, in your config's folder:

```sh
doas mkdir -p /etc/bunny/files
```

```sh
echo 'vm.max_map_count = 1048576' | doas tee /etc/bunny/files/games.conf
```

It prints the line back. Then tell bunny where the file goes, so it's part of
your config. Open it:

```sh
doas nano /etc/bunny/bunny.toml
```

Add this at the end. If there's a `[files]` section already, put only the
second line under it:

```toml
[files]
"/etc/sysctl.d/80-games.conf" = "files/games.conf"
```

Save with Ctrl+O and Enter, close with Ctrl+X, then:

```sh
doas bunny switch
```

The plan shows the file with a `+`. It counts from the next restart on; this
makes it count now too:

```sh
doas sysctl --system
```

**Check:**

```sh
cat /proc/sys/vm/max_map_count
```

You should see `1048576`. The Fortnite start uses the same files, so it has
the new limit too.

## 3. Get the scripts

```sh
git clone https://github.com/firesand/Gentoo-EAC-v2-Fortnite.git ~/fortnite
```

```sh
cd ~/fortnite
```

```sh
git checkout d706b9f3d05585c57dfc6933d4d366a159c2c87d
```

The last line picks the version this page was written from (December 17,
2026), so you run what we read. git says you're in "detached HEAD" state:
that's fine.

**Keep this folder.** You need it to repair or update the Fortnite start.

You do everything on this page yourself, one step at a time. There's no
script of ours that does it for you. Four jobs are left to firesand's
scripts, because by hand they're long and easy to get wrong:

| Script | What it does | What it changes on your system |
|---|---|---|
| `eac-boot/fetch-cachyos-eac` | Downloads CachyOS's kernel and checks its signatures | Nothing. It only writes in this folder, and doesn't run as root |
| `eac-openrc/install.sh` | Installs the helper that starts Epic's service on OpenRC | New files in `/usr/local/libexec/eac-openrc`, plus `/etc/init.d/easyanticheat_eos` and `/etc/conf.d/easyanticheat_eos` |
| `eac-boot/install-eac-boot` | Adds the second way to start | New files: the kernel's drivers in `/usr/lib/modules`, its start files and entry in `/boot`, a note in `/var/lib/eac-gentoo`, CachyOS's certificate in `/usr/share/cachyos-eac` and `/var/lib/sbctl`, and one entry in the firmware's list. If you use `eclean-kernel` and it has no settings file yet, it adds `/etc/xdg/eclean-kernel.rc`. `--dry-run` shows it all first |
| `eac-boot/eac-entry` | Starts that entry once, or adds it to the firmware's menu | The firmware's list of what to start |

`eac-boot/eac-check` only looks, and changes nothing.

> **Most of these run as root**, so they could change anything. They're
> full of comments: read them before you run them, as with any script from
> the internet. For example: `less eac-openrc/install.sh` (`q` closes it).

Stay in this folder: every step below runs from `~/fortnite`.

## 4. Match the NVIDIA driver

Ask what CachyOS has today. This downloads nothing but a list:

```sh
./eac-boot/fetch-cachyos-eac --list
```

Near the end you'll see something like:

```text
    NVIDIA driver it is built for: 620.85.02
    NVIDIA driver on Gentoo:       595.112.13
    Result: NOT usable yet. Gentoo needs x11-drivers/nvidia-drivers-620.85.02 first
```

If it says `Result: this kernel fits this system and can be installed.`, the
versions already match. You still need the "hold it there" part below, or
the next update moves the driver on.

**Check Gentoo has that version:**

```sh
ls /var/db/repos/gentoo/x11-drivers/nvidia-drivers
```

Look for `nvidia-drivers-<version>.ebuild`, with the version from the line
"NVIDIA driver it is built for". If it isn't there, stop here and try again
in a few days: Gentoo and CachyOS don't move at the same speed.

**Hold it there.** This tells Gentoo never to go past that version. Put the
version in place of `<version>`:

```sh
echo '>x11-drivers/nvidia-drivers-<version>' | doas tee /etc/portage/package.mask/eac-nvidia
```

It prints the line back. bunny leaves this file alone.

**Allow it.** CachyOS often uses a version Gentoo still calls "testing", and
`bunny.lock` holds the version you have now. These two lines let the new one
in. Put the same version in place of both `<version>`:

```sh
echo '=x11-drivers/nvidia-drivers-<version>* ~amd64' | doas tee /etc/portage/package.accept_keywords/eac-nvidia
```

```sh
doas mkdir -p /etc/portage/package.unmask && echo '=x11-drivers/nvidia-drivers-<version>*' | doas tee /etc/portage/package.unmask/eac-nvidia-once
```

**Install it.** This moves only the driver, and nothing else you have:

```sh
doas emerge --ask --oneshot --verbose '=x11-drivers/nvidia-drivers-<version>*'
```

> **Read the list before you answer.** It should have the driver, and at most
> a few small packages. If it wants many more, or wants to remove something,
> type `No`. Pressing Enter means **yes**.

**Take the one-time exception away, and tell bunny about the new version:**

```sh
doas rm /etc/portage/package.unmask/eac-nvidia-once
```

```sh
doas bunny lock
```

Don't skip the last one: without it, bunny's next change puts the old driver
back.

```sh
doas reboot
```

**Check**, back in `~/fortnite`:

```sh
cd ~/fortnite
```

```sh
./eac-boot/fetch-cachyos-eac --list
```

It should now say `Result: this kernel fits this system and can be
installed.` Also check your desktop works as usual before you go on. If it
doesn't come back, choose "Undo the last change" in the boot menu: that's
the system from before step 2.

## 5. Set up Epic's anti-cheat service

> **OpenRC only.** Epic's service expects systemd. This step installs the
> helper that starts it on OpenRC. If Bunny Linux ever offers another init
> system, this step changes and the others don't.

Install the helper, and start it now and at every start:

```sh
doas ./eac-openrc/install.sh
```

Look for a line that starts with `Linked` and ends with
`/usr/lib64/libelogind.so.0`: Epic's programs borrow a library from elogind,
which every desktop on Bunny Linux has.

```sh
doas rc-update add easyanticheat_eos default
```

```sh
doas rc-service easyanticheat_eos start
```

Download Epic's setup program, from Epic:

```sh
mkdir -p epic && curl -fL -o epic/easyanticheat_eos_setup https://modules-cdn.eac-prod.on.epicgames.com/service/linux_x64/easyanticheat_eos_setup
```

```sh
chmod +x epic/easyanticheat_eos_setup
```

Run it. The long middle part tells it where the helper is, and `--uid` says
which user is going to play (you):

```sh
doas env PATH=/usr/local/libexec/eac-openrc/bin:/usr/sbin:/usr/bin LD_LIBRARY_PATH=/usr/local/libexec/eac-openrc/lib ./epic/easyanticheat_eos_setup install standalone --uid=$(id -u)
```

It should end with `Easy Anti-Cheat is now installed` and `Authorized user`.

**Check**, as your own user (no `doas`):

```sh
env PATH=/usr/local/libexec/eac-openrc/bin:$PATH LD_LIBRARY_PATH=/usr/local/libexec/eac-openrc/lib ./epic/easyanticheat_eos_setup verify-installation standalone; echo "exit code: $?"
```

You want `exit code: 0`.

## 6. Add the Fortnite start, with Secure Boot still off

Download CachyOS's kernel (about 160 MB). It checks every file, and changes
nothing outside this folder:

```sh
./eac-boot/fetch-cachyos-eac
```

See what the install would do. This only prints:

```sh
doas ./eac-boot/install-eac-boot --dry-run
```

Under "The boot entry will be", the `options` line should contain `root=` and
`rootflags=subvol=@`, and `rd.luks.uuid=` too if your disk is encrypted.
Those are how it finds your system. If one is missing, stop and
[tell us](https://github.com/bunny-linux/bunny-linux/issues).

Do it:

```sh
doas ./eac-boot/install-eac-boot
```

It ends with `Done` and the new entry's number. It doesn't touch your normal
start.

**Try it once.** This restarts into the new start, one time only:

```sh
doas ./eac-boot/eac-entry reboot
```

Type your disk password and log in as usual. Then:

```sh
cd ~/fortnite
```

```sh
doas ./eac-boot/eac-check
```

Everything under **Kernel**, **IOMMU**, **NVIDIA**, **Installed files** and
**Easy Anti-Cheat service** should say `[ OK ]`. Under **Firmware** and **Boot
chain**, `[FAIL]` lines about Secure Boot and the certificate are expected:
that's step 7.

If the screen stays black or it doesn't start, hold the power button until
the computer turns off, and turn it on again. Your normal Bunny Linux starts.

When it's all right, let the firmware's own menu offer it too. You need this
once Secure Boot is on:

```sh
doas ./eac-boot/eac-entry add-to-order
```

**Optional: no countdown.** On the way to the Fortnite start, a second small
menu counts down from 3. That's CachyOS's boot manager, and it has nothing
else to offer. Skip this and you only wait those 3 seconds each time.

```sh
doas sed -i 's/^timeout .*/timeout 0/' /boot/loader/loader.conf
```

```sh
doas cat /boot/loader/loader.conf
```

You should see:

```text
default gentoo-eac.conf
timeout 0
editor no
```

If the first line names something else, another system on this computer uses
that menu too: put its number back the same way, with `timeout 3`.

It's a plain text file, not one of the signed ones, and CachyOS's own setup
uses 0 as well. Updating the Fortnite start leaves it alone. If you ever need
that menu, hold the Space bar while it starts.

## 7. Change the Secure Boot keys

Read the warning at the top of the page again first: this is the step it's
about.

**Is the firmware ready for new keys?**

```sh
doas sbctl status
```

- `Setup Mode: ✗ Enabled` means yes. The cross looks bad, but it's what you
  want here. Go on to "Make your own keys".
- `Setup Mode: ✓ Disabled` means there are keys in it that have to go first.
  Restart (`doas reboot`) and open the firmware's settings, often with F2 or
  Del. In the Secure Boot part, choose "Reset to Setup Mode", "Clear Secure
  Boot keys" or "Delete all keys"; the name differs. Save, start Bunny Linux
  the normal way, and run the command again.

**Make your own keys:**

```sh
doas sbctl create-keys
```

**Put the keys in.** Three sets go in: yours, Microsoft's (your graphics card
needs them to show a picture) and CachyOS's.

On an **ASUS or Gigabyte** computer:

```sh
doas sbctl enroll-keys --microsoft --custom
```

On **any other make**, CachyOS's guide also keeps the maker's own keys:

```sh
doas sbctl enroll-keys --microsoft --firmware-builtin --custom
```

> **Warning:** run only one of the two, once. Never leave `--microsoft` out:
> without Microsoft's keys, some computers show no picture at all.

**Check** CachyOS's key went in:

```sh
doas sbctl list-enrolled-keys
```

`CachyOS EAC CA` should be in the list under `DB`.

> **Warning:** never run `sbctl sign` on anything in
> `/boot/EFI/cachyos-eac`. A second signature makes the anti-cheat refuse the
> file. (If it happens: `doas ./eac-boot/install-eac-boot` puts the right
> files back.)

If `sbctl status` still says `Setup Mode: ✗ Enabled` right after this, don't
worry: some firmware only notices after a restart.

**Turn Secure Boot on.** Restart into the firmware's settings and set Secure
Boot to on. It may say so already: without keys it had nothing to check with.
**Say no if it offers to install or restore default keys**, because that
removes the ones you just put in. Save.

**Start it.** You may now see a red box, **Secure Boot Violation**. That's the
firmware refusing your normal start, as it should. Press **Enter**, and it
goes on to **Gentoo EAC**. If it doesn't, open the firmware's **boot menu**
(often Esc, F8, F11 or F12) while the computer starts, and choose
**Gentoo EAC** there.

**Check**, from `~/fortnite`:

```sh
cd ~/fortnite
```

```sh
doas ./eac-boot/eac-check
```

The last line should be `All checks passed.`

## 8. Install Fortnite

Still in the Fortnite start: download the Linux launcher from
<https://launcher.epicgames.com> into `~/Applications` and make it runnable
(put the real file name in place of `<launcher>`):

```sh
chmod +x ~/Applications/<launcher>.AppImage
```

```sh
LD_LIBRARY_PATH=/usr/local/libexec/eac-openrc/lib ~/Applications/<launcher>.AppImage
```

Log in, install Fortnite and start it. The first time, the launcher offers to
download Proton (what runs Windows games on Linux): say yes.

**It worked if** you get past the anti-cheat's loading window into the lobby.

**Check it uses the NVIDIA card**, while the game runs:

```sh
nvidia-smi
```

`...niteClient-Win64-Shipping.exe` should be in the list at the bottom.

**If it's choppy:** the first minutes stutter while the game prepares its
graphics. After that, on a laptop, plug it in and try its fast mode, which is
louder and warmer:

```sh
echo performance | doas tee /sys/firmware/acpi/platform_profile
```

The same line with `balanced` puts it back.

**Optional: Heroic instead of Epic's launcher.** Epic's launcher picks the
Proton version for you and has no setting for it.
[Heroic](https://heroicgameslauncher.com/fortnite-linux), another launcher,
lets you choose. On the G16, a newer one (GE-Proton11-20) stuttered less than
the one Epic's launcher brought (GE-Proton11-14). Skip this and you lose
nothing else: the game is the same.

1. Download Heroic's **AppImage** (a program in one file) from its website.
   The Flatpak version needs an extra step we haven't tried.
2. In the folder you downloaded it to, as your user:

   ```sh
   chmod +x Heroic-*.AppImage
   ```

   ```sh
   ./Heroic-*.AppImage
   ```

3. Log in with your Epic account. Under Settings, Advanced, turn on "Allow
   installation of games with broken or denied anticheat". Heroic's list can
   still call Fortnite unsupported, and this only lets you install it: the
   anti-cheat still checks everything.
4. You don't have to download the game again. Find its folder:

   ```sh
   find ~ -maxdepth 7 -type d -name FortniteGame 2>/dev/null
   ```

   In Heroic, open Fortnite, press Install, then **Import Game**, and choose
   the folder that `FortniteGame` is in (the line above without its last
   part).
5. In Heroic's Wine Manager, download the GE-Proton version you want, then
   choose it in Fortnite's settings.

The first start takes longer: Heroic sets the game up from scratch. **It
worked if** you get into the lobby, as before.

## 9. Leave Secure Boot on (Limine only)

Until now, you turn Secure Boot on to play and off for everything else,
because the firmware refuses your normal boot menu. This step signs that
boot menu, Limine, with the keys you made in step 7. Then Secure Boot stays
on for both.

It's optional. Skip it, and everything works as before, but you go into the
firmware's settings each time you switch.

**Is this you?** Run this in your normal start:

```sh
doas ls /boot/limine/limine.conf
```

If it prints the name back, you have Limine. If it says `No such file or
directory`, you have GRUB, and this step isn't for you: go on to [Every day
after that](#every-day-after-that).

> **This is for comfort, not protection.** Only Limine itself is signed.
> Nothing checks its menu, your kernels or the startup image, so someone
> with your computer in their hands could still change those. bunny doing
> all of it is planned.

**Will your kernel load NVIDIA's driver?** It isn't signed, and some kernels
refuse that. This only reads a setting:

```sh
doas grep MODULE_SIG_FORCE "/boot/config-$(uname -r)"
```

Nothing at all, or `# CONFIG_MODULE_SIG_FORCE is not set`, is good. If it
says `CONFIG_MODULE_SIG_FORCE=y`, stop here: your normal start would come up
without graphics.

**Sign Limine.** It's in two places, and the firmware may use either:

```sh
doas sbctl sign -s /boot/EFI/limine/BOOTX64.EFI
```

```sh
doas sbctl sign -s /boot/EFI/BOOT/BOOTX64.EFI
```

Each should say `✓ Signed`. Then:

```sh
doas sbctl verify
```

Those two files should have a ✓. A ✗ next to your kernels is fine: Limine
loads those itself, without asking the firmware. Later, with Secure Boot on,
`doas bunny status` tells you if one of the two loses its signature (from
the bunny after 0.3.0).

> **Warning:** the two files in `/boot/EFI/cachyos-eac` have a ✗ here too.
> Leave them. They're signed by CachyOS, and a second signature makes the
> anti-cheat refuse them.

**Turn Secure Boot on** in the firmware's settings, if it isn't on now.
Don't touch the keys, and say no if it offers to restore the default ones.

**You only do this once.** When Limine gets an update, bunny puts the new
one in both places and signs it like the old one ([more
here](update.md#when-limine-itself-has-an-update)). bunny 0.3.0 and older
leave the Limine you signed where it is, so with those there's nothing to
sign again either.

**Check it.** There should be no red box any more, and your normal Bunny
Linux starts. There:

```sh
doas sbctl status; cat /sys/module/nvidia/version
```

`Secure Boot: ✓ Enabled` and your driver's version mean it worked. If the
red box is still there, or you get no picture, turn Secure Boot off again in
the firmware: you're back to how it was.

> **Leave these two alone:** don't add `secure_boot = true` to your config
> (bunny's own Secure Boot is only for GRUB so far), and don't sign your
> kernels: Limine doesn't need it. `bunny status` in bunny 0.3.0 and older
> suggests both. The next version doesn't any more.

## Every day after that

**With Limine, after step 9:** Secure Boot stays on, and Bunny Linux starts
by itself. To play, run this from your normal start:

```sh
cd ~/fortnite && doas ./eac-boot/eac-entry reboot
```

It restarts into the Fortnite start after 5 seconds, this one time. When
you're done playing, restart, and you're back.

**With GRUB, or without step 9:**

| To | Secure Boot | Then |
|---|---|---|
| Play Fortnite | turn it on | press Enter at the red box, or choose **Gentoo EAC** in the firmware's boot menu |
| Do anything else | turn it off | Bunny Linux starts by itself |

Install programs and run `bunny update` from the **normal** start, not the
Fortnite one.

## Keeping it working

- **`bunny update` is safe.** The driver stays at the version you held, and
  Bunny's own kernel doesn't affect the other one.
- **A newer kernel from CachyOS:** `./eac-boot/fetch-cachyos-eac --list` shows
  if there is one. You only need it when Fortnite asks for it. If it's built
  for another NVIDIA driver, do step 4 again with the new version first. Then
  repeat step 6 (you can skip `add-to-order`).
- **After you undo a change** (`bunny rollback`, or the boot menu): if you
  went back to before step 6, the Fortnite kernel's drivers and the helper
  went with it, but its start entry is still there. From the normal start,
  do step 5 again, then `doas ./eac-boot/install-eac-boot`.
- **After you change the start options or reinstall:** run
  `doas ./eac-boot/install-eac-boot` again. The entry is a copy.
- **After a firmware (BIOS) update:** the keys or the entry can be gone. Run
  `doas ./eac-boot/install-eac-boot`, then step 7 without `create-keys`.
- **Keep a copy of your keys** (`/var/lib/sbctl`) somewhere safe and
  private: anyone who has them can sign files your computer trusts.
- **None of this is in `bunny.toml`** except the tools. On a new computer, do
  the page again.

## If you see this

> **The game closes without a message when you leave a match for the
> lobby.** Linux limits how many separate pieces of memory one program may
> use, and leaving a match goes over it. Look at the limit, in the Fortnite
> start:
>
> ```sh
> cat /proc/sys/vm/max_map_count
> ```
>
> If it says less than `1048576`, do [Raise the memory
> limit](#raise-the-memory-limit) in step 2. To try it before you change
> anything for good, this lasts until the next restart:
>
> ```sh
> doas sysctl vm.max_map_count=1048576
> ```
>
> If it already says `1048576` or more and the game still closes, [tell
> us](https://github.com/bunny-linux/bunny-linux/issues).

> **`Restart to use the new kernel (…-cachyos-eac; this one is …)`** from
> `bunny status` in your normal start. bunny 0.3.0 and older take the Fortnite
> kernel for a newer one of their own. Ignore it; restarting won't make it go
> away. The next version of bunny doesn't say it any more.

> **`error while loading shared libraries: libsystemd.so.0`** from Epic's
> setup. The `LD_LIBRARY_PATH=…` part was left out, or step 5's first command
> didn't print the `Linked` line.

> **`Unable to infer UID from pkexec/sudo`** from Epic's setup. The
> `--uid=$(id -u)` at the end was left out.

> **`verify-installation` ends with `exit code: 9`.** The helper isn't
> running: `doas rc-service easyanticheat_eos start`. **`exit code: 22`:**
> your user isn't allowed yet. Run the install line of step 5 again, from
> your own user.

> **`Secure Boot Violation`** (or "Access denied") when you start normally.
> Secure Boot is on, and your boot menu isn't signed. Turn it off in the
> firmware, or press Enter to go on to the Fortnite start. With Limine,
> [step 9](#9-leave-secure-boot-on-limine-only) makes the box go away.
> If you see it when you choose **Gentoo EAC**, the keys didn't go in: clear
> them in the firmware and do step 7 again, without `create-keys`.

> **`couldn't write efi variable: write /sys/firmware/efi/efivars/db-…: invalid argument`**
> from `sbctl enroll-keys`. Your firmware refused the list of keys as too
> long: each firmware sets its own limit on the size of one list, and three
> sets of keys (four with `--firmware-builtin`) can pass a small one.
> Nothing went in, and your normal start is unchanged:
> `doas sbctl status` still says `Setup Mode: ✗ Enabled`. Stop here and leave
> Secure Boot off. Don't leave `--microsoft` out to make the list fit (see
> the warning in step 7). A newer firmware from your computer's maker may
> take a longer list. So far this was seen only in a test VM, whose firmware
> takes at most 10 KB in one list; the laptop this page was followed on took
> the same command.

> **The game says it only recognises the keys of supported distributions.**
> You're in your normal start, or `eac-check` still has a `[FAIL]` line.

## Removing it

1. In the firmware, choose "Restore factory keys", and set Secure Boot back
   to how you had it.
2. From `~/fortnite`, remove Epic's service, then the helper:

   ```sh
   doas env PATH=/usr/local/libexec/eac-openrc/bin:/usr/sbin:/usr/bin LD_LIBRARY_PATH=/usr/local/libexec/eac-openrc/lib /usr/local/bin/easyanticheat_eos uninstall standalone
   ```

   ```sh
   doas ./eac-openrc/uninstall.sh
   ```

3. Remove the start entry. The first command prints its number, four
   characters after `Boot`:

   ```sh
   ./eac-boot/eac-entry show
   ```

   ```sh
   doas efibootmgr -b <number> -B
   ```

   > **Warning:** the wrong number removes another system's entry. Check it
   > against the first command's line "Gentoo EAC is Boot…".

4. Remove its files:

   ```sh
   doas rm -r /boot/EFI/cachyos-eac /boot/loader/entries/gentoo-eac.conf /var/lib/eac-gentoo /usr/share/cachyos-eac
   ```

   ```sh
   doas sh -c 'rm -r /usr/lib/modules/*-cachyos-eac /boot/bzImage-9999-eac-*'
   ```

5. Let the driver move again, and update:

   ```sh
   doas rm /etc/portage/package.mask/eac-nvidia /etc/portage/package.accept_keywords/eac-nvidia
   ```

   Then `bunny update`. It may put Gentoo's older, stable driver back: that's
   fine.

**Check:** `bunny status` is all ✓, and `doas efibootmgr` no longer lists
"Gentoo EAC".

## Who made this possible

Bunny Linux didn't solve this. We followed other people's work, step by
step, tested it on a Bunny Linux laptop and wrote down what we had to do
differently. The credit is theirs:

- **firesand**, for
  [Gentoo-EAC-v2-Fortnite](https://github.com/firesand/Gentoo-EAC-v2-Fortnite):
  the scripts on this page, and the helper that starts Epic's service on
  OpenRC.
- **The CachyOS team**, for the signed kernel, NVIDIA's modules for it, the
  signed boot manager and
  [their guide](https://wiki.cachyos.org/configuration/easy_anti_cheat/).
- **rizitis**, who made the same thing work on Slackware and
  [found why the game closed](https://github.com/nater1983/Gentoo-EAC-v2-Fortnite/pull/3)
  when leaving a match. We had looked in the wrong places.
- **The people firesand thanks:**
  [EACv2-Void-Linux](https://github.com/kawaiiepic/EACv2-Void-Linux) for the
  idea of starting Epic's service without systemd,
  [cachy-arch](https://github.com/vylness/cachy-arch) and
  [chaotic-cx/nyx](https://github.com/chaotic-cx/nyx/pull/4034) for the same
  approach on Arch Linux and NixOS, and the person on r/Gentoo who first
  reported Fortnite running on Gentoo with OpenRC.
- **Epic Games**, for bringing Fortnite to Linux.

None of them are part of Bunny Linux or answer for this page. If something
here is wrong, [tell us](https://github.com/bunny-linux/bunny-linux/issues),
not them.

The project's own page goes deeper (controllers, a small window for updates):
[Gentoo-EAC-v2-Fortnite](https://github.com/firesand/Gentoo-EAC-v2-Fortnite).
CachyOS's: [Easy Anti-Cheat](https://wiki.cachyos.org/configuration/easy_anti_cheat/).

Written against bunny 0.3.0. Followed on one laptop on December 27, 2026,
step 9 and Heroic on the same one on December 28, and the memory limit and
the countdown on December 29.
