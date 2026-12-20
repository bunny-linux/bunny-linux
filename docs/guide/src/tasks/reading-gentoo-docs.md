# Reading Gentoo's docs the Bunny way

*For anyone following a Gentoo wiki page on Bunny Linux. Before this:
[Install a program](install.md) and [Finding and using USE
flags](use-flags.md). After this: back to the wiki page you were reading.*

Gentoo's wiki is one of the best Linux resources there is, and almost
everything in it works on Bunny Linux. The commands just look a little
different, because on Bunny your settings live in `bunny.toml` instead of
in a dozen files under `/etc/portage`.

This page shows how to translate. Once you've seen it a couple of times,
you'll do it without thinking.

## The translation table

Each pair: what Gentoo's page says, then what you do on Bunny Linux.

- **Gentoo:** `emerge --ask www-client/firefox`
  **Bunny:** `bunny add www-client/firefox` (or just `bunny add firefox`), in the terminal
- **Gentoo:** `emerge --deselect` and `--depclean` a package
  **Bunny:** `bunny remove www-client/firefox`, in the terminal
- **Gentoo:** `emerge --sync` and `emerge -uDN @world`
  **Bunny:** `bunny update`, in the terminal
- **Gentoo:** In `/etc/portage/package.use/…`: `media-video/mpv vaapi`
  **Bunny:** `[pkg."media-video/mpv"]` with `use = ["vaapi"]`, in `bunny.toml`
- **Gentoo:** In `package.accept_keywords/…`: `gui-wm/hyprland ~amd64`
  **Bunny:** `[pkg."gui-wm/hyprland"]` with `keywords = ["~amd64"]`, in `bunny.toml`
- **Gentoo:** In `package.license/…`: `www-client/google-chrome google-chrome`
  **Bunny:** `[pkg."www-client/google-chrome"]` with `license = ["google-chrome"]`, in `bunny.toml`
- **Gentoo:** `USE="wayland -X"` in `make.conf`
  **Bunny:** `[build]` with `use = ["wayland", "-X"]`, in `bunny.toml`
- **Gentoo:** `MAKEOPTS` or `COMMON_FLAGS` in `make.conf`
  **Bunny:** `[build]` with `makeopts` or `cflags`, in the host file
- **Gentoo:** `VIDEO_CARDS="intel nvidia"` in `make.conf`
  **Bunny:** `[hardware]` with `video_cards = ["intel", "nvidia"]`, in the host file
- **Gentoo:** `rc-update add sshd default`
  **Bunny:** `services = ["sshd"]`, in `bunny.toml`
- **Gentoo:** `eselect repository enable guru`
  **Bunny:** `bunny repo add guru`, or `repositories = ["guru"]`, in `bunny.toml`
- **Gentoo:** A kernel option in `/etc/default/grub`
  **Bunny:** `[boot]` with `kernel_options = [...]`, in `bunny.toml` or the host file
- **Gentoo:** A file Gentoo tells you to create in `/etc`
  **Bunny:** `[files]`, in `bunny.toml`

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
