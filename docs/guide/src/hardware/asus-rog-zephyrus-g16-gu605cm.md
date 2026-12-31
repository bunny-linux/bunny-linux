# ASUS ROG Zephyrus G16 (GU605CM)

*For anyone with this laptop and Bunny Linux installed on it. Before this:
[Set up your graphics card](../tasks/graphics-card.md) (you have two: do the
Intel and NVIDIA recipe). After this: [Sound](../tasks/sound.md), or [Check
that everything is in order](../tasks/status.md).*

At the end of this page, the brightness keys change the screen, and the
keyboard lights up in the colour you want, after every start. The ASUS button
switches the power mode, and the Copilot button does what you like. In
performance mode, a busy core keeps its full speed instead of dropping to less
than half.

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
| Full speed when one core is busy | Yes, [in performance mode with the ASUS button's scripts](#one-busy-core-drops-to-half-speed) |
| ASUS button, Copilot button | Yes, with [your own shortcuts](#the-asus-and-copilot-buttons-do-nothing) (Hyprland) |
| Sleep | Yes |
| Unlocking with your face (Howdy) | Not yet. The camera works, but Howdy hangs while it learns your face |

The commands below run **on the laptop, as your user**. They use `sudo`; with
doas, type `doas` instead.

The fixes go in this laptop's **host file**,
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
sudo reboot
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

try:
    red, green, blue = bytes.fromhex(COLOUR.lstrip("#"))
except ValueError:
    sys.exit(f"\"{COLOUR}\" isn't a colour code. It needs six digits, like ff8c42. Nothing was sent.")
if BRIGHTNESS not in (0, 1, 2, 3):
    sys.exit(f"The brightness is 0, 1, 2 or 3, not {BRIGHTNESS}. Nothing was sent.")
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

### Pick a colour

The keyboard shows one colour at a time, for all the keys together. Here are
some to start with:

| | Colour | Code |
|---|---|---|
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#ffffff;border:1px solid #8886"></span> | White | `ffffff` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#ff8c42;border:1px solid #8886"></span> | Warm orange | `ff8c42` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#ffa000;border:1px solid #8886"></span> | Amber | `ffa000` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#ff0000;border:1px solid #8886"></span> | Red | `ff0000` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#ff2d78;border:1px solid #8886"></span> | Pink | `ff2d78` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#8000ff;border:1px solid #8886"></span> | Purple | `8000ff` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#0000ff;border:1px solid #8886"></span> | Blue | `0000ff` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#00a0ff;border:1px solid #8886"></span> | Sky blue | `00a0ff` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#00ffa0;border:1px solid #8886"></span> | Teal | `00ffa0` |
| <span style="display:inline-block;width:1.1em;height:1.1em;border-radius:3px;vertical-align:-0.2em;background:#00ff00;border:1px solid #8886"></span> | Green | `00ff00` |

White and warm orange were tried on the real keyboard. The others are the
same kind of code, but a keyboard's lights never look exactly like a screen.

**Try one first.** This shows it right away and saves nothing. Put any code
from the list in the first line:

```sh
colour=ff8c42
sed "s/^COLOUR = \"[^\"]*\"/COLOUR = \"$colour\"/" /usr/local/sbin/kbd-light | sudo python3 -I - --send
```

Don't like it? Change the first line and paste both again.

**Keep it.** In the same terminal, once you like what you see:

```sh
sudo sed -i "s/^COLOUR = \"[^\"]*\"/COLOUR = \"$colour\"/" /etc/bunny/files/kbd-light
sudo bunny switch
sudo /etc/local.d/kbd-light.start
```

The plan shows one file with a `~`, `/usr/local/sbin/kbd-light`. From then on
the keyboard starts in that colour every time.

### Make your own colour

A code is three pairs: how much **red**, how much **green** and how much
**blue**. Each pair goes from `00` (none) through `80` (half) to `ff` (all of
it). So `ff8c42` is all the red, about half the green and a little blue:
orange.

| You want | Do this | Example |
|---|---|---|
| A pure colour | One pair full, the others `00` | `ff0000` is red |
| A mix | Two pairs up: red and green make yellow, red and blue make pink, green and blue make teal | `ffff00` is yellow |
| Softer, closer to white | Raise the lowest pairs | `ff8080` is a soft red |
| Stronger | Lower the lowest pairs | `ff4000` is a deep orange |

**You have a colour in mind already?** Any colour picker gives you its code:
search the web for "colour picker", or use the one in a drawing program like
GIMP or Krita. The code is often called **hex**, and it may start with a `#`,
which is fine to leave in.

If all you have is three numbers up to 255, like 255, 140, 66, this turns them
into a code:

```sh
printf '%02x%02x%02x\n' 255 140 66
```

It prints `ff8c42`.

**It looks paler than on your screen?** That's common with keyboard lights.
Lower the smallest pair and try again.

### How bright it starts

`BRIGHTNESS`, near the top of `/etc/bunny/files/kbd-light`, goes from `0`
(off) to `3` (full). Change it there, then run the last two commands from
"Keep it" above. The script sets it again at every start, whatever you picked
with Fn+F2 and Fn+F3 before.

### If you see this

> **`This script is for the GU605CM, and this computer is "…". Nothing was sent.`**
>
> You have another model. The script stops on purpose: many ASUS laptops have
> a keyboard with the same number, and it would replace their colours.

> **`"…" isn't a colour code. It needs six digits, like ff8c42. Nothing was sent.`**
>
> The script takes codes, not names: `ff0000`, not `red`. Only the digits 0 to
> 9 and the letters a to f are allowed.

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

## The ASUS and Copilot buttons do nothing

On Windows they open ASUS's and Microsoft's programs. Here they're ordinary
keys that nothing listens to yet, so they can do whatever you want. This makes
the ASUS button go through the laptop's three power modes, **quiet**,
**balanced** and **performance**, and the Copilot button open your launcher.

This recipe is for Hyprland. The buttons send the same keys on other desktops:
the ASUS button is `KEY_PROG1`, and the Copilot button is Super, Shift and F23
together.

**1. Let your user change the power mode.** Normally only root can. This file
opens it, at every start, to people in the `wheel` group (those who can use
`sudo` or `doas`). It also opens the processor's own power setting, which has to
follow the mode ([why](#one-busy-core-drops-to-half-speed)):

```sh
sudo mkdir -p /etc/bunny/files
sudo tee /etc/bunny/files/power-mode.start > /dev/null <<'EOF'
#!/bin/sh
# Lets the wheel group change the power mode without a password, and makes
# the processor's own setting match the mode at every start.
mode=/sys/firmware/acpi/platform_profile
set -- /sys/devices/system/cpu/cpu[0-9]*/cpufreq/energy_performance_preference
chgrp wheel "$mode" "$@"
chmod g+w "$mode" "$@"
case "$(cat "$mode")" in
    performance) cpu=performance ;;
    balanced)    cpu=balance_performance ;;
    *)           cpu=balance_power ;;
esac
for f in "$@"; do echo "$cpu" > "$f"; done
EOF
```

(This part is for OpenRC, like the keyboard light's `.start` file.) Open the
host file:

```sh
sudo nano "/etc/bunny/hosts/$(hostname).toml"
```

Add this at the end. If the file has a `[files]` section already, put only the
second line under it:

```toml
[files]
"/etc/local.d/power-mode.start" = { source = "files/power-mode.start", mode = "0755" }
```

Save and close, then:

```sh
sudo bunny switch
```

The plan shows the file with a `+`. When it's done, run it once by hand. From
the next start on, it runs by itself:

```sh
sudo /etc/local.d/power-mode.start
```

**Check:**

```sh
ls -l /sys/firmware/acpi/platform_profile
```

The line should start with `-rw-rw-r--` and say `root wheel`.

**2. The script that goes to the next mode:**

```sh
mkdir -p ~/.config/hypr/scripts
cat > ~/.config/hypr/scripts/power-mode <<'EOF'
#!/bin/sh
# The ASUS button: quiet -> balanced -> performance -> quiet.
# The processor's own power setting follows the mode.
mode=/sys/firmware/acpi/platform_profile
case "$(cat "$mode")" in
    quiet)    next=balanced;    cpu=balance_performance ;;
    balanced) next=performance; cpu=performance ;;
    *)        next=quiet;       cpu=balance_power ;;
esac
if echo "$next" > "$mode"; then
    for f in /sys/devices/system/cpu/cpu[0-9]*/cpufreq/energy_performance_preference; do
        echo "$cpu" > "$f"
    done
    notify-send -r 9111 -t 1500 "Power mode" "$next"
else
    notify-send -r 9111 "Power mode" "Couldn't change it"
fi
EOF
chmod +x ~/.config/hypr/scripts/power-mode
```

**3. The two shortcuts.** Add them to `~/.config/hypr/hyprland.lua`, with your
launcher's command in place of `<your launcher>` (like `hyprlauncher`):

```lua
hl.bind("code:156", hl.dsp.exec_cmd("~/.config/hypr/scripts/power-mode"))
hl.bind("SUPER + SHIFT + code:201", hl.dsp.exec_cmd("<your launcher>"))
```

The numbers are the keys themselves, so this works whatever your keyboard's
language is. Then:

```sh
hyprctl reload
```

**Check it worked.** Each press of the ASUS button shows a short message with
the new mode. (No message, but the next line changes when you press it? Then
only the notifications are missing: see your desktop's page.)

```sh
cat /sys/firmware/acpi/platform_profile /sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference
```

The two lines should be one of these pairs. The laptop starts in balanced, so
press the button once when you want full speed:

| Mode | First line | Second line |
|---|---|---|
| Quiet | `quiet` | `balance_power` |
| Balanced | `balanced` | `balance_performance` |
| Performance | `performance` | `performance` |

The Copilot button opens your launcher.

> **"Couldn't change it"** when you press the ASUS button: the file from step 1
> hasn't run since the laptop started. Run
> `sudo /etc/local.d/power-mode.start` and try again.

> **The first line changes with the button, but the second doesn't:** the file
> from step 1 is an older version of this recipe. Do steps 1 and 2 again.

## One busy core drops to half speed

**The fix is the ASUS button's recipe above**, in performance mode. This part
is what goes wrong without it.

When one program kept one core busy, that core often dropped from about 5.3 GHz
to 2.3 GHz after a few seconds and stayed there, even plugged in and in
performance mode. The same command then took 13 seconds instead of 6. It
wasn't heat: the processor's overheating counters stayed at 0.

**Why:** two settings have to agree. The power mode sets the laptop's fans and
power limits. The processor has a setting of its own, its *energy preference*,
which says how much it may slow down to save power. Changing only the mode left
that one on `balance_performance`. With it on `performance`, 21 runs out of 21
stayed fast; before, 13 out of 22 were slow. Why this processor slows down that
much isn't known, so tell us if you still see it.

**What it can't do:** balanced and quiet still save power, so a core can still
slow down there. Performance mode uses more battery and makes the fans louder.

**See it for yourself.** This makes one core work out an update plan six times,
and prints that core's speed each time, in kHz (5300000 is 5.3 GHz). It only
looks: nothing is installed. It takes about a minute:

```sh
sh -c 'for i in 1 2 3 4 5 6; do
    (sleep 3; cat /sys/devices/system/cpu/cpu5/cpufreq/scaling_cur_freq) &
    taskset -c 5 emerge -puDN @world > /dev/null 2>&1
    wait
done'
```

In performance mode, every number should be above 5000000. If some are near
2300000, check the two lines from the ASUS button's recipe.

## Keep the fixes safe

The files and settings above are part of your config now, so a new install from
that config brings them back. Your shortcuts and the script in
`~/.config/hypr` are in your home folder: keep a copy of those yourself. Your config has to be somewhere else than on this laptop for that:

```sh
bunny publish
```

It saves the config in a private repository on your GitHub, and asks first.
More in [Keep your config in git](../start/after-installing.md#keep-your-config-in-git).

*Last checked with bunny 0.3.0.*
