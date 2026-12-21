# Licences: which software may be installed

*For anyone who wants to choose which software licences are fine on their
computer, or was told a package's licence isn't accepted. Before this:
[Install a program](install.md). After this: back to [Install a
program](install.md).*

Every program in Gentoo says which licence it comes under. Bunny Linux lets
you decide which licences are fine on your computer, the same way Gentoo
does: you're asked once when you install, and it's one line in `bunny.toml`
after that.

## The three choices

When you install, bunny asks:

```
Which software may be installed?
  1  Free software only. Some Wi-Fi cards and graphics won't work
     without firmware.
  2  Free software and firmware. Recommended: what most hardware
     needs to work.
  3  Everything, including programs like NVIDIA's driver, Steam
     and Spotify.
```

What each means:

- **Free software only** (`@FREE`): programs you may use, read, change and
  share, like Linux itself, Firefox and LibreOffice. This leaves out
  `linux-firmware`, the small programs many Wi-Fi cards, graphics cards and
  Bluetooth chips load when they start, so some hardware won't work. Pick
  this if you know your hardware doesn't need it, or that's the point.
- **Free software and firmware** (`@FREE` and `@BINARY-REDISTRIBUTABLE`,
  the recommended answer): the above, plus software that may be shared as
  it is but whose source isn't open, which is mostly firmware. This is what
  Gentoo itself uses by default.
- **Everything** (`*`): every licence, including ones that only let you use
  a program under the company's terms, like NVIDIA's driver, Steam or
  Spotify. Accepting a licence means you agree to its terms.

## Where the choice lives

In `/etc/bunny/bunny.toml`, under `[system]`:

```toml
[system]
licenses = ["@FREE", "@BINARY-REDISTRIBUTABLE"]
```

To change it, edit that line and apply it:

```
doas bunny switch
```

The plan shows the change first. Changing it doesn't uninstall anything: it
decides what may be installed or updated from then on.

## Allowing one program instead of everything

Most people don't need "everything". When you install a program whose
licence isn't allowed, bunny asks about that one licence:

```
doas bunny add media-sound/spotify
```

```
  Licences
    media-sound/spotify  Spotify  licence not accepted by default, needed by what you asked for
    Accepting a licence means you agree to its terms. Gentoo keeps the text in
    /var/db/repos/gentoo/licenses/ (for example: less /var/db/repos/gentoo/licenses/Spotify).
```

Saying yes writes it next to the program, so it's clear later why it's
there:

```toml
[pkg."media-sound/spotify"]
license = ["Spotify"]
```

Read a licence before you accept it:

```
less /var/db/repos/gentoo/licenses/Spotify
```

## Gentoo's licence groups

Gentoo puts licences in groups that start with `@`. The ones you'll meet:

| Group | What's in it |
|---|---|
| `@FREE` | Free software and free documentation licences (GPL, MIT, BSD, Apache, …). |
| `@BINARY-REDISTRIBUTABLE` | Licences that let anyone share the program as it is, without its source. Most firmware. |
| `@EULA` | Licences you have to agree to, like a program's terms of use. Never in a group above. |

The full list is in `/var/db/repos/gentoo/profiles/license_groups`:

```
less /var/db/repos/gentoo/profiles/license_groups
```

## If hardware stops working with "free software only"

Wi-Fi that finds no networks, a black screen or a graphics card stuck at a
low resolution after choosing "free software only" usually means the
hardware needs firmware. Allow firmware for everything:

```toml
[system]
licenses = ["@FREE", "@BINARY-REDISTRIBUTABLE"]
```

and add `"sys-kernel/linux-firmware"` back to `packages` in this computer's
file (`/etc/bunny/hosts/<computer>.toml`), then:

```
doas bunny switch
```
