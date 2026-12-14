# Reading Gentoo's docs the Bunny way

Gentoo's wiki is one of the best Linux resources there is, and almost
everything in it works on Bunny Linux. The commands just look a little
different, because on Bunny your settings live in `bunny.toml` instead of
in a dozen files under `/etc/portage`.

This page shows how to translate. Once you've seen it a couple of times,
you'll do it without thinking.

## The translation table

When a Gentoo page says... | On Bunny Linux, write... | In
---|---|---
`emerge --ask www-client/firefox` | `bunny add firefox` | the terminal
`emerge --deselect` / `--depclean` a package | `bunny remove firefox` | the terminal
`emerge --sync` and `emerge -uDN @world` | `bunny update` | the terminal
`/etc/portage/package.use/…`: `media-video/mpv vaapi` | `[pkg."media-video/mpv"]` `use = ["vaapi"]` | `bunny.toml`
`/etc/portage/package.accept_keywords/…`: `gui-wm/hyprland ~amd64` | `[pkg."gui-wm/hyprland"]` `keywords = ["~amd64"]` | `bunny.toml`
`/etc/portage/package.license/…`: `www-client/google-chrome google-chrome` | `[pkg."www-client/google-chrome"]` `license = ["google-chrome"]` | `bunny.toml`
`USE="wayland -X"` in `make.conf` | `[build]` `use = ["wayland", "-X"]` | `bunny.toml`
`MAKEOPTS`, `COMMON_FLAGS` in `make.conf` | `[build]` `makeopts`, `cflags` | the host file
`VIDEO_CARDS="intel nvidia"` in `make.conf` | `[hardware]` `video_cards = ["intel", "nvidia"]` | the host file
`rc-update add sshd default` | `services = ["sshd"]` | `bunny.toml`
`eselect repository enable guru` | `repositories = ["guru"]` (soon also `bunny repo add guru`) | `bunny.toml`
A kernel option in `/etc/default/grub` | `[boot]` `kernel_options = [...]` | `bunny.toml` or the host file
A file Gentoo tells you to create in `/etc` | `[files]` | `bunny.toml`

After any change to `bunny.toml`, run `sudo bunny switch`. The plan shows
what will happen before anything does.

## Worked example

Say you're reading Gentoo's page for the **mpv** video player, and it says:

> To enable hardware video decoding, set the `vaapi` USE flag:
>
> ```text
> FILE /etc/portage/package.use/mpv
> media-video/mpv vaapi
> ```
>
> Then run `emerge --ask --changed-use media-video/mpv`.

On Bunny Linux:

1. **The file Gentoo names** (`package.use`) tells you which section:
   `[pkg]`. **The package** (`media-video/mpv`) goes in the quotes. **The
   flag** (`vaapi`) goes in `use`:

   ```toml
   [pkg."media-video/mpv"]
   use = ["vaapi"]
   ```

2. **The emerge command** becomes `sudo bunny switch`. bunny works out the
   right emerge options itself.

That's it. If you got a name wrong, `bunny check` tells you, with the
closest real one.

## What to look for on a Gentoo page

Reading a wiki page, skim for these, in this order:

1. **USE flags** in a table near the top ("USE flags for …"). Usually you
   don't need any; Gentoo's defaults are sensible. Add one only when you
   want what it describes.
2. **"FILE /etc/portage/…"** boxes. Each one is a line in `bunny.toml`
   (use the table above).
3. **Services** ("add it to the default runlevel"): `services`.
4. **"Kernel" sections.** On Bunny's ready-made kernel these are almost
   always already done. Skip them unless something doesn't work.
5. **systemd sections.** Bunny Linux uses OpenRC. Skip the systemd parts,
   and read the OpenRC ones.

## What doesn't translate (yet)

A few things on Gentoo's wiki aren't in `bunny.toml` yet. Do these the
Gentoo way; bunny leaves them alone:

- Your own kernel configuration (`make menuconfig`).
- Files in your home folder (your Hyprland config, your shell).
- Some rare `make.conf` settings (Python and Lua versions, `LINGUAS`).

If you're not sure whether something translates, ask on Fluxer. Somebody
has probably done it before.
