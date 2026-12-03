//! A real ⚠ for the console font.
//!
//! kbd's `eurlatgr` (PSF1, 512 glyphs of 8×16 with a Unicode table) has ✓
//! and ✗ but no ⚠. The first copy bunny made pointed ⚠ at the `!` glyph, so
//! warnings showed as `!`. A PSF1 font can't have more than 512 glyphs, and
//! eurlatgr uses all of them, so bunny gives up the one it's least likely to
//! need, the smiley faces ☺ ☻ (U+263A, U+263B), and draws a warning sign
//! there.

use anyhow::{bail, Result};

const PSF1_MAGIC: [u8; 2] = [0x36, 0x04];
const MODE_512: u8 = 0x01;
const MODE_HAS_TABLE: u8 = 0x02;
const MODE_HAS_SEQ: u8 = 0x04;
const SEPARATOR: u16 = 0xFFFF;
const SEQ_START: u16 = 0xFFFE;

const WARNING: u16 = 0x26A0;
const BANG: u16 = 0x0021;
/// The glyph given up for ⚠: the one drawing these.
const GIVEN_UP: [u16; 2] = [0x263A, 0x263B];

/// ⚠ drawn for an 8-pixel-wide cell: a triangle with a `!` in it, as tall
/// as eurlatgr's capital letters.
const SIGN: [u8; 10] = [
    0b0001_1000,
    0b0010_0100,
    0b0010_0100,
    0b0101_1010,
    0b0101_1010,
    0b1001_1001,
    0b1000_0001,
    0b1001_1001,
    0b1000_0001,
    0b1111_1111,
];

/// A PSF1 font with a Unicode table.
struct Font {
    mode: u8,
    height: usize,
    glyphs: Vec<Vec<u8>>,
    /// Per glyph: its table entry, as the raw u16s (code points, and any
    /// sequences after 0xFFFE), without the 0xFFFF that ends it.
    table: Vec<Vec<u16>>,
}

impl Font {
    fn parse(data: &[u8]) -> Result<Font> {
        if data.len() < 4 || data[..2] != PSF1_MAGIC {
            bail!("not a PSF1 console font");
        }
        let mode = data[2];
        let height = data[3] as usize;
        if mode & MODE_HAS_TABLE == 0 && mode & MODE_HAS_SEQ == 0 {
            bail!("the font has no Unicode table");
        }
        let count = if mode & MODE_512 != 0 { 512 } else { 256 };
        let start = 4 + count * height;
        if height == 0 || data.len() < start {
            bail!("the font is cut short");
        }
        let glyphs = data[4..start].chunks(height).map(<[u8]>::to_vec).collect();
        let table_bytes = &data[start..];
        let words: Vec<u16> = (0..table_bytes.len() / 2)
            .map(|i| u16::from_le_bytes([table_bytes[2 * i], table_bytes[2 * i + 1]]))
            .collect();
        let mut table = Vec::with_capacity(count);
        let mut entry = Vec::new();
        for w in words {
            if w == SEPARATOR {
                table.push(std::mem::take(&mut entry));
                if table.len() == count {
                    break;
                }
            } else {
                entry.push(w);
            }
        }
        if table.len() != count {
            bail!("the font's Unicode table is cut short");
        }
        Ok(Font {
            mode,
            height,
            glyphs,
            table,
        })
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = vec![PSF1_MAGIC[0], PSF1_MAGIC[1], self.mode, self.height as u8];
        for g in &self.glyphs {
            out.extend_from_slice(g);
        }
        for entry in &self.table {
            for w in entry.iter().chain(std::iter::once(&SEPARATOR)) {
                out.extend_from_slice(&w.to_le_bytes());
            }
        }
        out
    }

    /// The glyph a code point is drawn with (single code points only, not
    /// sequences).
    fn glyph_of(&self, c: u16) -> Option<usize> {
        self.table.iter().position(|entry| {
            entry
                .iter()
                .take_while(|w| **w != SEQ_START)
                .any(|w| *w == c)
        })
    }
}

