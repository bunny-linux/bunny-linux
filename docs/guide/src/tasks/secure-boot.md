# Secure Boot

*For anyone who wants their computer to start only a bootloader and kernel
signed with their own keys. Before this: [Install Bunny
Linux](../start/installing.md). After this: [Check that everything is in
order](status.md).*

Secure Boot is a firmware setting: the computer only starts programs signed
with a key it trusts. It stops a tampered bootloader or kernel from
starting.

Bunny Linux can turn it on with **your own keys**: keys made on your
computer, which never leave it. The live USB isn't signed, so you install
with Secure Boot off, then turn it on afterwards with the steps below.

> **New, tested in a VM, not on real computers yet.** Try it on a computer
> you can afford to fiddle with first. If a computer ever won't start with
> Secure Boot on, turning Secure Boot off in the firmware's settings always
> gets you back in, and nothing on the disk changes.

What works today, and what doesn't yet:

| | |
|---|---|
| GRUB (the default boot menu) | ✓ |
| Limine | not yet: `bunny switch` refuses, and says why. Limine's menu has to be locked into Limine itself; `bunny boot-menu` can do that now, but updates and undo can't keep it right yet. If you play Fortnite with the Guide's second start, you can sign Limine [by hand](fortnite.md#9-leave-secure-boot-on-limine-only), and bunny [keeps it signed](update.md#when-limine-itself-has-an-update) when Limine is updated |
| The newest kernel | ✓ signed with your key when it's installed, and on every update |
| A computer without a TPM (or with it turned off) | **not possible yet:** GRUB needs a TPM to start Linux with your own keys; `bunny secure-boot enroll` checks and refuses without one |
| The boot menu's "Undo the last change" entries | ✓ their kernel copies (in `/boot/bunny/files`) are signed with your key at every `bunny apply`. One made before your first `bunny apply` with `secure_boot = true` is signed then. Check: `doas sbctl verify` lists `/boot/bunny/files/vmlinuz-…` as signed |
| NVIDIA's driver | **Not tried with the steps on this page yet**, so be careful. bunny doesn't sign NVIDIA's driver, and a kernel that insists on signed drivers would leave you without graphics. Bunny Linux's kernels didn't insist when we tried: on one laptop (Limine, signed by hand) NVIDIA's driver loaded with Secure Boot on. |

## 1. See where it stands

First, check the computer has a TPM (a security chip most computers made
since about 2016 have; Windows 11 needs one):

```sh
ls /sys/class/tpm
```

