# Computer Hardware

*For anyone who has Bunny Linux running and wants to know what their
computer needs. Before this: [What to do first](../start/after-installing.md).
After this: your laptop's page, or the page for the part you have.*

Most hardware works by itself. Some needs one more step: a setting for the
screen, a driver for the graphics card. This section has those steps, tested
on the real thing.

**You have a laptop?** Look for its model. A laptop's parts always come
together, so one page covers all of it.

| Laptop | Processor and graphics | Its page |
|---|---|---|
| ASUS ROG Zephyrus G16 (GU605CM, 2025) | Intel Core Ultra 9 285H, NVIDIA GeForce RTX 5060 | [What works, and three fixes](asus-rog-zephyrus-g16-gu605cm.md) |

**You have a PC, or your laptop isn't there?** Go by part:

| Part | Its page |
|---|---|
| Graphics card (Intel, AMD, NVIDIA) | [Set up your graphics card](../tasks/graphics-card.md) |
| Two graphics cards in one computer, video decoding, processor updates | [Graphics drivers and processor updates, in detail](../tasks/hardware.md) |
| Sound card, speakers, microphone | [Sound](../tasks/sound.md) |

**Not sure what you have?** This prints your computer's model. A laptop
shows its real name; a PC you built often shows the motherboard, or nothing
useful:

```sh
cat /sys/class/dmi/id/product_name /sys/class/dmi/id/board_name
```

And this shows your graphics and processor, with settings ready to paste. It
only looks:

```sh
bunny hardware
```

## What isn't here yet

- **Your computer, probably.** The list is short because each page is about a
  computer someone really used. Not being listed doesn't mean it won't work.
  [Tested on](../reference/tested-hardware.md) has every computer tried so far.
- **Raspberry Pi and other ARM computers.** Gentoo runs on them. Bunny Linux
  doesn't yet: its USB image and its ready-made bunny are only for ordinary
  PCs (64-bit Intel and AMD).

## Add yours

Found a fix, or just got everything working? Tell us, and it can become a
page here:

- on the **[Bunny Linux server on Fluxer](https://fluxer.gg/lsOH4EAo)**, or
- in a **[GitHub issue](https://github.com/bunny-linux/bunny-linux/issues)**.

What helps most: the model, what didn't work, the exact commands or lines
that fixed it, and whether it still works after a restart. Leave out your
user name and your computer's name.

*Last checked with bunny 0.3.0.*
