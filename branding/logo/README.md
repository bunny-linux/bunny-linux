# The Bunny Linux logo

A Netherland Dwarf rabbit mid-hop, eyes closed and smiling: a binky.
Hand-drawn by **Nataliia Fedorova** in December 2026.

The logo is not under the GPL like the code. See [LICENSE.md](LICENSE.md)
for how it may be used.

## Which file to use

| Folder | What it is | Use it for |
|---|---|---|
| `full/` | The detailed illustration, with fur and whiskers | The boot and login screens, the website, the About page, wallpapers: anywhere it's shown at about 128 px or more |
| `solid/…-whiskers` | A solid shape with cut-out lines | App icons, avatars, stickers: about 48 px and up |
| `solid/…-no-whiskers` | The same, without whiskers | Favicons and small icons, 32 px and under (whiskers turn into a smudge there) |
| `outline/` | Lines only, with or without whiskers | Light, airy uses at about 48 px and up; it gets faint when smaller |

Each design comes as:

- **`.svg`**: the vector file for everyday use. Recolour it by changing its
  fill; it scales to any size.
- **`.ai` and `.eps`**: the artist's editable source files.
- **`-black.png` and `-white.png`**: transparent images, 4167 × 4167 px. Black
  for light backgrounds, white for dark ones.

## For the web (`web/`)

Made from the files above, for the website, the Guide and GitHub:

- `favicon.svg`: the solid icon, dark on light pages and cream on dark ones
  (it follows the browser's light or dark mode). `favicon-64.png` is the
  same as a picture, cream on a dark rounded square.
- `apple-touch-icon.png` (180 px) and `avatar-512.png` (512 px, for
  GitHub's organisation picture and similar).
- `bunny-mark.svg`: the solid icon with no colour of its own, used as a
  mask so the site's header mark takes the text colour.
- `bunny-full-black-640.png` and `bunny-full-white-640.png`: the full
  illustration, small enough for the README.

## Credit

Logo illustration by Nataliia Fedorova. The Guide's
[Credits page](../../docs/guide/src/credits.md) says so too.
