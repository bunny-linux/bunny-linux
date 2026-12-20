# Install Bunny Linux

<!-- For editors: every sh block on this page has a "vm-test" note like
this one, saying where it runs. tests/vm/guide-install-run.sh runs the
live-usb and new-system blocks in a fresh VM, in order, with the answers
given here (docs/VM-TESTS.md, "A Guide page, run as written"). A new sh
block needs a note too, or that test fails. -->

This page takes you from a blank computer to a working Bunny Linux: a
terminal, your account, encryption, and undo. A desktop is the
[next step](after-installing.md).

> **New:** the live USB and `bunny install` are new. If something on this
> page is unclear or doesn't match what you see, please
> [send a report](helping-test.md). That's exactly what's being tested.

## What you need

- A 64-bit (x86-64) computer that starts in **UEFI** mode. Almost every
  computer from the last ten years does.
- A USB drive of 1 GB or more (the image is about 850 MB). It's erased.
- A disk of at least 20 GB for Bunny Linux. **The whole disk is erased**
  (to keep another system on it, see
  [installing onto your own partitions](../reference/install.md#installing-onto-your-own-partitions)).
- The internet, by cable or Wi-Fi. The system is downloaded while it
  installs.
- About 30 minutes.

> **Try it in a virtual machine first** if you can:
> `tools/bunny-vm.sh run bunny-linux-<version>-x86_64.iso` from the
> repository. See [Testing Bunny Linux in a virtual machine](../reference/testing-in-a-vm.md).

## 1. Download the USB image

**On the computer you use now** (any system with a web browser):

Get **Bunny Linux 0.1 alpha** from the
[Releases page](https://github.com/bunny-linux/bunny-linux/releases/latest):
`bunny-linux-0.1-alpha-x86_64.iso`. It's an alpha: try it in a VM or on a
spare computer before one you depend on. (The
[Preview](https://github.com/bunny-linux/bunny-linux/releases/tag/preview) is
the newest image between releases, rebuilt whenever a change touches it, for
testing what's coming next.) Download the `.iso` file and the `.sha256` file next to it.
Releases are named after Bunny Linux's version
(`bunny-linux-0.1-alpha-x86_64.iso`), previews after the day they were built
(`bunny-linux-preview-2026-12-12-x86_64.iso`), so several on one USB stick
(with Ventoy, say) are easy to tell apart; the live system says the same
(`cat /etc/os-release`).
Check that the download is complete:

<!-- vm-test: not-run | why: on the computer you use now, not the live USB -->
```sh
sha256sum -c bunny-linux-*.iso.sha256
```

It should say `OK`.

**Check that it really comes from Bunny Linux (recommended).** The checksum
only proves the file isn't damaged: someone who could swap the ISO could swap
the checksum next to it too. So every image is also **signed** when it's
built: GitHub records, in a public log, that this exact file was made by
Bunny Linux's own build from a given commit. That record is called an
**attestation**. To check it you need GitHub's command-line tool, `gh`
(on Gentoo: `doas emerge --ask dev-util/github-cli`; on other distributions
it's usually the `gh` or `github-cli` package):

<!-- vm-test: not-run | why: on the computer you use now; it needs a GitHub sign-in -->
```sh
gh attestation verify bunny-linux-*.iso --repo bunny-linux/bunny-linux
```

You should see `✓ Verification succeeded!`, followed by the commit and the
workflow (`.github/workflows/iso.yml`) that built it. If it says the
verification failed or found no attestation, don't use that file: download it
again from the [Releases page](https://github.com/bunny-linux/bunny-linux/releases),
and if it still fails, [tell us privately](https://github.com/bunny-linux/bunny-linux/security/advisories/new).

Images are signed from December 15, 2026 on (the Preview first, then every
release from 0.2). The 0.1 alpha came out before that, so for it only the
checksum exists. `gh` asks you to sign in to GitHub the first time
(`gh auth login`); the check itself sends nothing but the file's checksum.

## 2. Write it to the USB drive

**On the computer you use now.** On Linux: find the USB drive's name with `lsblk` (it's the one the size of
your USB drive, like `sdb`). Then, with your USB drive's name instead of `sdX`:

<!-- vm-test: not-run | why: on the computer you use now; it erases a USB drive -->
```sh
doas dd if=bunny-linux-<version>-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Use `sudo` instead of `doas` if that's what you have. Double-check the name:
`dd` erases whatever disk you give it.

**On Windows or macOS:** use [Fedora Media Writer](https://github.com/FedoraQt/MediaWriter/releases)
or [balenaEtcher](https://etcher.balena.io): pick the `.iso` and the USB drive,
then write. (With Rufus, choose **DD image mode** when it asks.)

## 3. Start the computer from the USB drive

1. **Turn off Secure Boot** in the computer's firmware settings (often under
   "Security" or "Boot"). The USB isn't signed by Microsoft yet, so it won't
   start with Secure Boot on. Keeping Secure Boot on with Bunny Linux is
   planned.
2. **On Intel laptops, turn off VMD** if the firmware has it ("VMD
   Controller", sometimes under "Intel RST" or the storage settings; Asus
   laptops have it on). With VMD on, Linux reaches the NVMe disk through an
   extra layer that makes it slow, or doesn't find it at all. Windows on the
   same disk may need its storage driver changed first; look that up before
   switching it off on a computer you dual-boot.
3. Plug in the USB drive, start the computer and open its **boot menu**. The key
   is often F12, F11, F8 or Esc, shown briefly at start-up.
4. Pick the USB entry that starts with **UEFI**.

A menu appears and starts its first entry, **Install Bunny Linux**, by
itself after 5 seconds. It starts quietly: only errors are shown on the
way. To watch every start-up message instead (handy when something doesn't
start), pick **Bunny Linux live USB (show start-up messages)** in that menu.
A minute later you're at the live USB's terminal.

The whole menu, and when to pick each entry:

| Entry | What it does |
|---|---|
| **Install Bunny Linux** | Starts quietly and runs from the USB drive. The one to pick if you're not sure. |
| **Bunny Linux live USB (show start-up messages)** | The same, but shows every start-up message. Pick it when something doesn't start, to see where it stops. |
| **Bunny Linux live USB (run from memory)** | Copies the whole image (about 900 MB) into memory first, so you can **pull the USB drive out** once you're at the terminal and use the port for something else. It takes a little longer to start, and those 900 MB stay in use while the live USB runs. |
| **Restart into the computer's firmware settings** | Opens the firmware's setup screen (for Secure Boot, VMD or the boot order) instead of starting Linux. |

Keep the USB drive plugged in until the install is done: Bunny Linux runs from
it, unless you picked **run from memory**. If it comes out, the console says
"The USB drive was removed": put it back and restart the computer. The live
USB also has `lspci` and `lsusb`, to see what hardware Linux finds.

> **If you see this:** a menu entry cut off at the edge of the screen, ending
> in the middle of a word. That's the run-from-memory entry on earlier USB
> images, 0.1 and 0.2 (it was called "load everything into memory, then the
> USB can be removed"); it works the same, only its name didn't fit the screen. To
> check which image you have, look at `bunny-live.txt` on the USB drive, or
> run `cat /etc/bunny-live` on the live USB.

Everything happens in the terminal: you get online with `bunny wifi` (or a
cable), then run `bunny install`. (A graphical installer comes back in a
later version, once it's finished and can join Wi-Fi itself.) You start at
a welcome:

```
  Bunny Linux  ·  live USB

  This is a small Bunny Linux system running from the USB drive. Nothing on
  this computer has been changed.
  …
```

Under it, "Checking the connection…" waits up to about 15 seconds for the
network, then says one of:

- **✓ You're online.** Skip to step 5.
- **✗ Not online yet.** Connect first (step 4).
- **✗ Connected to a network, but it doesn't reach the internet.** Often a
  network that wants a sign-in page first; use another one.
- **⚠ Online, but names don't work.** The internet answers, but names like
  `distfiles.gentoo.org` can't be looked up (DNS), so downloads would fail.
  It's often just a few seconds late; if it stays, the message shows a line
  that uses a public name server.

Nothing on the computer changes until you confirm the install in step 6.
Type `welcome` any time to see the welcome again and check the connection
again.

## 4. Get online

**On the live USB.** Cable: plug it in. It connects by itself in a few seconds.

**Wi-Fi:**

<!-- vm-test: not-run | why: the test VM is online by cable and has no Wi-Fi -->
```sh
bunny wifi
```

It lists the networks it can see, strongest first:

```text
Looking for Wi-Fi networks on wlan0…

   1. Home-5G     ████  secured
   2. Café Wi-Fi  ██░░  open

Which one? [1]
Show the password as you type? [y/N]
Password for Home-5G:
Connecting to Home-5G…
✓ Connected to Home-5G.
```

The blocks are the signal: four for the strongest. (In a terminal on a
desktop, `bunny wifi` draws them as rising bars, `▂▄▆█`; the plain screen's
font has no such shapes.) Type the number (Enter picks the first). In a busy place, like an
apartment building, bunny shows only the 10 strongest networks, then a line
saying how many it found:

```text
   9. Cafe-Guest  ██░░  open
  10. Office      █░░░  secured

  Type m for more (32 networks).

Which one? [1]
```

Type `m` to see all of them, numbered the same way. Any number works even
before that (they're numbered by signal over the whole list), so `14` picks
the 14th strongest whether it's shown or not. Then bunny asks whether to show
the password as you type it: Enter keeps it hidden, `y` shows it (handy for
a long password, if nobody's looking over your shoulder). If the connection
fails, which usually means a typo in the password, bunny offers to let you
type it again, showing it this time:

```text
✗ Couldn't connect to Home-5G: the password may be wrong, or the network is too far away.
Type the password again, showing it this time? [Y/n]
```

The installed system remembers this network and connects to it
by itself at its first start. (Prefer iwd's own tool? `iwctl station wlan0
connect "Network name"` still works.)

Check:

<!-- vm-test: not-run | why: welcome is only on the live USB image; the test VM is plain Gentoo -->
```sh
welcome
```

It ends with "✓ You're online." when you are.

### Optional: carry on from another computer (SSH)

Typing a config into nano on the new computer is slow. You can do the rest
from another computer instead, over **SSH** (a remote terminal), and copy and
paste there: commands from this Guide, or a config you keep on that computer.

**On the new computer**, give the USB's `root` account a password (it has
none, and SSH won't log in without one), let root log in with it, and start
the SSH server:

<!-- vm-test: not-run | why: an optional step that asks for a password; SSH has its own test (guide-ssh-install) -->
```sh
passwd
```

<!-- vm-test: not-run | why: optional; it would change the test VM's own SSH server -->
```sh
echo 'PermitRootLogin yes' >> /etc/ssh/sshd_config
```

<!-- vm-test: not-run | why: optional; the test VM's SSH server is already running -->
```sh
rc-service sshd start
```

You should see `* Starting sshd ... [ ok ]`. Then find its address:

<!-- vm-test: not-run | why: optional; the test VM has no wlan0 -->
```sh
ip -br addr show wlan0
```

(`eth0`, or whatever `ip -br addr` lists, on a cable.) The address is the
number before the `/`, like `192.168.1.42`.

**On the other computer:**

<!-- vm-test: not-run | why: on the other computer -->
```sh
ssh root@192.168.1.42
```

Answer `yes` to the question about the fingerprint, then type the password.
You get the USB's `bunny-live #` prompt, and copy and paste work like in any
terminal.

> **If you see this:** `WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!`
> Your computer remembers a different system at that address (often the one
> this computer had before, or an earlier start of the USB, which makes a
> new key each time). You just started SSH yourself, so the new key is
> right. Forget the old one, then connect again:
>
> <!-- vm-test: not-run | why: on the other computer, only when it warns -->
> ```sh
> ssh-keygen -R 192.168.1.42
> ```
>
> You'll see it once more after installing, since the installed system has
> its own key; run the same line then.

> **If you see this:** `'xterm-foot': unknown terminal type` (or `clear`,
> nano or `bunny` acting strangely). Your terminal told the USB its name,
> and the USB doesn't know it. It knows kitty's; for any other (foot,
> Alacritty, WezTerm, Ghostty…), use a name every system knows, for this
> session:
>
> <!-- vm-test: not-run | why: only with a terminal the USB doesn't know -->
> ```sh
> export TERM=xterm-256color
> ```

**Run the install itself on the new computer, not over SSH.** Write and
check your config over SSH (step 5 and [Or: write your config first](#or-write-your-config-first)),
but type the `bunny install` that really installs on the new computer's own
keyboard: it runs for a long time (all night if it compiles everything), and
if the SSH connection drops (the other computer sleeps, the Wi-Fi blinks),
the install stops halfway. The files you made are on the new computer
already, so nothing needs copying.

**To keep a copy of your config** on the other computer (the USB forgets
everything when it restarts), from a second terminal there:

<!-- vm-test: not-run | why: on the other computer -->
```sh
scp root@192.168.1.42:bunny.toml ~/
```

The root password and the SSH setting only last until the USB restarts:
nothing on it is saved.

## 5. See what will happen (optional)

**On the live USB:**

<!-- vm-test: live-usb | answers: Enter, you, laptop, Enter, Enter, Enter, Enter | expect: ==> Partitioning | expect: Dry run finished. Nothing was changed. -->
```sh
bunny install --dry-run
```

This goes through every question (except the password: nothing is
encrypted and no account is made) and then lists each step and what it
does, without changing anything. It's a good way to see what's coming:

```
==> Partitioning /dev/nvme0n1
    Erases /dev/nvme0n1's partition table and makes two partitions: EFI (2 GB),
    which the computer starts from, and the rest for Bunny Linux.

==> Encrypting the disk (LUKS2)
    Encrypts the Bunny Linux partition with your password, then unlocks
    it so the install can write to it.
```

To see the exact commands and files instead, add `--verbose`:
`bunny install --dry-run --verbose`.

## 6. Install

**On the live USB:**

<!-- vm-test: live-usb | answers: n, n, Enter, <disk>, you, laptop, Enter, Enter, Enter, Enter, <password>, <password> | adds: --ssh | expect: ✓ Bunny Linux is installed on | why: n and n (no encryption) because the runner can't type the disk's password when the installed system starts; --ssh so the runner can log in to it -->
```sh
bunny install
```

bunny asks a few things, one at a time:

1. **Which disk.** It lists the disks with their size and model, and leaves
   out ones it can't use (the USB drive, for one) with the reason. With only
   one disk, it picks that one.

   If the USB drive is the only disk it finds, it stops and says so:

   ```text
   ✗ There's no disk Bunny Linux can be installed on.
     The USB drive you started from is left out on purpose, and no other
     disk was found. Check that the computer's disk is fitted, and that it's
     turned on in the firmware settings (BIOS/UEFI). On many laptops an NVMe
     disk only shows up when the storage mode ("SATA Operation") is AHCI,
     not RAID or Intel RST. Then run lsblk to see which disks Linux finds.
   ```

   Nothing was changed. After fixing the firmware setting, start from the
   stick again and run `lsblk`: the computer's disk (like `nvme0n1` or
   `sda`) should be in the list.
2. **Use the recommended setup?** Press Enter for yes: the disk encrypted
   (if the computer is lost or stolen, nobody can read your files without
   the password) and swap compressed in memory (zram), so the computer
   slows down instead of closing apps when memory runs out. Type `n` to
   choose instead:
   - **Encrypt the disk?** Recommended: yes.
   - **Swap:** Enter for zram; a size like `8G` for zram plus a swap file
     on disk (encrypted with the system); `hibernate` for a swap file big
     enough to sleep to disk (bunny sizes it from your memory); or `none`.
3. **What will be erased, and what you'll get.** Every partition on the
   disk (like "NTFS (Windows)"), then the new layout in plain words, and
   which disks aren't touched. If you chose anything besides the
   recommended answers, bunny also shows the same choices as options
   (like `bunny install --swap 8G`), to install the same way on another
   computer.
4. **Confirm by typing the disk's name** (like `nvme0n1`). Anything else
   stops here, and nothing is changed.
5. **Your user name**, in lowercase (like `you`). Names that are already a
   command or part of the system, like `sudo`, `doas`, `root` or `wheel`,
   are refused with the reason; pick another and type it again.
6. **A name for this computer** (like `laptop`).
7. **Your time zone**, like `America/Toronto` or `Europe/London` (Enter for
   UTC).
8. **Your keyboard layout**, like `us`, `uk`, `de` or `fr` (Enter for `us`).
9. **Which software may be installed.** Enter (2) for free software and
   firmware, which most hardware needs. 1 is free software only (some Wi-Fi
   cards and graphics won't work), 3 is everything, including programs like
   NVIDIA's driver, Steam and Spotify. See
   [Licences](../tasks/licences.md); it's one line to change later.
10. **How programs are installed.** Enter (1) downloads Gentoo's ready-made
    programs: the install takes minutes. 2 compiles everything on this
    computer, tuned to its CPU: the install takes hours (a kernel and a
    compiler included), and so do big updates later. Switching later is one
    line in this computer's settings (see
    [How programs are built](../tasks/compiling.md)).
11. **A password**, typed twice. It's for your account **and** for unlocking
   the disk each time the computer starts, so pick one you'll remember. If
   it's lost, the disk can't be read. A long one is safest: a few words
   together is easy to remember and hard to guess. If it's under 8
   characters, bunny says so; type it again to keep it anyway, or press
   Enter to choose another.

Then it works for 15 to 30 minutes, depending on your internet (with
"compile everything", several hours, depending on the computer). You'll see
each step: partitioning, encrypting, downloading Gentoo's base system,
installing packages, the boot menu, your account, and last, applying your
config. Each step is one heading and one line when it's done:

```
==> Partitioning /dev/nvme0n1
  ✓ Done

==> Encrypting the disk (LUKS2)
  ✓ Done (3 s)
```

What the disk tools print along the way is kept in a log instead
(`/var/log/bunny/…-install.log`, copied into the new system too). To watch
all of it as it happens, use `bunny install --verbose`. It ends with:

```
✓ Bunny Linux is installed on /dev/nvme0n1.
```

If a step fails, bunny says which and why, puts the disk back to a state
where you can simply run `bunny install` again, and changes nothing else.
The most common cause is the network dropping.

**To stop it yourself, press Ctrl+C once.** bunny stops what's running in
the new system, unmounts it and locks the disk again (this takes a few
seconds; pressing Ctrl+C again doesn't hurry it), then says:

```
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
> <!-- vm-test: not-run | why: only after an install that didn't stop cleanly -->
> ```sh
> umount --recursive /mnt/bunny
> cryptsetup close bunny-root
> ```

> **If you see this:** `it's in use (mounted at /mnt/bunny/boot)` next to
> your disk in the list, after an install that was stopped. USB images from
> before December 18, 2026 left the new system mounted after Ctrl+C. Run
> the two commands above (or restart), then `bunny install` again.

Under "Checking the download", bunny shows which key signed Gentoo's base
system: `Signed by Gentoo's release key 13EB BDBE …`. That's Gentoo's own
signature, checked with the key on the USB, so a mirror can't hand you a
changed system. How it works, and what each refusal means:
[Gentoo's signature](../reference/install.md#gentoos-signature).

> **If you see this:** `didn't pass Gentoo's signature check, so it wasn't
> used.` The download didn't come out as Gentoo signed it. Nothing was
> unpacked. Run `bunny install` again; it downloads a fresh copy. If it
> happens again, the line under it says why (an old USB image with expired
> keys is the likeliest: download the latest one, step 1).

> **If you see this:** `dracut[E]: Module 'btrfs' cannot be installed.`,
> then `Kernel install failed, please fix the problems and run emerge
> --config`, near the end of a "compile everything" install. USB images
> from before December 16, 2026 could install the kernel before the btrfs
> tools its startup image needs. Download the latest USB image (step 1),
> write it to the USB drive again and run `bunny install` again. The disk
> is set up from the start, so the compiling starts over too.

### Or: write your config first

If you'd rather see and change everything before the install starts, like
NixOS's `configuration.nix`, write the config first. **On the live USB**
(nothing is erased):

<!-- vm-test: not-run | why: the other way to install; tests/vm/config-first-install.sh covers it -->
```sh
bunny install --new-config bunny.toml
```

It asks your user name, the computer's name, which software may be
installed and how programs are installed, writes `bunny.toml`, and opens it
in nano (`--editor vim` for vim). Change what you like, save and close:
bunny checks it. Then see what the install will do:

<!-- vm-test: not-run | why: the other way to install -->
```sh
bunny install --dry-run --config bunny.toml
```

and install from it:

<!-- vm-test: not-run | why: the other way to install -->
```sh
bunny install --config bunny.toml
```

The install follows the file from the very first package: which licences,
compiling everything (and with which compiler options), and the kernel.
`bunny install --edit` does the same in one go: it opens the config right
after the questions, before anything is installed.

Options answer those questions ahead of time, so they aren't asked (all of
them are in [bunny install, in detail](../reference/install.md)):

| Option | What it does |
|---|---|
| `--swap 8G` | A swap file on disk too (8 GB here). |
| `--no-zram` | No compressed swap in memory. |
| `--hibernate` | Set up hibernation (a swapfile as big as your memory). |
| `--no-encrypt` | Don't encrypt the disk. Anyone with the computer can then read it. |
| `--licenses free` | Free software only (`firmware`, the default, adds firmware; `all` accepts everything). |
| `--compile-all` | Compile everything on this computer instead of downloading ready-made programs. |
| `--home-disk sda` | Keep `/home` on a second disk (erased too, unlocked with the same password). |
| `--edit` | Change the config before anything is installed. |
| `--new-config bunny.toml` | Write the config first and stop (see above). |
| `--config github:you/my-system` | Install from your own config instead. |

## 7. Restart

**On the live USB:**

<!-- vm-test: restart -->
```sh
reboot
```

Take out the USB drive when the screen goes dark. Then:

1. A short boot menu ("Bunny Linux"), which starts by itself.
2. **Type your password** to unlock the disk.
3. Log in with your user name and the same password.

## 8. Check that everything's in order

**On your new system, as your user:**

<!-- vm-test: new-system | expect: ✓ Config | expect: ✓ Versions -->
```sh
bunny status
```

```
✓ Config        the system matches your config
✓ Versions      all … packages match bunny.lock
…
```

Your system is described by `/etc/bunny/bunny.toml`, and it's already
applied. Have a look:

<!-- vm-test: new-system | expect: [system] -->
```sh
less /etc/bunny/bunny.toml
```

Next: [What to do first](after-installing.md).
