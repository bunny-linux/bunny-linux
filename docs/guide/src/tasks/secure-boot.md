# Secure Boot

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
| Limine | not yet: bunny refuses, and says why (Limine needs a hash of every file in its menu, which bunny doesn't write yet) |
| The newest kernel | ✓ signed when it's installed, and on every update |
| Older kernels and the boot menu's "Undo the last change" entries | not signed yet, so they won't start with Secure Boot on |
| NVIDIA's driver | **not yet: don't turn Secure Boot on with an NVIDIA card.** With Secure Boot on, the kernel only loads signed drivers, and bunny doesn't sign NVIDIA's yet, so you'd get no graphics. |

## 1. See where it stands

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
| `on` | The firmware only starts signed programs. If Bunny Linux starts like this, something else signed it. |
| `on, with your own keys (sbctl)` | Your own keys, made with sbctl. This is where you end up. |
| `not available: … legacy BIOS mode` | The computer started the old way, without UEFI. There's no Secure Boot. |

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
2. rebuilds the kernel with Gentoo's `secureboot` USE flag, which signs it
   with your key (a ready-made kernel is only unpacked and signed, so this
   is quick),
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

It checks that GRUB and the newest kernel are signed, then shows what it
will do:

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
signs itself when it's installed, and when GRUB updates bunny sets it up
again and signs it.

## If you see this

> **If you see this:** `The firmware isn't in Setup Mode, so it won't take
> new keys.` from `bunny secure-boot enroll`. The firmware still has its
> maker's keys. Do step 3, then run the command again.

> **If you see this:** `These files the computer starts with aren't
> signed, so with Secure Boot on it wouldn't start.` Run `bunny apply`
> (step 2) first. `doas sbctl verify` lists every file on the EFI partition
> and whether it's signed.

> **If you see this:** `[boot] secure_boot works with GRUB for now, and this
> computer starts with Limine.` Limine isn't supported yet (see the table at
> the top). Take the line out again; nothing was changed.

> **If you see this:** the computer won't start after turning Secure Boot
> on, or shows "Security violation" or "Access denied". Go into the
> firmware's settings and turn Secure Boot off. Everything starts as before.
> Then run `bunny status` and `doas sbctl verify`, and
> [report it](https://github.com/bunny-linux/bunny-linux/issues).

## What it doesn't protect

GRUB checks the kernel's signature, but not the startup image (initramfs)
or the kernel's options. That's how Secure Boot with GRUB works on most
distributions; a unified kernel image would cover them, and comes later.

## Undoing it

To turn Secure Boot off again: turn it off in the firmware's settings. To
stop bunny managing it, take `secure_boot = true` out of the host file and
run `bunny apply`. The keys stay in `/var/lib/sbctl` until you delete them.
