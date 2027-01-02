# Sound

*For anyone with a desktop who wants sound. Before this: a desktop: [KDE
Plasma](../desktops/plasma.md), [Hyprland](../desktops/hyprland.md),
[Mango](../desktops/mango.md) or [Sway](../desktops/sway.md). After this:
[Check that everything is in order](status.md).*

> **Not tested on Bunny Linux yet.** This follows Gentoo's own instructions
> for PipeWire on OpenRC. It hasn't been tried on a fresh Bunny install yet,
> so if a step doesn't match what you see, tell us (on Fluxer or in an
> issue) and this page gets fixed.

A minimal Bunny Linux system has no sound set up. That's on purpose: a
server doesn't need it. On a desktop, you'll want **PipeWire**, which is
what almost every Linux desktop uses today. It plays your sound, records
your microphone, and handles Bluetooth headphones and screen sharing.

There are three pieces:

- **PipeWire** itself, the sound system.
- **WirePlumber**, which decides where sound goes (speakers, headphones).
- A **USE flag** so programs are built with PipeWire support.

## 1. Turn on PipeWire support everywhere

Open your config (`sudo nano /etc/bunny/bunny.toml`). If you already have a
`[build]` section, add `"pipewire"` to its `use` list. If not, add this at
the end:

```toml
[build]
use = ["pipewire"]
```

On the desktop profile (`[system] profile = "desktop"`) this is already on,
and you can skip this step.

## 2. Have PipeWire play sound itself

By default Gentoo's PipeWire leaves playing sound to an older program,
PulseAudio. Tell it to do the job itself, at the end of the file:

```toml
[pkg."media-video/pipewire"]
use = ["sound-server", "pipewire-alsa"]
```

- **`sound-server`**: PipeWire plays the sound itself.
- **`pipewire-alsa`**: a small bridge for programs that only know **ALSA**,
  Linux's older way to play sound. Some games and smaller programs do. Without
  it, Firefox and most programs have sound, but those few can stay silent.
  Gentoo only allows it together with `sound-server`.

## 3. Install it

```sh
bunny add media-video/pipewire media-video/wireplumber
```

(PipeWire usually brings WirePlumber along by itself; naming it just makes
sure it's in your config.)

The plan lists the two packages and, because of step 1, some programs
being rebuilt with PipeWire support. That's expected. Press Enter.

## 4. Start it when you log in

PipeWire runs as **you**, not as a system service, so it doesn't go in
`services`. Gentoo gives you a small helper, `gentoo-pipewire-launcher`,
that starts PipeWire, WirePlumber and PipeWire's PulseAudio part together, so
you only start one thing. (On systemd distros all of this starts by itself;
on OpenRC, this one line is how. Newer OpenRC versions can start programs
for each user too, and once that works on Bunny, this step goes away.) Start it from your desktop's
autostart:

- **Mango:** add `exec-once=gentoo-pipewire-launcher` to
  `~/.config/mango/config.conf`.
- **Hyprland, or any desktop you start from the terminal:** add it to
  `~/.bash_profile`, **above** the line that starts the desktop:

  ```sh
  gentoo-pipewire-launcher &
  ```

Log out and back in (or restart).

## 5. Check it works

```sh
wpctl status
```

You should see your sound card under **Sinks** (things that play sound),
with a `*` next to the one in use. To turn the volume up or down:

```sh
wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+
wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-
```

And the bridge for ALSA programs:

```sh
ls /etc/alsa/conf.d/
```

`50-pipewire.conf` and `99-pipewire-default-hook.conf` should be in the list.

## If you see this

> **`wpctl status` says `Could not connect to PipeWire`**
>
> PipeWire isn't running for your user. Check step 4, then log out and in.
> Running `gentoo-pipewire-launcher` by hand in a terminal shows any error
> it hits.

> **Most programs have sound, but one game or program is silent**
>
> It may only know ALSA. Check whether the bridge is there:
>
> ```sh
> ls /etc/alsa/conf.d/
> ```
>
> If that says `No such file or directory`, or doesn't list
> `50-pipewire.conf`, add `"pipewire-alsa"` as in step 2. Then run `bunny
> switch`, which builds PipeWire again, and log out and in. Seen and fixed
> this way on a Zephyrus G16 (January 1, 2027).
>
> If the two files are there, the cause is something else: start the program,
> play something, and look in `pavucontrol` (the package
> `media-sound/pavucontrol`), on the **Playback** tab, whether it's muted or
> playing to another output.

> **Firefox's volume jumps back to 100%**
>
> That's the long-term Firefox (153), not your sound setup: see [Choose your
> Firefox](firefox.md#the-long-term-one).

> **Sound works but there's no sound card, only "Dummy Output"**
>
> The kernel doesn't see the card. Many laptops need firmware for it:
> make sure `sys-kernel/linux-firmware` is in your packages (a Bunny
> install adds it) and, on newer Intel laptops, add
> `sys-firmware/sof-firmware` too.