You should see `tpm0`. If you see nothing, or `No such file or directory`,
the TPM is missing or turned off: look for "TPM", "fTPM", "PTT" or
"Security Chip" in the firmware's settings and turn it on. Without a TPM,
Secure Boot with your own keys isn't possible on Bunny Linux yet (why: see
[What it needs](#what-it-needs-and-why) at the bottom).

Then:

```sh
bunny status
```

Near the end there's a Secure Boot line:

```
· Secure Boot   off; the firmware is in Setup Mode, ready for your own keys
                To turn it on: `secure_boot = true` under [boot] in the host file, `bunny apply`, then `bunny secure-boot enroll` (the Guide's "Secure Boot" page).
```

What the line can say:

| It says | What it means |
|---|---|
| `off` | Secure Boot is switched off in the firmware, and the firmware has keys of its own (usually Microsoft's and the maker's). |
| `off; the firmware is in Setup Mode…` | Off, and the firmware has no platform key, so your own keys can be added. This is what step 3 needs. |
| `on` | The firmware only starts signed programs, but your certificate isn't in its list of trusted keys (something else signed Bunny Linux), or bunny couldn't check. When it couldn't, the line under it says so: run `doas bunny status` to check as root. |
| `on, with your own keys (sbctl)` | The firmware's list of trusted keys (`db`) has your certificate: bunny compared them. This is where you end up. It works as your user too, from a public copy of your certificate bunny keeps in `/var/lib/bunny/secure-boot/db.pem` (a certificate, not a key: safe to read). |
| `not available: … legacy BIOS mode` | The computer started the old way, without UEFI. There's no Secure Boot. |

> **If you see this:** `This computer starts with Limine, and bunny can only
> turn Secure Boot on with GRUB so far.` The steps below aren't for you yet:
> see Limine in the table at the top. (bunny 0.3.0 and older suggest
> `secure_boot = true` with Limine too, and then refuse it.)

It's information only: an `off` is never marked as a problem, and
`bunny status --check` doesn't fail because of it.

## 2. Make your keys and sign the boot files

Secure Boot depends on the computer's firmware, so it goes in this
computer's **host file**, `/etc/bunny/hosts/<host name>.toml` (see
[host files](../reference/config.md#host-files)). Open it:

```sh
doas nano /etc/bunny/hosts/$(hostname).toml
```

Under `[boot]` (add the line `[boot]` if the file doesn't have one), add:

```toml
[boot]
secure_boot = true
```

Save (Ctrl+O, Enter) and close (Ctrl+X). Then:

```sh
bunny apply
```

The plan shows a Secure Boot part:

```
Secure Boot ([boot] secure_boot):
  + app-crypt/sbctl and your own keys (sbctl create-keys, kept in /var/lib/sbctl, root only)
```

and the `secureboot` USE flag under make.conf's changes. Say yes. bunny:

1. installs `sbctl` and makes **your keys** first (they stay on this
   computer, readable only by root, never in your config or git),
2. reinstalls the kernel with Gentoo's `secureboot` USE flag, which signs
   it with your key when it's built on this computer. A kernel from a
   ready-made package keeps the signature it came with (whoever built it),
   which your firmware won't accept, so bunny signs it with your key
   itself,
3. sets GRUB up to start with your keys (no Shim, its modules built in) and
   signs it.

At the end you should see:

```
GRUB's boot code is signed with your Secure Boot keys (sbctl), so it starts with Secure Boot on.
```

Nothing has changed in the firmware yet, and the computer starts as before.

## 3. Put the firmware into Setup Mode

Only the firmware itself can do this. If step 1 already said "Setup Mode",
skip to step 4.

1. Restart into the firmware's settings: `doas reboot`, then press the key
   your computer shows at start (often F2, F10, F12 or Del).
2. Find the Secure Boot settings. Choose the option that clears the keys:
   it's called "Reset to Setup Mode", "Clear Secure Boot keys", "Delete all
   keys" or similar, depending on the maker. **Leave Secure Boot off.**
3. Save and start Bunny Linux.

`bunny status` should now say `off; the firmware is in Setup Mode`.

## 4. Enroll your keys

```sh
bunny secure-boot enroll
```

It checks that the computer has a TPM and that GRUB and the newest kernel
are signed **with your key** (signed by someone else isn't enough), then
shows what it will do:

```
This puts your own Secure Boot keys into the firmware:
  + your keys (made by sbctl, in /var/lib/sbctl/keys)
  + Microsoft's keys, kept: graphics cards' firmware and Windows need them
  ✓ 3 boot files checked and signed: GRUB and the newest kernel
```

and asks `Enroll the keys? [y/N]`. Type `y`. You should see:

```
✓ Your keys are in the firmware (Microsoft's kept).
```

**Microsoft's keys are kept** on purpose: many graphics cards' firmware is
signed with them, and without them some computers show no picture at all.

**Keys you added yourself go in too.** If you followed [Play
Fortnite](fortnite.md), CachyOS's key is one of them, and that start needs
it. The list then has one more line, with the files' names:

```
  + keys you added yourself (in /var/lib/sbctl/keys/custom): cachyos-eac-ca.der
```

If there's a name you don't recognise, answer no: whoever has that key could
sign programs your computer then starts. (bunny 0.3.0 and older leave these
keys out.)

## 5. Restart

```sh
doas reboot
```

Many computers turn Secure Boot on by themselves once keys are in. Check:

```sh
bunny status
```

```
✓ Secure Boot   on, with your own keys (sbctl)
```

If it still says `off`, go into the firmware's settings again and turn
Secure Boot on there.

From now on, `bunny update` keeps the kernel and GRUB signed: a new kernel
is signed with your key when it's installed (by Gentoo's `secureboot` USE
flag, or by bunny when it came ready-made and signed by someone else), and
when GRUB updates bunny sets it up again and signs it.

> **Warning:** a kernel installed with plain `emerge` (not `bunny apply`
> or `bunny update`) from a ready-made package isn't signed with your key,
> so it won't start with Secure Boot on. Run `bunny apply` afterwards, or
> sign it yourself: `doas sbctl sign -s /boot/vmlinuz-<version>`, where
> `<version>` is the part of the kernel's file name after `vmlinuz-`
> (`ls /boot` lists them). `bunny status` points such a kernel out, as
> below.

### Check that every kernel will start

`/boot` can only be read as root on a Bunny install, so run status with
`doas`:

```sh
doas bunny status
```

A good result is the Secure Boot line with a ✓:

```
✓ Secure Boot   on, with your own keys (sbctl)
```

If a kernel in `/boot` isn't signed with your key, the line is a ⚠ instead,
names the kernel, and gives the command that signs it:

```
⚠ Secure Boot   on, but 1 kernel in /boot isn't signed with your key:
                vmlinuz-<version>
                With Secure Boot on, the firmware won't start it: a kernel
                installed by plain emerge, or one whose signing failed.
                To sign it:
                  doas sbctl sign -s /boot/vmlinuz-<version>
                Then `doas sbctl verify` lists it as signed.
```

Copy the `doas sbctl sign` line as it is printed (it has the real file
name), run it, then run `doas bunny status` again: the line should be back
to the ✓ above.

Run as your user (plain `bunny status`), the ✓ line gets a line under it
instead, because your user can't read `/boot`:

```
✓ Secure Boot   on, with your own keys (sbctl)
                Whether every kernel in /boot is signed with your key wasn't
                checked: /boot can only be read as root. To check it too:
                  doas bunny status
```

What this check can't see: it only looks at the kernels in `/boot` itself,
not the undo copies in `/boot/bunny/files` (`bunny apply` signs those;
`doas sbctl verify` lists them).

## If you see this

> **If you see this:** `The firmware isn't in Setup Mode, so it won't take
> new keys.` from `bunny secure-boot enroll`. The firmware still has its
> maker's keys. Do step 3, then run the command again.

> **If you see this:** `These files the computer starts with aren't
> signed, so with Secure Boot on it wouldn't start.` Run `bunny apply`
> (step 2) first. A file marked `(signed, but not with your key)` was
> signed by whoever built it, which your firmware won't accept; `bunny
> apply` signs it with yours. `doas sbctl verify` lists every file on the
> EFI partition and whether it's signed with your key.

> **If you see this:** `This computer has no TPM that Linux can see` from
> `bunny secure-boot enroll`. Turn the TPM on in the firmware's settings
> (step 1), start Bunny Linux, check `ls /sys/class/tpm` shows `tpm0`, and
> run the command again. Nothing was changed.

> **If you see this:** `sbctl couldn't put the keys into the firmware.`
> with `no space left on device` in what sbctl said. The firmware keeps its
> settings in a small store (often 64 to 256 KB), and it's full, so the
> keys didn't fit. Nothing was changed. Run `doas bunny status`: a `Crash`
> line means the firmware is keeping the kernel's crash messages there, and
> the commands under it move them to `/var/log/pstore`, which frees their
> space. Then restart (`doas reboot`), because many firmwares only free the
> space of removed settings while the computer starts, and run `doas bunny
> secure-boot enroll` again. To see how full it is (Linux 6.8 and newer):
> `df -h /sys/firmware/efi/efivars`.

> **If you see this:** `sbctl couldn't put the keys into the firmware.`
> with `invalid argument` in what sbctl said, and `Some firmware only takes a
> short list of keys` under it. Microsoft's keys and yours fit in most
> firmware, but the ones you added may be too many. Nothing was changed. To
> go on without them, move them somewhere else first, for example
> `doas mv /var/lib/sbctl/keys/custom /root/added-keys`, and run `doas bunny
> secure-boot enroll` again. What they're for (the Fortnite start, for
> example) then only starts with Secure Boot off.

> **If you see this:** `This computer starts with Limine, and bunny can only
> turn Secure Boot on with GRUB so far.` from `bunny secure-boot enroll`.
> These steps aren't for you yet: see Limine in the table at the top.
> Nothing was changed.

> **If you see this:** GRUB's menu stays on screen, and choosing an entry
> shows `error: cannot load image.` The kernel isn't signed with your key.
> Turn Secure Boot off in the firmware, start Bunny Linux, run `bunny
> apply`, and turn Secure Boot back on. If it shows `error: verification
> requested but nobody cares`, GRUB can't see a TPM: turn the TPM on in the
> firmware's settings.

> **If you see this:** `[boot] secure_boot works with GRUB for now, and this
> computer starts with Limine.` Limine isn't supported yet (see the table at
> the top). Take the line out again; nothing was changed.

> **If you see this:** the computer won't start after turning Secure Boot
> on, or shows "Security violation" or "Access denied". Go into the
> firmware's settings and turn Secure Boot off. Everything starts as before.
> Then run `bunny status` and `doas sbctl verify`, and
> [report it](https://github.com/bunny-linux/bunny-linux/issues).

## What it needs, and why

Bunny Linux starts GRUB directly with your keys, without Shim (the small
Microsoft-signed program most distributions start first). That keeps
Microsoft out of the chain, but GRUB 2.12 then needs a TPM to start Linux
with Secure Boot on: its TPM module is the part that accepts the kernel
file, and the firmware then checks the kernel's signature against your
keys. Without a TPM, GRUB refuses every kernel with "verification
requested but nobody cares" (what GRUB 2.12's users report; a VM test
without a TPM is planned, to confirm it for the GRUB Bunny Linux ships). Limine and a
unified kernel image, planned, won't need one.

## What it doesn't protect

> **Warning:** Secure Boot here checks two files: GRUB and the kernel.
> Nothing checks GRUB's menu (`/boot/grub/grub.cfg`), the kernel's options,
> or the startup image (initramfs). They sit on the EFI partition, which
> isn't encrypted, so someone with your computer in their hands (or root
> on it) can change them, for example add `init=/bin/sh` to the kernel
> line, and the computer still starts "with Secure Boot on".
>
> What still protects you: **disk encryption.** With an encrypted disk
> (the installer's default), that person can't read or change your files
> without your password, whatever the boot menu says. Without encryption,
> Secure Boot alone doesn't keep a person with physical access out.

That's how Secure Boot with GRUB works on most distributions. A unified
kernel image (the kernel, its options and its startup image signed as one
file) would cover all three, and is planned. Until then, see it as: Secure
Boot stops someone swapping in a different bootloader or kernel; disk
encryption protects your files.

## Undoing it

To turn Secure Boot off again: turn it off in the firmware's settings. To
stop bunny managing it, take `secure_boot = true` out of the host file and
run `bunny apply`. The keys stay in `/var/lib/sbctl` until you delete them.

Last checked with bunny 0.3.0.
