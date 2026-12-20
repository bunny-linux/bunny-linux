# Make the install USB drive

*For anyone about to install Bunny Linux who doesn't have the USB drive
yet. Before this: [What you need](installing.md#what-you-need). After this:
[Start the computer from the USB drive](installing.md#2-start-the-computer-from-the-usb-drive).*

At the end of this page you have a USB drive that starts Bunny Linux's live
system, made from an image you've checked is complete and really comes from
Bunny Linux. It takes about 10 minutes, most of it the download.

**On the computer you use now** (any Linux, Windows or macOS with a web
browser), in short:

```sh
sha256sum -c bunny-linux-*.iso.sha256
```

```sh
gh attestation verify bunny-linux-*.iso --repo bunny-linux/bunny-linux
```

```sh
lsblk
```

```sh
doas dd if=bunny-linux-<version>-x86_64.iso of=/dev/<your USB drive> bs=4M status=progress oflag=sync
```

Each step, what it does and what you should see, is below.

> **Warning:** writing the image **erases the whole USB drive**. Copy off
> anything on it you want to keep first.

## 1. Download the image

Get **Bunny Linux 0.1 alpha** from the
[Releases page](https://github.com/bunny-linux/bunny-linux/releases/latest):
`bunny-linux-0.1-alpha-x86_64.iso`. Download the `.iso` file **and** the
`.sha256` file next to it, into the same folder.

> **Warning:** it's an alpha. Try it in a virtual machine or on a spare
> computer before one you depend on
> ([Testing Bunny Linux in a virtual machine](../reference/testing-in-a-vm.md)).

The [Preview](https://github.com/bunny-linux/bunny-linux/releases/tag/preview)
is the newest image between releases, rebuilt whenever a change touches it,
for testing what's coming next. Releases are named after Bunny Linux's
version (`bunny-linux-0.1-alpha-x86_64.iso`), previews after the day they
were built (`bunny-linux-preview-<date>-x86_64.iso`), so several on one USB
stick (with Ventoy, say) are easy to tell apart. The live system says the
same: `cat /etc/os-release`.

## 2. Check the download is complete

In the folder you downloaded to:

```sh
sha256sum -c bunny-linux-*.iso.sha256
```

It should say `bunny-linux-0.1-alpha-x86_64.iso: OK`.

**Why:** a **checksum** is a long number worked out from every byte of the
file. If one byte got lost or changed on the way, the number doesn't match
and `sha256sum` says `FAILED`. Then download the `.iso` again.

## 3. Check it really comes from Bunny Linux (recommended)

The checksum only proves the file isn't damaged: someone who could swap the
image could swap the checksum next to it too. So every image is also
**signed** when it's built: GitHub records, in a public log, that this exact
file was made by Bunny Linux's own build from a given commit. That record is
called an **attestation**.

To check it you need GitHub's command-line tool, `gh` (on Gentoo or Bunny
Linux: `doas emerge --ask dev-util/github-cli`; on other distributions it's
usually the `gh` or `github-cli` package). Then:

```sh
gh attestation verify bunny-linux-*.iso --repo bunny-linux/bunny-linux
```

You should see `✓ Verification succeeded!`, followed by the commit and the
workflow (`.github/workflows/iso.yml`) that built it.

> **If you see this:** the verification failed, or found no attestation.
> Don't use that file. Download it again from the
> [Releases page](https://github.com/bunny-linux/bunny-linux/releases), and
> if it still fails,
> [tell us privately](https://github.com/bunny-linux/bunny-linux/security/advisories/new).

**What skipping it costs:** nothing breaks, but you're trusting that nobody
swapped the image and its checksum together, on the website or on the way.

**What it can't do:** images are signed from December 15, 2026 on (the
Preview first, then every release from 0.2). The 0.1 alpha came out before
that, so for it only the checksum exists, and this check says it found no
attestation. `gh` asks you to sign in to GitHub the first time
(`gh auth login`); the check itself sends nothing but the file's checksum.

## 4. Write it to the USB drive

### On Linux

Plug in the USB drive, then list the disks:

```sh
lsblk
```

The USB drive is the one the size of your USB drive, like `sdb` (not a
partition like `sdb1`, and not your computer's own disk, which is often
`nvme0n1` or `sda`). Write the image to it, with your downloaded file's
name in place of `bunny-linux-<version>-x86_64.iso` and the USB drive's
name from `lsblk` in place of `<your USB drive>`:

```sh
doas dd if=bunny-linux-<version>-x86_64.iso of=/dev/<your USB drive> bs=4M status=progress oflag=sync
```

Use `sudo` instead of `doas` if that's what your current system has. It
shows how much it has copied, and ends with a line like
`… bytes (850 MB, 811 MiB) copied, …`. When the prompt comes back, it's done.

> **Warning:** double-check the name. `dd` erases whatever disk you give it,
> without asking, including your computer's own disk.

### On Windows or macOS

Use [Fedora Media Writer](https://github.com/FedoraQt/MediaWriter/releases)
or [balenaEtcher](https://etcher.balena.io): pick the `.iso` and the USB
drive, then write. With Rufus, choose **DD image mode** when it asks
(the other mode makes a USB drive that doesn't start).

### With Ventoy

[Ventoy](https://www.ventoy.net) keeps several images on one USB drive:
copy the `.iso` onto it like any file. It works with Bunny Linux's image;
pick it in Ventoy's menu when the computer starts.

## Check that it worked

Unplug the USB drive and plug it back in. On Linux:

```sh
lsblk -o NAME,SIZE,LABEL
```

The USB drive's line now shows the label `BUNNY` (the image's name for
itself). On Windows or macOS, a drive called `BUNNY` shows up with a
`bunny-live.txt` file on it, which names the image: handy later, to check
which image a USB drive holds.

> **If you see this:** Windows says the drive needs to be formatted before
> you can use it. Choose **Cancel**: Windows can't read part of the image,
> and formatting would erase it. The USB drive is fine.

Next: [Start the computer from the USB drive](installing.md#2-start-the-computer-from-the-usb-drive).

*Last checked with bunny 0.2.0.*
