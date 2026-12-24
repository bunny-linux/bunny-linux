# Install Bunny Linux

*For anyone putting Bunny Linux on a computer from the live USB. Before
this: [The big idea](the-big-idea.md). After this: [What to do
first](after-installing.md).*

<!-- For editors: every sh block on this page has a "vm-test" note like
this one, saying where it runs. tests/vm/guide-install-run.sh runs the
live-usb and new-system blocks in a fresh VM, in order, with the answers
given here (docs/VM-TESTS.md, "A Guide page, run as written"). A new sh
block needs a note too, or that test fails. -->

This page takes you from a blank computer to a working Bunny Linux: a
terminal, your account, encryption, and undo. A desktop is the
[next step](after-installing.md). It's the one main path, in seven steps;
the other ways (installing from another computer, writing your config
first) and what to do when something goes wrong are pages of their own,
linked where they fit.

> **New:** the live USB and `bunny install` are new. If something on this
> page is unclear or doesn't match what you see, please
> [send a report](helping-test.md). That's exactly what's being tested.

**On the live USB**, once it has started, the whole install is:

<!-- vm-test: not-run | why: the summary; each step below runs it -->
```sh
bunny wifi
```

<!-- vm-test: not-run | why: the summary; each step below runs it -->
```sh
bunny install
```

<!-- vm-test: not-run | why: the summary; each step below runs it -->
```sh
reboot
```

and, on your new system, as your user:

<!-- vm-test: not-run | why: the summary; each step below runs it -->
```sh
bunny status
```

Each step, what it does and what you should see, is below.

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

## 1. Make the USB drive

**On the computer you use now:** download the image, check it, and write it
to the USB drive. That's a page of its own, with a recipe for Linux, for
Windows and macOS, and for Ventoy:
**[Make the install USB drive](making-the-usb.md)**.

Already have a Bunny Linux USB drive? Check it's a recent image: plug it
into any computer and open `bunny-live.txt` on it, which names the image and
the day it was built. Older images have problems newer ones fix (see
[If the install goes wrong](install-problems.md)).

## 2. Start the computer from the USB drive

**On the new computer**, in its firmware settings and boot menu:

1. **Turn off Secure Boot** in the computer's firmware settings (often under
   "Security" or "Boot"). The USB isn't signed by Microsoft yet, so it won't
   start with Secure Boot on. Keeping Secure Boot on with Bunny Linux is
   planned (you can turn it back on with your own keys after installing:
   [Secure Boot](../tasks/secure-boot.md)).
2. **On Intel laptops, turn off VMD** if the firmware has it ("VMD
   Controller", sometimes under "Intel RST" or the storage settings; Asus
   laptops have it on). With VMD on, Linux reaches the NVMe disk through an
   extra layer that makes it slow, or doesn't find it at all.
3. Plug in the USB drive, start the computer and open its **boot menu**. The key
   is often F12, F11, F8 or Esc, shown briefly at start-up.
4. Pick the USB entry that starts with **UEFI**.

> **Warning:** Windows on the same disk may need its storage driver changed
> before VMD is turned off, or it won't start. Look that up before
> switching VMD off on a computer you dual-boot.

A menu appears and starts its first entry, **Install Bunny Linux**, by
itself after 5 seconds. It starts quietly: only errors are shown on the
way. A minute later you're at the live USB's terminal.

The whole menu, and when to pick each entry:

| Entry | What it does |
|---|---|
| **Install Bunny Linux** | Starts quietly and runs from the USB drive. The one to pick if you're not sure. |
| **Bunny Linux live USB (show start-up messages)** | The same, but shows every start-up message. Pick it when something doesn't start, to see where it stops. |
| **Bunny Linux live USB (run from memory)** | Copies the whole image (about 900 MB) into memory first, so you can **pull the USB drive out** once you're at the terminal and use the port for something else. It takes a little longer to start (from a few seconds to a few minutes, depending on the USB stick), and shows how far the copy is: `Copying Bunny Linux into memory... 40% (360 of 900 MB)`. Those 900 MB stay in use while the live USB runs, so it needs about 2 GB of memory in all. |
| **Restart into the computer's firmware settings** | Opens the firmware's setup screen (for Secure Boot, VMD or the boot order) instead of starting Linux. |