/// Whether the font draws ⚠ with a glyph of its own (not `!`'s, as bunny's
/// first copy did, and not missing).
pub fn draws_warning(data: &[u8]) -> Option<bool> {
    let font = Font::parse(data).ok()?;
    Some(match font.glyph_of(WARNING) {
        Some(g) => font.glyph_of(BANG) != Some(g),
        None => false,
    })
}

/// The font with ⚠ drawn in the smiley faces' place. Any earlier mapping of
/// ⚠ (to `!`) is taken out.
pub fn with_warning(data: &[u8]) -> Result<Vec<u8>> {
    let mut font = Font::parse(data)?;
    // Already drawn (made again): the same glyph.
    let own = font
        .glyph_of(WARNING)
        .filter(|g| font.glyph_of(BANG) != Some(*g));
    let Some(slot) = own.or_else(|| GIVEN_UP.iter().find_map(|c| font.glyph_of(*c))) else {
        bail!("the font has no ☺ to give up for ⚠");
    };
    for entry in &mut font.table {
        let cut = entry
            .iter()
            .position(|w| *w == SEQ_START)
            .unwrap_or(entry.len());
        let (singles, rest) = entry.split_at(cut);
        let mut kept: Vec<u16> = singles.iter().copied().filter(|w| *w != WARNING).collect();
        kept.extend_from_slice(rest);
        *entry = kept;
    }
    font.table[slot] = vec![WARNING];
    let height = font.height;
    let mut glyph = vec![0u8; height];
    // Where eurlatgr's capitals are in 16 rows (rows 2–11), on the same
    // baseline.
    let top = (height.saturating_sub(SIGN.len()) / 2).saturating_sub(1);
    for (i, row) in SIGN.iter().enumerate() {
        if let Some(g) = glyph.get_mut(top + i) {
            *g = *row;
        }
    }
    font.glyphs[slot] = glyph;
    Ok(font.bytes())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A small eurlatgr-shaped font: 512 glyphs of 16 rows, with `!` at 33,
    /// ✓ and ✗ somewhere, ☺ ☻ at 496, and (like bunny's first copy) ⚠ on
    /// `!`'s glyph.
    pub(crate) fn sample(warning_on_bang: bool) -> Vec<u8> {
        let mut out = vec![0x36, 0x04, MODE_512 | MODE_HAS_TABLE, 16];
        for g in 0..512u16 {
            out.extend(std::iter::repeat_n((g % 251) as u8, 16));
        }
        for g in 0..512u16 {
            let mut entry: Vec<u16> = match g {
                33 if warning_on_bang => vec![BANG, WARNING],
                33 => vec![BANG],
                151 => vec![0xD7, 0x2717],
                481 => vec![0x221A, 0x2713],
                496 => vec![0x263A, 0x263B],
                // A glyph with a sequence after its single code points.
                300 => vec![0x00C5, SEQ_START, 0x0041, 0x030A],
                g => vec![0xE000 + g],
            };
            entry.push(SEPARATOR);
            for w in entry {
                out.extend_from_slice(&w.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn draws_a_warning_sign_in_the_smileys_place() {
        let old = sample(true);
        assert_eq!(draws_warning(&old), Some(false));
        let new = with_warning(&old).unwrap();
        // `!` loses ⚠ and the smileys' two code points become one.
        assert_eq!(new.len(), old.len() - 4);
        assert_eq!(draws_warning(&new), Some(true));
        let font = Font::parse(&new).unwrap();
        assert_eq!(font.glyph_of(WARNING), Some(496));
        assert_eq!(font.glyph_of(BANG), Some(33));
        assert_eq!(font.glyph_of(0x2713), Some(481));
        assert_eq!(font.glyph_of(0x263A), None);
        assert_eq!(font.glyphs[496][2..12], SIGN);
        assert_eq!(font.glyphs[496][0], 0);
        // Sequences are kept as they were.
        assert_eq!(font.table[300], [0x00C5, SEQ_START, 0x0041, 0x030A]);
        // Doing it again changes nothing.
        assert_eq!(with_warning(&new).unwrap(), new);
    }

    #[test]
    fn refuses_what_it_cant_read() {
        assert!(with_warning(b"font").is_err());
        assert_eq!(draws_warning(b"font"), None);
        let mut cut = sample(false);
        cut.truncate(100);
        assert!(with_warning(&cut).is_err());
    }
}
