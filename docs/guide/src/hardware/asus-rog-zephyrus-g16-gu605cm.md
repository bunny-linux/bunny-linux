# ASUS ROG Zephyrus G16 (GU605CM)

*For anyone with this laptop and Bunny Linux installed on it. Before this:
[Set up your graphics card](../tasks/graphics-card.md) (you have two: do the
Intel and NVIDIA recipe). After this: [Sound](../tasks/sound.md), or [Check
that everything is in order](../tasks/status.md).*

At the end of this page, the brightness keys change the screen, and the
keyboard lights up in the colour you want, after every start.

This is the 2025 model with an Intel Core Ultra 9 285H and an NVIDIA GeForce
RTX 5060. **Check that it's yours:**

```sh
cat /sys/class/dmi/id/board_name
```

It should say `GU605CM`. Other G16 models (GU605CW, GU605CR and so on) are
close relatives, but nobody has tried this page on them.

| Part | Works? |
|---|---|
| Install from the USB, encrypted | Yes. Turn Secure Boot off first |
| Wi-Fi | Yes |
| Intel graphics, video decoding | Yes, with [`video_cards`](../tasks/graphics-card.md) |
| NVIDIA graphics, games | Yes, with [its driver](../tasks/graphics-card.md). [Fortnite](../tasks/fortnite.md) too (experimental) |
| Screen brightness (Fn+F7, Fn+F8) | Yes, with [the first fix](#the-screen-brightness-doesnt-change) |
| Keyboard light (Fn+F2, Fn+F3) | Yes, with [the second fix](#the-keyboard-stays-dark) |
| Sleep | Yes |
| Unlocking with your face (Howdy) | Not yet. The camera works, but Howdy hangs while it learns your face |

The commands below run **on the laptop, as your user**. They use `sudo`; with
doas, type `doas` instead.

Both fixes go in this laptop's **host file**,
`/etc/bunny/hosts/<your computer's name>.toml`, since your other computers
don't need them. This prints its full path:

```sh
echo "/etc/bunny/hosts/$(hostname).toml"
```

## The screen brightness doesn't change

The kernel has to be told to set this screen's brightness another way. Open
the host file:

```sh
sudo nano "/etc/bunny/hosts/$(hostname).toml"
```

Find the line `[boot]` and add this right under it. If there's a
`kernel_options` line already, add the option to its list instead:

```toml
kernel_options = ["i915.enable_dpcd_backlight=1"]
```

Save and close (Ctrl+O, Enter, Ctrl+X). Then:

```sh
sudo bunny switch
```

The plan lists `+ i915.enable_dpcd_backlight=1` under "Kernel options".
Restart when it's done:

```sh
sudo bunny reboot
```

**Check it worked.** This should print the option, and Fn+F7 and Fn+F8 should
change the screen:

```sh
grep -o 'i915.enable_dpcd_backlight=1' /proc/cmdline
```

**Why:** the screen takes its brightness as a message over the display cable
(DPCD), and the kernel's Intel driver doesn't use that way here unless you ask
for it.

## The keyboard stays dark

The keyboard has to be told to switch its light on and which colour to show.
Nothing does that at the start, so it stays dark even though the system says
the light is at full brightness. A small script sends those messages, and
bunny keeps it with your config.

**1. Save the script.** Paste the whole block:

```sh
sudo mkdir -p /etc/bunny/files
sudo tee /etc/bunny/files/kbd-light > /dev/null <<'EOF'
#!/usr/bin/env python3
"""Turns on the keyboard light of an ASUS ROG Zephyrus G16 (GU605CM).
Without --send, it only prints what it would send."""
import fcntl
import glob
import os
import sys
import time

COLOUR = "ffffff"  # red, green, blue: ffffff is white, ff8c42 a warm orange
BRIGHTNESS = 3     # 0 (off) to 3 (full)

MODEL = "GU605CM"
KEYBOARD = "HID_ID=0003:00000B05:000019B6"
LED = "/sys/class/leds/asus::kbd_backlight/brightness"
SIZE = 128         # how long this keyboard expects each message to be

# Many ASUS laptops have a keyboard with the same number, so check the laptop.
try:
    with open("/sys/class/dmi/id/board_name") as f:
        board = f.read().strip()
except OSError:
    board = "unknown"
if MODEL not in board:
    sys.exit(f"This script is for the {MODEL}, and this computer is \"{board}\". Nothing was sent.")

found = []
for device in glob.glob("/sys/class/hidraw/*/device"):
    with open(device + "/uevent") as f:
        if KEYBOARD in f.read():
            found.append("/dev/" + device.split("/")[-2])
if len(found) != 1:
    sys.exit(f"Expected one ASUS keyboard and found {len(found)}. Nothing was sent.")

red, green, blue = bytes.fromhex(COLOUR)
messages = [
    ("hello", b"\x5dASUS Tech.Inc."),
    ("light on at the start and while awake", bytes([0x5D, 0xBD, 0x01, 0x0F])),
    ("steady colour " + COLOUR, bytes([0x5D, 0xB3, 0, 0, red, green, blue])),
    ("set", bytes([0x5D, 0xB5])),
    ("apply", bytes([0x5D, 0xB4])),
    (f"brightness {BRIGHTNESS}", bytes([0x5D, 0xBA, 0xC5, 0xC4, BRIGHTNESS])),
]

if sys.argv[1:] != ["--send"]:
    print(f"Would send to {found[0]}:")
    for name, message in messages:
        print(f"  {name}: {message.hex(' ')}")
    sys.exit()

keyboard = os.open(found[0], os.O_RDWR)
for name, message in messages:
    # 0xC0004806 is HIDIOCSFEATURE: "here is a setting for you".
    fcntl.ioctl(keyboard, 0xC0004806 | SIZE << 16, bytearray(message.ljust(SIZE, b"\0")))
    time.sleep(0.05)
# Tell the system too, so the keyboard light keys carry on from here.
if os.path.exists(LED):
    with open(LED, "w") as f:
        f.write(str(BRIGHTNESS))
print("Sent. The keyboard should be lit now.")
EOF
sudo tee /etc/bunny/files/kbd-light.start > /dev/null <<'EOF'
#!/bin/sh
/usr/bin/python3 -I /usr/local/sbin/kbd-light --send
EOF
```

The second file is what runs the script at every start. (This part is for
OpenRC, which Bunny Linux uses: it runs everything in `/etc/local.d` that ends
in `.start`.)

**2. See what it would send.** This changes nothing:

```sh
python3 -I /etc/bunny/files/kbd-light
```

You should see `Would send to /dev/hidraw…:` and six lines. If it says the
script is for another computer, stop here: it's right.

**3. Tell bunny where the files go.** Open the host file:

```sh
sudo nano "/etc/bunny/hosts/$(hostname).toml"
```

Add this at the end. If the file has a `[files]` section already, put only the
two lines under it:

```toml
[files]
"/usr/local/sbin/kbd-light" = { source = "files/kbd-light", mode = "0755" }
"/etc/local.d/kbd-light.start" = { source = "files/kbd-light.start", mode = "0755" }
```

Save and close, then:

```sh
sudo bunny switch
```

The plan shows both files with a `+`.

**4. Turn the light on:**

```sh
sudo /etc/local.d/kbd-light.start
```

**Check it worked.** It should say `Sent. The keyboard should be lit now.`,
and Fn+F2 and Fn+F3 should make it darker and brighter. Then restart once: the
light should come on by itself.

### Another colour

The keyboard can show any colour, one at a time for the whole keyboard. Change
`COLOUR` or `BRIGHTNESS` near the top of your copy:

```sh
sudo nano /etc/bunny/files/kbd-light
```

Then put it in place and run it:

```sh
sudo bunny switch
sudo /etc/local.d/kbd-light.start
```

The script sets this colour and brightness again at every start, whatever you
picked with the keys before.

### If you see this

> **`This script is for the GU605CM, and this computer is "…". Nothing was sent.`**
>
> You have another model. The script stops on purpose: many ASUS laptops have
> a keyboard with the same number, and it would replace their colours.

> **`Expected one ASUS keyboard and found 0. Nothing was sent.`**
>
> The kernel doesn't see the keyboard's light. Restart once. If it still says
> 0, tell us (see [Add yours](find-your-computer.md#add-yours)).

> **`Asus handshake 5e failed to receive ack: -32` in the kernel's messages**
>
> Only a warning. The keyboard and its light work anyway.

### On another distro

The script works the same way anywhere, but the `.start` file is for OpenRC.
On distros with systemd,
[asusctl](https://gitlab.com/asus-linux/asusctl) may handle the keyboard light
too, with an app for the colours. We haven't tested it.

## Keep both fixes safe

They're part of your config now, so a new install from that config brings them
back. Your config has to be somewhere else than on this laptop for that:

```sh
bunny publish
```

It saves the config in a private repository on your GitHub, and asks first.
More in [Keep your config in git](../start/after-installing.md#keep-your-config-in-git).

*Last checked with bunny 0.3.0.*
