#!/usr/bin/env python3
"""Draws the images of the `bunny` Plymouth theme (the boot animation).

    python3 tools/plymouth-theme.py

writes them to crates/bunny/src/splash/theme/, where bunny picks them up
(`include_bytes!`) and installs them with `[boot] splash = true`. Run it
again after changing a colour or a size here, and commit the PNGs.

Needs Python 3 with Pillow, fontTools and brotli (`pip install pillow
fonttools brotli`). The text uses Geist Mono from the Guide's own fonts.

The look is DESIGN.md's "Boot experience" (December 5): black, the
placeholder logo in warm white, a thin progress line under it, a faint
`esc · details` at the bottom, a row of dots for the disk password, and a
small spinner for restarting and shutting down. The logo is a placeholder
until the artist's; swap `draw_logo` for the real one then.
"""

import io
import math
import os
import sys

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
OUT = os.path.join(REPO, "crates", "bunny", "src", "splash", "theme")
MONO = os.path.join(REPO, "docs", "guide", "theme", "fonts", "GeistMono-Variable.woff2")

# DESIGN.md "Look and feel".
WARM_WHITE = (0xF2, 0xF1, 0xEE)
MUTED = (0x9A, 0x9A, 0xA0)
FAINT = (0x5C, 0x5C, 0x63)

# Drawn this many times larger, then scaled down, for smooth edges.
SS = 4


def smooth(img, size):
    return img.resize(size, Image.LANCZOS)


def draw_logo(width, height):
    """The placeholder bunny: two ears and a round head, one colour."""
    w, h = width * SS, height * SS
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    col = WARM_WHITE + (255,)
    head_r = w * 0.36
    cx, cy = w / 2, h - head_r - h * 0.02
    d.ellipse([cx - head_r, cy - head_r, cx + head_r, cy + head_r], fill=col)
    # Ears: tall ellipses leaning out a little, drawn on their own layer
    # and rotated.
    ear_w, ear_h = w * 0.2, h * 0.58
    for side in (-1, 1):
        ear = Image.new("RGBA", (int(ear_w * 2), int(ear_h * 1.4)), (0, 0, 0, 0))
        e = ImageDraw.Draw(ear)
        ex, ey = ear.width / 2, ear.height / 2
        e.ellipse([ex - ear_w / 2, ey - ear_h / 2, ex + ear_w / 2, ey + ear_h / 2], fill=col)
        ear = ear.rotate(-side * 12, resample=Image.BICUBIC, expand=True)
        px = int(cx + side * w * 0.17 - ear.width / 2)
        py = int(cy - head_r * 0.55 - ear.height * 0.78)
        img.alpha_composite(ear, (max(px, 0), max(py, 0)))
    # Eyes: two small holes, so it reads as a face and not a blob.
    eye_r = w * 0.035
    for side in (-1, 1):
        ex, ey = cx + side * head_r * 0.38, cy - head_r * 0.05
        d.ellipse([ex - eye_r, ey - eye_r, ex + eye_r, ey + eye_r], fill=(0, 0, 0, 0))
    return smooth(img, (width, height))


def mono_font(px):
    from fontTools.ttLib import TTFont

    font = TTFont(MONO)
    font.flavor = None
    data = io.BytesIO()
    font.save(data)
    data.seek(0)
    f = ImageFont.truetype(data, px)
    try:
        f.set_variation_by_axes([400])
    except (OSError, AttributeError):
        pass
    return f


def text_image(text, px, colour):
    font = mono_font(px * SS)
    left, top, right, bottom = font.getbbox(text)
    pad = 2 * SS
    img = Image.new("RGBA", (right - left + 2 * pad, bottom - top + 2 * pad), (0, 0, 0, 0))
    ImageDraw.Draw(img).text((pad - left, pad - top), text, font=font, fill=colour + (255,))
    return smooth(img, (img.width // SS, img.height // SS))


def dot(size, colour):
    img = Image.new("RGBA", (size * SS, size * SS), (0, 0, 0, 0))
    ImageDraw.Draw(img).ellipse([0, 0, size * SS - 1, size * SS - 1], fill=colour + (255,))
    return smooth(img, (size, size))


def spinner_frame(size, angle, colour):
    """A thin ring with a brighter arc going round."""
    s = size * SS
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    width = int(2 * SS)
    box = [width, width, s - width - 1, s - width - 1]
    d.ellipse(box, outline=(0x26, 0x26, 0x2A, 255), width=width)
    d.arc(box, angle, angle + 90, fill=colour + (255,), width=width)
    return smooth(img, (size, size))


LOGO_SIZE = (72, 96)


def main():
    os.makedirs(OUT, exist_ok=True)
    for name in os.listdir(OUT):
        if name.endswith(".png"):
            os.remove(os.path.join(OUT, name))

    def save(img, name):
        img.save(os.path.join(OUT, name), optimize=True)

    logo = draw_logo(*LOGO_SIZE)
    # Starting, restarting, shutting down: the logo above the progress line
    # or the spinner.
    save(logo, "header-image.png")
    # The disk password: Plymouth hides the header and shows a box with the
    # entry in its middle, so the box carries the logo, the dots sit under
    # it, and the question is written below the box.
    box_w, box_h = 280, 2 * (LOGO_SIZE[1] + 28)
    box = Image.new("RGBA", (box_w, box_h), (0, 0, 0, 0))
    box.alpha_composite(logo, ((box_w - LOGO_SIZE[0]) // 2, 0))
    save(box, "box.png")
    save(Image.new("RGBA", (240, 24), (0, 0, 0, 0)), "entry.png")
    save(Image.new("RGBA", (1, 1), (0, 0, 0, 0)), "lock.png")
    save(dot(8, WARM_WHITE), "bullet.png")
    save(text_image("esc · details", 13, FAINT), "watermark.png")
    frames = 12
    for i in range(frames):
        save(spinner_frame(20, -90 + i * 360 / frames, MUTED), "throbber-%04d.png" % (i + 1))
    print("Wrote the theme's images to", os.path.relpath(OUT, REPO))


if __name__ == "__main__":
    sys.exit(main())