Keep the USB drive plugged in until the install is done: Bunny Linux runs from
it, unless you picked **run from memory**. The live USB also has `lspci` and
`lsusb`, to see what hardware Linux finds.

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
network, then says **✓ You're online.** (skip to step 4) or **✗ Not online
yet.** (connect first, step 3). Anything else, like "doesn't reach the
internet" or "names don't work", is explained in
[If the install goes wrong](install-problems.md#getting-online).

Nothing on the computer changes until you confirm the install in step 5.
Type `welcome` any time to see the welcome again and check the connection
again.

Didn't get here (the old system started, a black screen, a message)? See
[If the install goes wrong: starting from the USB drive](install-problems.md#starting-from-the-usb-drive).

## 3. Get online

**On the live USB.**

**Cable:** plug it in. It connects by itself in a few seconds.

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
✓ Connected to Home-5G, and online.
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
type it again, showing it this time.

After joining, bunny waits until the computer is really online: the router
has given it an address, and a name (`distfiles.gentoo.org`) looks up. That
usually takes a second or two; if it takes longer, bunny says
`Waiting until this computer is online (up to 20 seconds)…` first. "and
online" at the end means both worked. A line starting with `⚠ Joined`
instead means one of them didn't:
[If the install goes wrong: getting online](install-problems.md#getting-online)
says what each one means.

The installed system remembers this network and connects to it
by itself at its first start. (Prefer iwd's own tool? `iwctl station wlan0
connect "<network name>"` still works.)

Check:

<!-- vm-test: not-run | why: welcome is only on the live USB image; the test VM is plain Gentoo -->
```sh
welcome
```

It ends with "✓ You're online." when you are.

**Rather type on the computer you already use?** You can carry on from
there over SSH and paste commands and your config:
[Install from another computer (SSH)](install-over-ssh.md). Skipping it
costs nothing but typing; the install itself runs here either way.

## 4. See what will happen (optional)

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

It ends with `✓ Dry run finished. Nothing was changed.` To see the exact
commands and files instead, add `--verbose`:
`bunny install --dry-run --verbose`.

**What skipping it costs:** nothing; step 5 shows what will be erased and
asks you to confirm before it changes anything. The dry run only lets you
see every step first, without having to stop halfway.

## 5. Install

**On the live USB:**

<!-- vm-test: live-usb | answers: n, n, Enter, <disk>, you, laptop, Enter, Enter, Enter, Enter, <password>, <password> | adds: --ssh | expect: ✓ Bunny Linux is installed on | why: n and n (no encryption) because the runner can't type the disk's password when the installed system starts; --ssh so the runner can log in to it -->
```sh
bunny install
```

bunny asks a few things, one at a time:

1. **Which disk.** It lists the disks with their size and model, and leaves
   out ones it can't use (the USB drive, for one) with the reason. With only
   one disk, it picks that one. (No disk at all? See
   [Choosing the disk](install-problems.md#choosing-the-disk).)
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

Under "Checking the download", bunny shows which key signed Gentoo's base
system: `Signed by Gentoo's release key 13EB BDBE …`. That's Gentoo's own
signature, checked with the key on the USB, so a mirror can't hand you a
changed system ([how it works](../reference/install.md#gentoos-signature)).

What the disk tools print along the way is kept in a log instead
(`/var/log/bunny/…-install.log`, copied into the new system too). To watch
all of it as it happens, use `bunny install --verbose`. It ends with:

```
✓ Bunny Linux is installed on /dev/nvme0n1.
```

**If a step fails**, bunny says which and why, puts the disk back to a state
where you can simply run `bunny install` again, and changes nothing else.
The most common cause is the network dropping. **To stop it yourself,
press Ctrl+C once**: bunny puts everything away and says how to carry on.
Every message, and what to do about it:
[If the install goes wrong: while it installs](install-problems.md#while-it-installs).

**Want to see and change the whole config before anything is installed**,
like NixOS's `configuration.nix`? Use
[Write your config before installing](config-first.md) instead of this
step. Skipping it costs nothing you can't change later: the config this
step writes can be edited and applied afterwards (it only means a second
round of building for big changes, like compiling everything).

## 6. Restart

**On the live USB:**

<!-- vm-test: restart -->
```sh
reboot
```

Take out the USB drive when the screen goes dark. Then:

1. A short boot menu ("Bunny Linux"), which starts by itself.
2. **Type your password** to unlock the disk.
3. Log in with your user name and the same password.

## 7. Check that everything's in order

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

No line should start with ✗; what each line means is on
[Check that everything is in order](../tasks/status.md). Your system is
described by `/etc/bunny/bunny.toml`, and it's already applied. Have a look:

<!-- vm-test: new-system | expect: [system] -->
```sh
less /etc/bunny/bunny.toml
```

(`q` closes it.)

## What this page can't do yet

- **Keep another system on the same disk:** the main path erases the whole
  disk. Installing onto partitions you made yourself is in
  [bunny install, in detail](../reference/install.md#installing-onto-your-own-partitions).
- **Secure Boot during the install:** it has to be off to start the USB;
  after installing, [Secure Boot](../tasks/secure-boot.md) turns it back on
  with your own keys.
- **A graphical installer:** planned, once it can join Wi-Fi itself.
- **Installing without the internet:** not possible yet; everything is
  downloaded while it installs.

Next: [What to do first](after-installing.md).

*Last checked with bunny 0.2.0.*
