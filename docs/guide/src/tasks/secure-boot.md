# Secure Boot

Secure Boot is a firmware setting: the computer only starts programs signed
with a key it trusts. It stops a tampered bootloader or kernel from
starting.

**Bunny Linux doesn't turn it on yet.** The live USB isn't signed, so you
switch Secure Boot off to install, and it stays off. Turning it on with
bunny, with your own keys, is planned (below).

## See where it stands

```sh
bunny status
```

Near the end:

```
· Secure Boot   off; the firmware is in Setup Mode, ready for your own keys
                Turning it on with bunny is planned; the Guide's "Secure Boot" page says where it stands.
```

What the line can say:

| It says | What it means |
|---|---|
| `off` | Secure Boot is switched off in the firmware. That's expected on Bunny Linux today. |
| `off; the firmware is in Setup Mode…` | Off, and the firmware has no keys of its own installed, so your own could be added. |
| `on` | The firmware only starts signed programs. If Bunny Linux starts like this, something else signed it (Shim, or keys you added yourself). |
| `on, with your own keys (sbctl)` | Your own keys, made with sbctl. |
| `not available: … legacy BIOS mode` | The computer started the old way, without UEFI. There's no Secure Boot. |

It's information only: an `off` is never marked as a problem, and
`bunny status --check` doesn't fail because of it.

## What's planned

You'll add `secure_boot = true` under `[boot]` in your computer's
[host file](../reference/config.md#host-files), and bunny will:

1. Install `sbctl` and make **your own keys** (they stay on this computer,
   readable only by root, never in your config or git).
2. Sign the kernel and GRUB, and keep them signed on every update,
   including the kernels kept for rollback.
3. Check every boot file is signed, show you what it will do, and ask before
   adding your keys to the firmware. **Microsoft's keys are kept**: graphics
   cards' firmware and Windows need them.
4. Tell you to turn Secure Boot on in the firmware.

If a computer ever won't start with Secure Boot on, turning it off in the
firmware settings gets you back in. The plan is in `docs/DESIGN.md`
("Secure Boot and gaming").

## Doing it by hand today

It's possible with Gentoo's own tools; see Gentoo's
[Secure Boot](https://wiki.gentoo.org/wiki/Secure_Boot) and
[sbctl](https://wiki.gentoo.org/wiki/Sbctl) pages. bunny doesn't know about
it yet: when GRUB updates, bunny re-runs `grub-install` and the new GRUB isn't
signed, so the next start fails until you sign it (`sudo sbctl sign -s
/efi/EFI/…/grubx64.efi`; bunny reminds you when `sbctl` is installed). Try it
in a VM first.
